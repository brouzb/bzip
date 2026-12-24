// Extract.cpp

#include "StdAfx.h"

#include "../../../Common/StringConvert.h"

#include "../../../Windows/FileDir.h"
#include "../../../Windows/FileName.h"
#include "../../../Windows/ErrorMsg.h"
#include "../../../Windows/PropVariant.h"
#include "../../../Windows/PropVariantConv.h"

#include "../Common/ExtractingFilePath.h"
#include "../Common/HashCalc.h"

#include "Extract.h"
#include "SetProperties.h"

// **************** NanaZip Modification Start ****************
#include <set>
#include <string>
#include <vector>
#if !defined(Z7_SFX) && !defined(Z7_NO_CRYPTO)
#include "../../PropID.h"
#include <chrono>
#include <K7Base.h>
static inline ULONGLONG K7GetMonotonicTickMs() { return static_cast<ULONGLONG>(std::chrono::duration_cast<std::chrono::milliseconds>(std::chrono::steady_clock::now().time_since_epoch()).count()); }
#endif
// **************** NanaZip Modification End ****************

using namespace NWindows;
using namespace NFile;
using namespace NDir;


static void SetErrorMessage(const char *message,
    const FString &path, HRESULT errorCode,
    UString &s)
{
  s = message;
  s += " : ";
  s += NError::MyFormatMessage(errorCode);
  s += " : ";
  s += fs2us(path);
}


#if !defined(Z7_SFX) && !defined(Z7_NO_CRYPTO)
namespace
{
#if !defined(Z7_SFX) && !defined(Z7_NO_CRYPTO)
  static void K7ZeroUString_U(UString &s)
  {
    if (!s.IsEmpty())
    {
      const unsigned len = s.Len();
      wchar_t *buf = s.GetBuf(len);
      if (buf)
        ::SecureZeroMemory(buf, static_cast<size_t>(len) * sizeof(wchar_t));
      s.Empty();
    }
  }

  static bool K7IsSafeParallelHeaderArchive_U(const UString &path)
  {
    if (path.Len() < 4)
      return false;
    // Skip UNC / network paths
    if ((path[0] == L'\\' && path[1] == L'\\') || (path[0] == L'/' && path[1] == L'/'))
      return false;
    if (path[1] == L':' && (path[2] == L'\\' || path[2] == L'/'))
    {
      wchar_t root[4] = { path[0], L':', L'\\', L'\0' };
      const UINT dt = ::GetDriveTypeW(root);
      if (dt == DRIVE_REMOTE || dt == DRIVE_CDROM)
        return false;
    }

    int lastSlash = -1;
    int lastDot = -1;
    for (unsigned i = 0; i < path.Len(); ++i)
    {
      const wchar_t ch = path[i];
      if (ch == L'\\' || ch == L'/')
        lastSlash = static_cast<int>(i);
      else if (ch == L'.')
        lastDot = static_cast<int>(i);
    }
    if (lastDot <= lastSlash || lastDot < 0)
      return false;

    const wchar_t *ext = path.Ptr(static_cast<unsigned>(lastDot));
    if (::_wcsicmp(ext, L".7z") == 0)
      return true;
    if (::_wcsicmp(ext, L".rar") == 0)
    {
      // Keep multi-volume *.partN.rar single-threaded for volume callbacks
      UString baseName = path.Ptr(static_cast<unsigned>(lastSlash + 1));
      baseName.MakeLower_Ascii();
      if (baseName.Find(L".part") >= 0)
        return false;
      return true;
    }
    return false;
  }

  static unsigned K7ComputeSafeProbeThreads_U(MO_UINT32 remainingCandidates)
  {
    if (remainingCandidates < 6)
      return 1;

    SYSTEM_INFO si;
    ::ZeroMemory(&si, sizeof(si));
    ::GetSystemInfo(&si);
    const DWORD logicalCores = si.dwNumberOfProcessors;
    if (logicalCores < 4)
      return 1;

    MEMORYSTATUSEX mem;
    ::ZeroMemory(&mem, sizeof(mem));
    mem.dwLength = sizeof(mem);
    DWORDLONG availMB = 0;
    if (::GlobalMemoryStatusEx(&mem))
      availMB = mem.ullAvailPhys / (1024ULL * 1024ULL);

    if (availMB < 1536)
      return 1;

    unsigned workers = 2;
    if (logicalCores >= 16 && availMB >= 3072)
      workers = 4;
    else if (logicalCores >= 8 && availMB >= 2048)
      workers = 3;

    if (workers > remainingCandidates)
      workers = static_cast<unsigned>(remainingCandidates);
    return workers;
  }

  class CParallelOpenCallback_U Z7_final : public IOpenCallbackUI
  {
  public:
    UString CandidatePassword;
    volatile LONG *StopFlag;
    bool PasswordWasAsked;

    CParallelOpenCallback_U(volatile LONG *stopFlag) :
      StopFlag(stopFlag),
      PasswordWasAsked(false)
    {}

    HRESULT Open_CheckBreak() Z7_override Z7_final
    {
      return (StopFlag && ::InterlockedCompareExchange(StopFlag, 0, 0) != 0) ? E_ABORT : S_OK;
    }
    HRESULT Open_SetTotal(const UInt64 *, const UInt64 *) Z7_override Z7_final { return Open_CheckBreak(); }
    HRESULT Open_SetCompleted(const UInt64 *, const UInt64 *) Z7_override Z7_final { return Open_CheckBreak(); }
    HRESULT Open_Finished() Z7_override Z7_final { return S_OK; }
    HRESULT Open_CryptoGetTextPassword(BSTR *password) Z7_override Z7_final
    {
      PasswordWasAsked = true;
      return StringToBstr(CandidatePassword, password);
    }
  };

  struct CParallelOpenShared_U
  {
    const COpenOptions *BaseOptions;
    MO_UINT32 VaultCount;
    ULONGLONG DeadlineTick;
    volatile LONG NextRank;
    volatile LONG StopFlag;
    volatile LONG FoundFlag;
    volatile LONG IoFallbackFlag;
    volatile LONG FinishedWorkers;
    CRITICAL_SECTION VaultCs;
    CRITICAL_SECTION ResultCs;
    UString WinningPassword;
    std::vector<BYTE> TestedFlags;
  };

  static DWORD WINAPI K7ParallelOpenWorker_U(LPVOID param)
  {
    CParallelOpenShared_U *sh = reinterpret_cast<CParallelOpenShared_U *>(param);
    const HRESULT comHr = ::CoInitializeEx(NULL, COINIT_MULTITHREADED);

    for (;;)
    {
      if (::InterlockedCompareExchange(&sh->StopFlag, 0, 0) != 0)
        break;
      if (K7GetMonotonicTickMs() >= sh->DeadlineTick)
      {
        ::InterlockedExchange(&sh->StopFlag, 1);
        break;
      }

      const LONG rawRank = ::InterlockedIncrement(&sh->NextRank) - 1;
      if (rawRank < 0 || static_cast<MO_UINT32>(rawRank) >= sh->VaultCount)
        break;
      const MO_UINT32 rank = static_cast<MO_UINT32>(rawRank);

      wchar_t candidateBuf[4096];
      MO_RESULT getRes = MO_RESULT_ERROR_FAIL;
      ::EnterCriticalSection(&sh->VaultCs);
      getRes = ::K7BasePasswordVaultGetPasswordByRank(
          rank, candidateBuf, static_cast<MO_UINT32>(sizeof(candidateBuf) / sizeof(candidateBuf[0])));
      ::LeaveCriticalSection(&sh->VaultCs);

      if (MO_RESULT_SUCCESS_OK != getRes)
      {
        sh->TestedFlags[rank] = 1;
        continue;
      }

      CParallelOpenCallback_U workerCb(&sh->StopFlag);
      workerCb.CandidatePassword = candidateBuf;
      ::SecureZeroMemory(candidateBuf, sizeof(candidateBuf));

      COpenOptions workerOp = *(sh->BaseOptions);
      workerOp.callback = NULL;
      workerOp.callbackSpec = NULL;

      CArchiveLink workerArc;
      HRESULT hr = E_FAIL;
      try
      {
        hr = workerArc.Open_Strict(workerOp, &workerCb);
      }
      catch (...)
      {
        hr = E_FAIL;
      }
      workerArc.Close();

      if (hr == S_OK)
      {
        ::EnterCriticalSection(&sh->ResultCs);
        if (::InterlockedCompareExchange(&sh->FoundFlag, 1, 0) == 0)
        {
          sh->WinningPassword = workerCb.CandidatePassword;
        }
        ::LeaveCriticalSection(&sh->ResultCs);
        ::InterlockedExchange(&sh->StopFlag, 1);
        sh->TestedFlags[rank] = 1;
        K7ZeroUString_U(workerCb.CandidatePassword);
        break;
      }

      K7ZeroUString_U(workerCb.CandidatePassword);

      if (hr == HRESULT_FROM_WIN32(ERROR_SHARING_VIOLATION) ||
          hr == HRESULT_FROM_WIN32(ERROR_LOCK_VIOLATION) ||
          hr == E_ACCESSDENIED)
      {
        ::InterlockedExchange(&sh->IoFallbackFlag, 1);
        ::InterlockedExchange(&sh->StopFlag, 1);
        break;
      }

      if (::InterlockedCompareExchange(&sh->StopFlag, 0, 0) == 0 && hr != E_ABORT)
      {
        sh->TestedFlags[rank] = 1;
      }
    }

    if (SUCCEEDED(comHr))
      ::CoUninitialize();
    ::InterlockedIncrement(&sh->FinishedWorkers);
    return 0;
  }
#endif

  class CAutoOpenCallbackProxy Z7_final : public IOpenCallbackUI
  {
  public:
    IOpenCallbackUI *Inner;
    UString CandidatePassword;
    bool UseCandidate;
    bool SuppressDialog;
    bool PasswordWasAsked;

    CAutoOpenCallbackProxy(IOpenCallbackUI *inner) :
      Inner(inner),
      UseCandidate(false),
      SuppressDialog(true),
      PasswordWasAsked(false)
    {}

    HRESULT Open_CheckBreak() Z7_override Z7_final
    {
      return Inner ? Inner->Open_CheckBreak() : S_OK;
    }

    HRESULT Open_SetTotal(const UInt64 *files, const UInt64 *bytes) Z7_override Z7_final
    {
      return Inner ? Inner->Open_SetTotal(files, bytes) : S_OK;
    }

    HRESULT Open_SetCompleted(const UInt64 *files, const UInt64 *bytes) Z7_override Z7_final
    {
      return Inner ? Inner->Open_SetCompleted(files, bytes) : S_OK;
    }

    HRESULT Open_Finished() Z7_override Z7_final
    {
      return Inner ? Inner->Open_Finished() : S_OK;
    }

    HRESULT Open_CryptoGetTextPassword(BSTR *password) Z7_override Z7_final
    {
      PasswordWasAsked = true;
      if (UseCandidate)
        return StringToBstr(CandidatePassword, password);
      if (SuppressDialog)
        return E_ABORT;
      return Inner ? Inner->Open_CryptoGetTextPassword(password) : E_NOTIMPL;
    }
  };

  class CUniversalAutoProbeCallback Z7_final :
    public IArchiveExtractCallback,
    public ICryptoGetTextPassword,
    public CMyUnknownImp
  {
    Z7_COM_UNKNOWN_IMP_3(IArchiveExtractCallback, IProgress, ICryptoGetTextPassword)

    Z7_IFACE_COM7_IMP(IProgress)
    Z7_IFACE_COM7_IMP(IArchiveExtractCallback)
    Z7_IFACE_COM7_IMP(ICryptoGetTextPassword)

  public:
    UString CandidatePassword;
    ULONGLONG DeadlineTick;
    IProgress *Progress;
    bool AllowEarlyVerify;
    bool EarlyVerified;
    bool PasswordWasAsked;
    bool Succeeded;
    bool Failed;
    Int32 LastAskMode;

    CUniversalAutoProbeCallback() :
      DeadlineTick(0),
      Progress(NULL),
      AllowEarlyVerify(false),
      EarlyVerified(false),
      PasswordWasAsked(false),
      Succeeded(false),
      Failed(false),
      LastAskMode(-1)
    {}

  private:
    HRESULT CheckAbort()
    {
      if (Progress)
      {
        const HRESULT stopRes = Progress->SetCompleted(NULL);
        if (stopRes != S_OK)
          return stopRes;
      }
      if (DeadlineTick != 0 && K7GetMonotonicTickMs() >= DeadlineTick)
        return E_ABORT;
      return S_OK;
    }
  };

  Z7_COM7F_IMF(CUniversalAutoProbeCallback::SetTotal(UInt64 /* total */))
  {
    return CheckAbort();
  }

  Z7_COM7F_IMF(CUniversalAutoProbeCallback::SetCompleted(const UInt64 *completeValue))
  {
    if (AllowEarlyVerify && PasswordWasAsked && !Failed &&
        completeValue && *completeValue >= (4ULL * 1024ULL * 1024ULL))
    {
      EarlyVerified = true;
      return E_ABORT;
    }
    return CheckAbort();
  }

  Z7_COM7F_IMF(CUniversalAutoProbeCallback::GetStream(UInt32 /* index */, ISequentialOutStream **outStream, Int32 askExtractMode))
  {
    *outStream = NULL;
    LastAskMode = askExtractMode;
    return CheckAbort();
  }

  Z7_COM7F_IMF(CUniversalAutoProbeCallback::PrepareOperation(Int32 askExtractMode))
  {
    LastAskMode = askExtractMode;
    return CheckAbort();
  }

  Z7_COM7F_IMF(CUniversalAutoProbeCallback::SetOperationResult(Int32 opRes))
  {
    if (opRes == NArchive::NExtract::NOperationResult::kOK)
    {
      if (PasswordWasAsked && !Failed)
        Succeeded = true;
    }
    else
    {
      Failed = true;
      Succeeded = false;
      return E_ABORT;
    }
    return S_OK;
  }

  Z7_COM7F_IMF(CUniversalAutoProbeCallback::CryptoGetTextPassword(BSTR *password))
  {
    PasswordWasAsked = true;
    return StringToBstr(CandidatePassword, password);
  }

  static bool ReadPropBoolSafe_U(IInArchive *archive, UInt32 index, PROPID propId, bool defaultVal)
  {
    NWindows::NCOM::CPropVariant prop;
    if (archive->GetProperty(index, propId, &prop) == S_OK && prop.vt == VT_BOOL)
      return prop.boolVal != VARIANT_FALSE;
    return defaultVal;
  }

  static bool ReadArcPropBoolSafe_U(IInArchive *archive, PROPID propId, bool defaultVal)
  {
    NWindows::NCOM::CPropVariant prop;
    if (archive->GetArchiveProperty(propId, &prop) == S_OK && prop.vt == VT_BOOL)
      return prop.boolVal != VARIANT_FALSE;
    return defaultVal;
  }

  static bool ReadPropUInt64Safe_U(IInArchive *archive, UInt32 index, PROPID propId, UInt64 &val)
  {
    NWindows::NCOM::CPropVariant prop;
    if (archive->GetProperty(index, propId, &prop) != S_OK)
      return false;
    switch (prop.vt)
    {
      case VT_UI8: val = static_cast<UInt64>(prop.uhVal.QuadPart); return true;
      case VT_UI4: val = prop.ulVal; return true;
      case VT_UI2: val = prop.uiVal; return true;
      case VT_UI1: val = prop.bVal; return true;
      default: return false;
    }
  }

  static bool FindBestEncryptedProbeIndex_U(
      IInArchive *archive,
      const CRecordVector<UInt32> &realIndices,
      UInt32 &outIndex,
      UInt64 &outSize)
  {
    const bool isSolid = ReadArcPropBoolSafe_U(archive, kpidSolid, false);

    bool foundNonEmpty = false;
    UInt64 bestNonEmptySize = static_cast<UInt64>(-1);
    UInt32 bestNonEmpty = 0;

    bool foundAny = false;
    UInt32 firstAny = 0;

    FOR_VECTOR (i, realIndices)
    {
      const UInt32 arcIdx = realIndices[i];
      if (ReadPropBoolSafe_U(archive, arcIdx, kpidIsDir, false))
        continue;
      if (!ReadPropBoolSafe_U(archive, arcIdx, kpidEncrypted, false))
        continue;

      UInt64 itemSize = 0;
      const bool hasSize = ReadPropUInt64Safe_U(archive, arcIdx, kpidSize, itemSize);
      if (hasSize && itemSize > 0)
      {
        if (isSolid)
        {
          if (!foundNonEmpty || arcIdx < bestNonEmpty)
          {
            foundNonEmpty = true;
            bestNonEmptySize = itemSize;
            bestNonEmpty = arcIdx;
          }
        }
        else if (!foundNonEmpty || itemSize < bestNonEmptySize)
        {
          foundNonEmpty = true;
          bestNonEmptySize = itemSize;
          bestNonEmpty = arcIdx;
        }
      }
      else if (!foundAny)
      {
        foundAny = true;
        firstAny = arcIdx;
      }
    }

    if (foundNonEmpty)
    {
      outIndex = bestNonEmpty;
      outSize = bestNonEmptySize;
      return true;
    }
    if (foundAny)
    {
      outIndex = firstAny;
      outSize = 0;
      return true;
    }
    return false;
  }
}
#endif
static HRESULT DecompressArchive(
    CCodecs *codecs,
    const CArchiveLink &arcLink,
    UInt64 packSize,
    const NWildcard::CCensorNode &wildcardCensor,
    const CExtractOptions &options,
    bool calcCrc,
    IExtractCallbackUI *callback,
    IFolderArchiveExtractCallback *callbackFAE,
    CArchiveExtractCallback *ecs,
    UString &errorMessage,
    UInt64 &stdInProcessed,
    bool passwordAlreadyRecorded)
{
  const CArc &arc = arcLink.Arcs.Back();
  stdInProcessed = 0;
  IInArchive *archive = arc.Archive;
  CRecordVector<UInt32> realIndices;
  
  UStringVector removePathParts;

  // **************** NanaZip Modification Start ****************
  //FString outDir = options.OutputDir;
  ecs->OutDir = options.OutputDir;
  UString replaceName = arc.DefaultName;
  // **************** NanaZip Modification End ****************
  if (options.OutDirMode != NExtractOutDirMode::k_Direct)
  {
    // **************** NanaZip Modification Start ****************
    //UString replaceName = arc.DefaultName;
    // **************** NanaZip Modification End ****************
    if (arcLink.Arcs.Size() > 1)
    {
      // Most "pe" archives have same name of archive subfile "[0]" or ".rsrc_1".
      // So it extracts different archives to one folder.
      // We will use top level archive name
      const CArc &arc0 = arcLink.Arcs[0];
      if (arc0.FormatIndex >= 0 && StringsAreEqualNoCase_Ascii(codecs->Formats[(unsigned)arc0.FormatIndex].Name, "pe"))
        replaceName = arc0.DefaultName;
    }
    const FString correctedName = us2fs(Get_Correct_FsFile_Name(replaceName));
    if (options.OutDirMode == NExtractOutDirMode::k_AddArcName)
    {
      // **************** NanaZip Modification Start ****************
      //outDir += correctedName;
      //NFile::NName::NormalizeDirPathPrefix(outDir);
      ecs->OutDir += correctedName;
      NFile::NName::NormalizeDirPathPrefix(ecs->OutDir);
      // **************** NanaZip Modification End ****************
    }
    else // eo.OutDirMode == NExtractOutDirMode::k_ReplaceAsterisk;
      // **************** NanaZip Modification Start ****************
      //outDir.Replace(FString("*"), correctedName);
      ecs->OutDir.Replace(FString("*"), correctedName);
      // **************** NanaZip Modification End ****************
  }

  bool elimIsPossible = false;
  UString elimPrefix; // only pure name without dir delimiter
  // **************** NanaZip Modification Start ****************
  //FString outDirReduced = outDir;
  FString outDirReduced = ecs->OutDir;
  // **************** NanaZip Modification End ****************
  
  if (options.ElimDup.Val && options.PathMode != NExtract::NPathMode::kAbsPaths)
  {
    UString dirPrefix;
    // **************** NanaZip Modification Start ****************
    //SplitPathToParts_Smart(fs2us(outDir), dirPrefix, elimPrefix);
    SplitPathToParts_Smart(fs2us(ecs->OutDir), dirPrefix, elimPrefix);
    // **************** NanaZip Modification End ****************
    if (!elimPrefix.IsEmpty())
    {
      if (IsPathSepar(elimPrefix.Back()))
        elimPrefix.DeleteBack();
      if (!elimPrefix.IsEmpty())
      {
        outDirReduced = us2fs(dirPrefix);
        elimIsPossible = true;
      }
    }
  }

  const bool allFilesAreAllowed = wildcardCensor.AreAllAllowed();

  if (!options.StdInMode)
  {
    UInt32 numItems;
    RINOK(archive->GetNumberOfItems(&numItems))
    
    CReadArcItem item;

    for (UInt32 i = 0; i < numItems; i++)
    {
      if (elimIsPossible
          || !allFilesAreAllowed
          || options.ExcludeDirItems
          || options.ExcludeFileItems)
      {
        RINOK(arc.GetItem(i, item))
        if (item.IsDir ? options.ExcludeDirItems : options.ExcludeFileItems)
          continue;
      }
      else
      {
        #ifdef SUPPORT_ALT_STREAMS
        item.IsAltStream = false;
        if (!options.NtOptions.AltStreams.Val && arc.Ask_AltStream)
        {
          RINOK(Archive_IsItem_AltStream(arc.Archive, i, item.IsAltStream))
        }
        #endif
      }

      #ifdef SUPPORT_ALT_STREAMS
      if (!options.NtOptions.AltStreams.Val && item.IsAltStream)
        continue;
      #endif
      
      if (elimIsPossible)
      {
        const UString &s =
          #ifdef SUPPORT_ALT_STREAMS
            item.MainPath;
          #else
            item.Path;
          #endif
        if (!IsPath1PrefixedByPath2(s, elimPrefix))
          elimIsPossible = false;
        else
        {
          wchar_t c = s[elimPrefix.Len()];
          if (c == 0)
          {
            if (!item.MainIsDir)
              elimIsPossible = false;
          }
          else if (!IsPathSepar(c))
            elimIsPossible = false;
        }
      }

      if (!allFilesAreAllowed)
      {
        if (!CensorNode_CheckPath(wildcardCensor, item))
          continue;
      }

#if 1 // 1 : v24.06 : to exclude AUX items from processing
      if (arc.Ask_Aux)
      {
        bool isAux;
        RINOK(Archive_IsItem_Aux(archive, i, isAux))
        if (isAux)
          continue;
      }
#endif

      realIndices.Add(i);
    }
    
    // **************** NanaZip Modification Start ****************
    if (options.SmartExtract.Val)
    {
      std::set<std::wstring> firstLevelSet;
      for (UInt32 i = 0; i < numItems; i++)
      {
        RINOK(arc.GetItem(i, item));
        const UString &path =
          #ifdef SUPPORT_ALT_STREAMS
            item.MainPath;
          #else
            item.Path;
          #endif
        int slashPos = path.Find(L'/');
        if (slashPos == -1)
          slashPos = path.Find(L'\\');
        if (slashPos == -1)
          firstLevelSet.insert(std::wstring(path.Ptr()));
        else
          firstLevelSet.insert(std::wstring(path.Left(slashPos).Ptr()));
        if (firstLevelSet.size() > 1)
          break;
      }
      if (firstLevelSet.size() > 1)
        ecs->OutDir += replaceName;
    }
    // **************** NanaZip Modification End ****************

    if (realIndices.Size() == 0)
    {
      callback->ThereAreNoFiles();
      return callback->ExtractResult(S_OK);
    }
  }

  if (elimIsPossible)
  {
    removePathParts.Add(elimPrefix);
    // outDir = outDirReduced;
  }

  #ifdef _WIN32
  // GetCorrectFullFsPath doesn't like "..".
  // outDir.TrimRight();
  // outDir = GetCorrectFullFsPath(outDir);
  #endif

  // **************** NanaZip Modification Start ****************
#if 0 // ******** Annotated 7-Zip Mainline Source Code snippet Start ********
  if (outDir.IsEmpty())
    outDir = "." STRING_PATH_SEPARATOR;
  /*
  #ifdef _WIN32
  else if (NName::IsAltPathPrefix(outDir)) {}
  #endif
  */
  else if (!CreateComplexDir(outDir))
  {
    const HRESULT res = GetLastError_noZero_HRESULT();
    SetErrorMessage("Cannot create output directory", outDir, res, errorMessage);
    return res;
  }

  ecs->Init(
      options.NtOptions,
      options.StdInMode ? &wildcardCensor : NULL,
      &arc,
      callbackFAE,
      options.StdOutMode, options.TestMode,
      outDir,
      removePathParts, false,
      packSize);
#endif // ******** Annotated 7-Zip Mainline Source Code snippet End ********
  if (ecs->OutDir.IsEmpty())
      ecs->OutDir = "." STRING_PATH_SEPARATOR;
  /*
  #ifdef _WIN32
  else if (NName::IsAltPathPrefix(outDir)) {}
  #endif
  */
  else if (!CreateComplexDir(ecs->OutDir))
  {
    const HRESULT res = GetLastError_noZero_HRESULT();
    SetErrorMessage("Cannot create output directory", ecs->OutDir, res, errorMessage);
    return res;
  }
  
  ecs->Init(
      options.NtOptions,
      options.StdInMode ? &wildcardCensor : NULL,
      &arc,
      callbackFAE,
      options.StdOutMode, options.TestMode,
      ecs->OutDir,
      removePathParts, false,
      packSize);
  // **************** NanaZip Modification End ****************

  ecs->Is_elimPrefix_Mode = elimIsPossible;

  
  #ifdef SUPPORT_LINKS
  
  if (!options.StdInMode &&
      !options.TestMode &&
      options.NtOptions.HardLinks.Val)
  {
    RINOK(ecs->PrepareHardLinks(&realIndices))
  }
    
  #endif

  
  HRESULT result;
  const Int32 testMode = (options.TestMode && !calcCrc) ? 1: 0;

  CArchiveExtractCallback_Closer ecsCloser(ecs);

  if (options.StdInMode)
  {
    result = archive->Extract(NULL, (UInt32)(Int32)-1, testMode, ecs);
    NCOM::CPropVariant prop;
    if (archive->GetArchiveProperty(kpidPhySize, &prop) == S_OK)
      ConvertPropVariantToUInt64(prop, stdInProcessed);
  }
  else
  {
#if !defined(Z7_SFX) && !defined(Z7_NO_CRYPTO)
    bool pwdDefinedAtExtractStart = false;
    bool pwdAskedBeforeExtract = false;
    UString pwdBeforeExtract;
    if (callback->GetPasswordState(pwdDefinedAtExtractStart, pwdAskedBeforeExtract, pwdBeforeExtract) == S_OK &&
        !realIndices.IsEmpty())
    {
      UInt32 probeIndex = 0;
      UInt64 probeSize = 0;
      if (FindBestEncryptedProbeIndex_U(archive, realIndices, probeIndex, probeSize))
      {
        const bool allowEarlyVerify = (probeSize > (32ULL * 1024ULL * 1024ULL));
        bool passwordVerified = false;
        bool startWrongHint = false;
        bool archiveActuallyAskedPassword = true;

        if (pwdDefinedAtExtractStart)
        {
          if (passwordAlreadyRecorded)
          {
            passwordVerified = true;
          }
          else
          {
            CUniversalAutoProbeCallback *probeSpec = new CUniversalAutoProbeCallback();
            CMyComPtr<IArchiveExtractCallback> probeCb = probeSpec;
            probeSpec->CandidatePassword = pwdBeforeExtract;
            probeSpec->DeadlineTick = 0;
            probeSpec->AllowEarlyVerify = allowEarlyVerify;
            probeSpec->Progress = callbackFAE;

            const HRESULT probeHr = archive->Extract(&probeIndex, 1, 1, probeCb);
            if (callbackFAE && callbackFAE->SetCompleted(NULL) != S_OK)
              return E_ABORT;

            const bool fullVerified = (probeHr == S_OK && probeSpec->PasswordWasAsked && probeSpec->Succeeded && !probeSpec->Failed);
            const bool earlyOk = (probeSpec->EarlyVerified && probeSpec->PasswordWasAsked && !probeSpec->Failed);
            K7ZeroUString_U(probeSpec->CandidatePassword);

            if (fullVerified || earlyOk)
            {
              passwordVerified = true;
              if (fullVerified && probeSize > 0 && !pwdBeforeExtract.IsEmpty())
              {
                ::K7BasePasswordVaultRecordSuccess(pwdBeforeExtract);
                passwordAlreadyRecorded = true;
              }
            }
            else if (!probeSpec->PasswordWasAsked)
            {
              archiveActuallyAskedPassword = false;
            }
            else
            {
              startWrongHint = true;
            }
          }
        }
        else
        {
          const MO_UINT32 timeoutSeconds = ::K7BaseGetAutoPasswordTimeoutSeconds();
          const MO_UINT32 vaultCount = ::K7BasePasswordVaultGetCount();
          if (timeoutSeconds > 0 && vaultCount > 0)
          {
            const ULONGLONG startTick = K7GetMonotonicTickMs();
            const ULONGLONG deadlineTick = startTick + static_cast<ULONGLONG>(timeoutSeconds) * 1000ULL;

            for (MO_UINT32 rank = 0; rank < vaultCount; ++rank)
            {
              if (K7GetMonotonicTickMs() >= deadlineTick)
                break;
              if (callbackFAE && callbackFAE->SetCompleted(NULL) != S_OK)
                return E_ABORT;

              wchar_t candidateBuf[4096];
              if (MO_RESULT_SUCCESS_OK != ::K7BasePasswordVaultGetPasswordByRank(
                  rank, candidateBuf, static_cast<MO_UINT32>((sizeof(candidateBuf) / sizeof(candidateBuf[0])))))
                continue;

              CUniversalAutoProbeCallback *probeSpec = new CUniversalAutoProbeCallback();
              CMyComPtr<IArchiveExtractCallback> probeCb = probeSpec;
              probeSpec->CandidatePassword = candidateBuf;
              probeSpec->DeadlineTick = deadlineTick;
              probeSpec->AllowEarlyVerify = allowEarlyVerify;
              probeSpec->Progress = callbackFAE;
              ::SecureZeroMemory(candidateBuf, sizeof(candidateBuf));

              const HRESULT probeHr = archive->Extract(&probeIndex, 1, 1, probeCb);
              const bool fullVerified = (probeHr == S_OK && probeSpec->PasswordWasAsked && probeSpec->Succeeded && !probeSpec->Failed);
              const bool earlyOk = (probeSpec->EarlyVerified && probeSpec->PasswordWasAsked && !probeSpec->Failed);

              if (fullVerified || earlyOk)
              {
                callback->SetPassword(probeSpec->CandidatePassword);
                passwordVerified = true;
                if (fullVerified && probeSize > 0 && !probeSpec->CandidatePassword.IsEmpty())
                {
                  ::K7BasePasswordVaultRecordSuccess(probeSpec->CandidatePassword);
                  passwordAlreadyRecorded = true;
                }
                K7ZeroUString_U(probeSpec->CandidatePassword);
                break;
              }
              K7ZeroUString_U(probeSpec->CandidatePassword);
              if (!probeSpec->PasswordWasAsked)
              {
                archiveActuallyAskedPassword = false;
                break;
              }
            }
          }
        }

        // Instant retry loop for manual password entry (GUI only; CLI returns E_NOTIMPL)
        if (!passwordVerified && archiveActuallyAskedPassword)
        {
          bool wrongAttempt = startWrongHint;
          for (;;)
          {
            if (callbackFAE && callbackFAE->SetCompleted(NULL) != S_OK)
              return E_ABORT;

            UString manualPwd;
            const HRESULT promptHr = callback->PromptPassword(wrongAttempt, manualPwd);
            if (promptHr == E_NOTIMPL)
              break;
            if (promptHr != S_OK)
              return promptHr;

            CUniversalAutoProbeCallback *probeSpec = new CUniversalAutoProbeCallback();
            CMyComPtr<IArchiveExtractCallback> probeCb = probeSpec;
            probeSpec->CandidatePassword = manualPwd;
            probeSpec->DeadlineTick = 0;
            probeSpec->AllowEarlyVerify = allowEarlyVerify;
            probeSpec->Progress = callbackFAE;

            const HRESULT probeHr = archive->Extract(&probeIndex, 1, 1, probeCb);
            if (callbackFAE && callbackFAE->SetCompleted(NULL) != S_OK)
            {
              K7ZeroUString_U(manualPwd);
              K7ZeroUString_U(probeSpec->CandidatePassword);
              return E_ABORT;
            }

            const bool fullVerified = (probeHr == S_OK && probeSpec->PasswordWasAsked && probeSpec->Succeeded && !probeSpec->Failed);
            const bool earlyOk = (probeSpec->EarlyVerified && probeSpec->PasswordWasAsked && !probeSpec->Failed);

            if (fullVerified || earlyOk)
            {
              callback->SetPassword(manualPwd);
              if (fullVerified && probeSize > 0 && !manualPwd.IsEmpty())
              {
                ::K7BasePasswordVaultRecordSuccess(manualPwd);
                passwordAlreadyRecorded = true;
              }
              K7ZeroUString_U(manualPwd);
              K7ZeroUString_U(probeSpec->CandidatePassword);
              break;
            }

            K7ZeroUString_U(probeSpec->CandidatePassword);
            if (!probeSpec->PasswordWasAsked)
            {
              callback->SetPassword(manualPwd);
              K7ZeroUString_U(manualPwd);
              break;
            }

            K7ZeroUString_U(manualPwd);
            wrongAttempt = true;
          }
        }
      }
    }
    K7ZeroUString_U(pwdBeforeExtract);
#endif
    // v23.02: we reset completed value that could be set by Open() operation
    IArchiveExtractCallback *aec = ecs;
    const UInt64 val = 0;
    RINOK(aec->SetCompleted(&val))
    result = archive->Extract(realIndices.ConstData(), realIndices.Size(), testMode, aec);
  }
  
  const HRESULT res2 = ecsCloser.Close();
  if (result == S_OK)
    result = res2;

#if !defined(Z7_SFX) && !defined(Z7_NO_CRYPTO)
  if (!passwordAlreadyRecorded && result == S_OK && callback->IsExtractOK())
  {
    bool pwdDefined = false;
    bool pwdAsked = false;
    UString pwd;
    if (callback->GetPasswordState(pwdDefined, pwdAsked, pwd) == S_OK &&
        pwdAsked &&
        pwdDefined &&
        !pwd.IsEmpty())
    {
      ::K7BasePasswordVaultRecordSuccess(pwd);
    }
  }
#endif

  return callback->ExtractResult(result);
}

/* v9.31: BUG was fixed:
   Sorted list for file paths was sorted with case insensitive compare function.
   But FindInSorted function did binary search via case sensitive compare function */

int Find_FileName_InSortedVector(const UStringVector &fileNames, const UString &name);
int Find_FileName_InSortedVector(const UStringVector &fileNames, const UString &name)
{
  unsigned left = 0, right = fileNames.Size();
  while (left != right)
  {
    const unsigned mid = (unsigned)(((size_t)left + (size_t)right) / 2);
    const UString &midVal = fileNames[mid];
    const int comp = CompareFileNames(name, midVal);
    if (comp == 0)
      return (int)mid;
    if (comp < 0)
      right = mid;
    else
      left = mid + 1;
  }
  return -1;
}



HRESULT Extract(
    // DECL_EXTERNAL_CODECS_LOC_VARS
    CCodecs *codecs,
    const CObjectVector<COpenType> &types,
    const CIntVector &excludedFormats,
    UStringVector &arcPaths, UStringVector &arcPathsFull,
    const NWildcard::CCensorNode &wildcardCensor,
    const CExtractOptions &options,
    IOpenCallbackUI *openCallback,
    IExtractCallbackUI *extractCallback,
    IFolderArchiveExtractCallback *faeCallback,
    #ifndef Z7_SFX
    IHashCalc *hash,
    #endif
    UString &errorMessage,
    CDecompressStat &st)
{
  st.Clear();
  UInt64 totalPackSize = 0;
  CRecordVector<UInt64> arcSizes;

  unsigned numArcs = options.StdInMode ? 1 : arcPaths.Size();

  unsigned i;
  
  for (i = 0; i < numArcs; i++)
  {
    NFind::CFileInfo fi;
    fi.Size = 0;
    if (!options.StdInMode)
    {
      const FString arcPath = us2fs(arcPaths[i]);
      if (!fi.Find_FollowLink(arcPath))
      {
        const HRESULT errorCode = GetLastError_noZero_HRESULT();
        SetErrorMessage("Cannot find archive file", arcPath, errorCode, errorMessage);
        return errorCode;
      }
      if (fi.IsDir())
      {
        HRESULT errorCode = E_FAIL;
        SetErrorMessage("The item is a directory", arcPath, errorCode, errorMessage);
        return errorCode;
      }
    }
    arcSizes.Add(fi.Size);
    totalPackSize += fi.Size;
  }

  CBoolArr skipArcs(numArcs);
  for (i = 0; i < numArcs; i++)
    skipArcs[i] = false;

  CArchiveExtractCallback *ecs = new CArchiveExtractCallback;
  CMyComPtr<IArchiveExtractCallback> ec(ecs);
  
  const bool multi = (numArcs > 1);
  
  ecs->InitForMulti(multi,
      options.PathMode,
      options.OverwriteMode,
      options.ZoneMode,
      false // keepEmptyDirParts
      );
  #ifndef Z7_SFX
  ecs->SetHashMethods(hash);
  #endif

  if (multi)
  {
    RINOK(faeCallback->SetTotal(totalPackSize))
  }

  UInt64 totalPackProcessed = 0;
  bool thereAreNotOpenArcs = false;
  
  for (i = 0; i < numArcs; i++)
  {
    if (skipArcs[i])
      continue;

    ecs->InitBeforeNewArchive();

    const UString &arcPath = arcPaths[i];
    NFind::CFileInfo fi;
    if (options.StdInMode)
    {
      // do we need ctime and mtime?
      // fi.ClearBase();
      // fi.Size = 0; // (UInt64)(Int64)-1;
      if (!fi.SetAs_StdInFile())
        return GetLastError_noZero_HRESULT();
    }
    else
    {
      if (!fi.Find_FollowLink(us2fs(arcPath)) || fi.IsDir())
      {
        const HRESULT errorCode = GetLastError_noZero_HRESULT();
        SetErrorMessage("Cannot find archive file", us2fs(arcPath), errorCode, errorMessage);
        return errorCode;
      }
    }

    /*
    #ifndef Z7_NO_CRYPTO
    openCallback->Open_Clear_PasswordWasAsked_Flag();
    #endif
    */

    RINOK(extractCallback->BeforeOpen(arcPath, options.TestMode))
    CArchiveLink arcLink;

    CObjectVector<COpenType> types2 = types;
    /*
    #ifndef Z7_SFX
    if (types.IsEmpty())
    {
      int pos = arcPath.ReverseFind(L'.');
      if (pos >= 0)
      {
        UString s = arcPath.Ptr(pos + 1);
        int index = codecs->FindFormatForExtension(s);
        if (index >= 0 && s.IsEqualTo("001"))
        {
          s = arcPath.Left(pos);
          pos = s.ReverseFind(L'.');
          if (pos >= 0)
          {
            int index2 = codecs->FindFormatForExtension(s.Ptr(pos + 1));
            if (index2 >= 0) // && s.CompareNoCase(L"rar") != 0
            {
              types2.Add(index2);
              types2.Add(index);
            }
          }
        }
      }
    }
    #endif
    */

    COpenOptions op;
    #ifndef Z7_SFX
    op.props = &options.Properties;
    #endif
    op.codecs = codecs;
    op.types = &types2;
    op.excludedFormats = &excludedFormats;
    op.stdInMode = options.StdInMode;
    op.stream = NULL;
    op.filePath = arcPath;

    HRESULT result = S_OK;
    bool passwordRecordedInOpen = false;
#if !defined(Z7_SFX) && !defined(Z7_NO_CRYPTO)
    bool initialPwdDefined = false;
    bool initialPwdAsked = false;
    UString initialPwd;
    const bool hasPwdState = (extractCallback->GetPasswordState(initialPwdDefined, initialPwdAsked, initialPwd) == S_OK);
    const MO_UINT32 openTimeoutSeconds = ::K7BaseGetAutoPasswordTimeoutSeconds();
    const MO_UINT32 openVaultCount = ::K7BasePasswordVaultGetCount();

    if (hasPwdState && !initialPwdDefined && !options.StdInMode && openTimeoutSeconds > 0 && openVaultCount > 0)
    {
      CAutoOpenCallbackProxy proxy(openCallback);
      proxy.SuppressDialog = true;
      proxy.UseCandidate = false;
      result = arcLink.Open_Strict(op, &proxy);

      if (result != S_OK && proxy.PasswordWasAsked)
      {
        const ULONGLONG startTick = K7GetMonotonicTickMs();
        const ULONGLONG deadlineTick = startTick + static_cast<ULONGLONG>(openTimeoutSeconds) * 1000ULL;

        // Phase 1: Always test top-5 most frequent passwords single-threaded
        const MO_UINT32 phase1Limit = (openVaultCount < 5) ? openVaultCount : 5;
        MO_UINT32 nextSingleRank = 0;
        for (MO_UINT32 rank = 0; rank < phase1Limit; ++rank)
        {
          nextSingleRank = rank + 1;
          if (K7GetMonotonicTickMs() >= deadlineTick)
            break;
          if (openCallback && openCallback->Open_CheckBreak() != S_OK)
          {
            result = E_ABORT;
            break;
          }

          wchar_t candidateBuf[4096];
          if (MO_RESULT_SUCCESS_OK != ::K7BasePasswordVaultGetPasswordByRank(
              rank, candidateBuf, static_cast<MO_UINT32>((sizeof(candidateBuf) / sizeof(candidateBuf[0])))))
            continue;

          arcLink.Close();
          proxy.CandidatePassword = candidateBuf;
          proxy.UseCandidate = true;
          proxy.PasswordWasAsked = false;
          ::SecureZeroMemory(candidateBuf, sizeof(candidateBuf));

          result = arcLink.Open_Strict(op, &proxy);
          if (result == S_OK)
          {
            ::K7BasePasswordVaultRecordSuccess(proxy.CandidatePassword);
            extractCallback->SetPassword(proxy.CandidatePassword);
            passwordRecordedInOpen = true;
            break;
          }
        }

        // Phase 2: Adaptive CPU + RAM Safe Hybrid for heavy local headers (.7z / .rar)
        std::vector<BYTE> testedFlags;
        bool useFallbackSingle = true;
        if (result != S_OK &&
            result != E_ABORT &&
            nextSingleRank < openVaultCount &&
            K7GetMonotonicTickMs() < deadlineTick &&
            op.stream == NULL &&
            K7IsSafeParallelHeaderArchive_U(op.filePath))
        {
          const unsigned workers = K7ComputeSafeProbeThreads_U(openVaultCount - nextSingleRank);
          if (workers > 1)
          {
            arcLink.Close();
            CParallelOpenShared_U shared;
            shared.BaseOptions = &op;
            shared.VaultCount = openVaultCount;
            shared.DeadlineTick = deadlineTick;
            shared.NextRank = static_cast<LONG>(nextSingleRank);
            shared.StopFlag = 0;
            shared.FoundFlag = 0;
            shared.IoFallbackFlag = 0;
            shared.FinishedWorkers = 0;
            shared.TestedFlags.assign(openVaultCount, 0);
            for (MO_UINT32 r = 0; r < nextSingleRank; ++r)
              shared.TestedFlags[r] = 1;
            ::InitializeCriticalSection(&shared.VaultCs);
            ::InitializeCriticalSection(&shared.ResultCs);

            HANDLE handles[4] = {};
            unsigned created = 0;
            for (unsigned i = 0; i < workers && i < 4; ++i)
            {
              HANDLE h = ::CreateThread(NULL, 0, K7ParallelOpenWorker_U, &shared, 0, NULL);
              if (h)
              {
                ::SetThreadPriority(h, THREAD_PRIORITY_BELOW_NORMAL);
                handles[created++] = h;
              }
            }

            bool userAborted = false;
            if (created > 0)
            {
              for (;;)
              {
                if (::InterlockedCompareExchange(&shared.FinishedWorkers, 0, 0) >= static_cast<LONG>(created))
                  break;
                if (K7GetMonotonicTickMs() >= deadlineTick)
                {
                  ::InterlockedExchange(&shared.StopFlag, 1);
                  break;
                }
                if (openCallback && openCallback->Open_CheckBreak() != S_OK)
                {
                  userAborted = true;
                  ::InterlockedExchange(&shared.StopFlag, 1);
                  break;
                }
                if (::WaitForMultipleObjects(created, handles, TRUE, 25) == WAIT_OBJECT_0)
                  break;
              }

              ::WaitForMultipleObjects(created, handles, TRUE, INFINITE);
              for (unsigned i = 0; i < created; ++i)
                ::CloseHandle(handles[i]);
            }

            ::DeleteCriticalSection(&shared.ResultCs);
            ::DeleteCriticalSection(&shared.VaultCs);

            if (shared.FoundFlag != 0 && !shared.WinningPassword.IsEmpty())
            {
              arcLink.Close();
              proxy.CandidatePassword = shared.WinningPassword;
              proxy.UseCandidate = true;
              proxy.PasswordWasAsked = false;
              K7ZeroUString_U(shared.WinningPassword);

              result = arcLink.Open_Strict(op, &proxy);
              if (result == S_OK)
              {
                ::K7BasePasswordVaultRecordSuccess(proxy.CandidatePassword);
                extractCallback->SetPassword(proxy.CandidatePassword);
                passwordRecordedInOpen = true;
              }
              useFallbackSingle = false;
            }
            else if (userAborted)
            {
              K7ZeroUString_U(shared.WinningPassword);
              result = E_ABORT;
              useFallbackSingle = false;
            }
            else if (shared.IoFallbackFlag != 0)
            {
              testedFlags.swap(shared.TestedFlags);
              useFallbackSingle = true;
            }
            else
            {
              useFallbackSingle = false;
            }
          }
        }

        // Single-threaded path (for ZIP / old CPUs / low RAM / antivirus lock fallback)
        if (useFallbackSingle && result != S_OK && result != E_ABORT)
        {
          for (MO_UINT32 rank = nextSingleRank; rank < openVaultCount; ++rank)
          {
            if (!testedFlags.empty() && testedFlags[rank] != 0)
              continue;
            if (K7GetMonotonicTickMs() >= deadlineTick)
              break;
            if (openCallback && openCallback->Open_CheckBreak() != S_OK)
            {
              result = E_ABORT;
              break;
            }

            wchar_t candidateBuf[4096];
            if (MO_RESULT_SUCCESS_OK != ::K7BasePasswordVaultGetPasswordByRank(
                rank, candidateBuf, static_cast<MO_UINT32>((sizeof(candidateBuf) / sizeof(candidateBuf[0])))))
              continue;

            arcLink.Close();
            proxy.CandidatePassword = candidateBuf;
            proxy.UseCandidate = true;
            proxy.PasswordWasAsked = false;
            ::SecureZeroMemory(candidateBuf, sizeof(candidateBuf));

            result = arcLink.Open_Strict(op, &proxy);
            if (result == S_OK)
            {
              ::K7BasePasswordVaultRecordSuccess(proxy.CandidatePassword);
              extractCallback->SetPassword(proxy.CandidatePassword);
              passwordRecordedInOpen = true;
              break;
            }
          }
        }

        if (result != S_OK && result != E_ABORT && (!openCallback || openCallback->Open_CheckBreak() == S_OK))
        {
          bool wrongAttempt = false;
          while (result != S_OK && (!openCallback || openCallback->Open_CheckBreak() == S_OK))
          {
            UString manualPwd;
            const HRESULT promptHr = extractCallback->PromptPassword(wrongAttempt, manualPwd);
            if (promptHr == E_NOTIMPL)
            {
              arcLink.Close();
              result = arcLink.Open_Strict(op, openCallback);
              break;
            }
            if (promptHr != S_OK)
            {
              result = promptHr;
              break;
            }

            arcLink.Close();
            proxy.CandidatePassword = manualPwd;
            proxy.UseCandidate = true;
            proxy.SuppressDialog = true;
            proxy.PasswordWasAsked = false;
            K7ZeroUString_U(manualPwd);

            result = arcLink.Open_Strict(op, &proxy);
            if (result == S_OK)
            {
              if (proxy.PasswordWasAsked && !proxy.CandidatePassword.IsEmpty())
              {
                ::K7BasePasswordVaultRecordSuccess(proxy.CandidatePassword);
                extractCallback->SetPassword(proxy.CandidatePassword);
                passwordRecordedInOpen = true;
              }
              K7ZeroUString_U(proxy.CandidatePassword);
              break;
            }
            K7ZeroUString_U(proxy.CandidatePassword);
            if (result == E_ABORT || !proxy.PasswordWasAsked)
              break;
            wrongAttempt = true;
          }
        }
      }
    }
    else
    {
      if (hasPwdState && !options.StdInMode)
      {
        CAutoOpenCallbackProxy proxy(openCallback);
        proxy.UseCandidate = initialPwdDefined;
        proxy.CandidatePassword = initialPwd;
        proxy.SuppressDialog = initialPwdDefined;
        proxy.PasswordWasAsked = false;

        result = arcLink.Open_Strict(op, initialPwdDefined ? static_cast<IOpenCallbackUI*>(&proxy) : openCallback);
        K7ZeroUString_U(proxy.CandidatePassword);

        if (result != S_OK && result != E_ABORT &&
            ((initialPwdDefined && proxy.PasswordWasAsked) || (!initialPwdDefined)))
        {
          bool needRetry = (initialPwdDefined && proxy.PasswordWasAsked);
          if (!needRetry && !initialPwdDefined)
          {
            bool pwdAfterDef = false, pwdAfterAsk = false;
            UString pwdAfterTmp;
            if (extractCallback->GetPasswordState(pwdAfterDef, pwdAfterAsk, pwdAfterTmp) == S_OK &&
                pwdAfterAsk && pwdAfterDef)
            {
              needRetry = true;
            }
            K7ZeroUString_U(pwdAfterTmp);
          }

          if (needRetry)
          {
            while (result != S_OK && (!openCallback || openCallback->Open_CheckBreak() == S_OK))
            {
              UString manualPwd;
              const HRESULT promptHr = extractCallback->PromptPassword(true, manualPwd);
              if (promptHr == E_NOTIMPL)
                break;
              if (promptHr != S_OK)
              {
                result = promptHr;
                break;
              }

              arcLink.Close();
              proxy.CandidatePassword = manualPwd;
              proxy.UseCandidate = true;
              proxy.SuppressDialog = true;
              proxy.PasswordWasAsked = false;
              K7ZeroUString_U(manualPwd);

              result = arcLink.Open_Strict(op, &proxy);
              if (result == S_OK)
              {
                if (proxy.PasswordWasAsked && !proxy.CandidatePassword.IsEmpty())
                {
                  ::K7BasePasswordVaultRecordSuccess(proxy.CandidatePassword);
                  extractCallback->SetPassword(proxy.CandidatePassword);
                  passwordRecordedInOpen = true;
                }
                K7ZeroUString_U(proxy.CandidatePassword);
                break;
              }
              K7ZeroUString_U(proxy.CandidatePassword);
              if (result == E_ABORT || !proxy.PasswordWasAsked)
                break;
            }
          }
        }
      }
      else
      {
        result = arcLink.Open_Strict(op, openCallback);
      }
    }
    if (!passwordRecordedInOpen && result == S_OK && hasPwdState && !initialPwdDefined)
    {
      bool pwdAfterDefined = false;
      bool pwdAfterAsked = false;
      UString pwdAfter;
      if (extractCallback->GetPasswordState(pwdAfterDefined, pwdAfterAsked, pwdAfter) == S_OK &&
          pwdAfterAsked &&
          pwdAfterDefined &&
          !pwdAfter.IsEmpty())
      {
        ::K7BasePasswordVaultRecordSuccess(pwdAfter);
        passwordRecordedInOpen = true;
      }
    }
#else
    result = arcLink.Open_Strict(op, openCallback);
#endif

    if (result == E_ABORT)
      return result;

    // arcLink.Set_ErrorsText();
    RINOK(extractCallback->OpenResult(codecs, arcLink, arcPath, result))

    if (result != S_OK)
    {
      thereAreNotOpenArcs = true;
      if (!options.StdInMode)
        totalPackProcessed += fi.Size;
      continue;
    }

   #if defined(_WIN32) && !defined(UNDER_CE) && !defined(Z7_SFX)
    if (options.ZoneMode != NExtract::NZoneIdMode::kNone
        && !options.StdInMode)
    {
      ReadZoneFile_Of_BaseFile(us2fs(arcPath), ecs->ZoneBuf);
    }
   #endif
    

    if (arcLink.Arcs.Size() != 0)
    {
      if (arcLink.GetArc()->IsHashHandler(op))
      {
        if (!options.TestMode)
        {
          /* real Extracting to files is possible.
             But user can think that hash archive contains real files.
             So we block extracting here. */
          // v23.00 : we don't break process.
          RINOK(extractCallback->OpenResult(codecs, arcLink, arcPath, E_NOTIMPL))
          thereAreNotOpenArcs = true;
          if (!options.StdInMode)
            totalPackProcessed += fi.Size;
          continue;
          // return E_NOTIMPL; // before v23
        }
        FString dirPrefix = us2fs(options.HashDir);
        if (dirPrefix.IsEmpty())
        {
          if (!NFile::NDir::GetOnlyDirPrefix(us2fs(arcPath), dirPrefix))
          {
            // return GetLastError_noZero_HRESULT();
          }
        }
        if (!dirPrefix.IsEmpty())
          NName::NormalizeDirPathPrefix(dirPrefix);
        ecs->DirPathPrefix_for_HashFiles = dirPrefix;
      }
    }

    if (!options.StdInMode)
    {
      // numVolumes += arcLink.VolumePaths.Size();
      // arcLink.VolumesSize;

      // totalPackSize -= DeleteUsedFileNamesFromList(arcLink, i + 1, arcPaths, arcPathsFull, &arcSizes);
      // numArcs = arcPaths.Size();
      if (arcLink.VolumePaths.Size() != 0)
      {
        Int64 correctionSize = (Int64)arcLink.VolumesSize;
        FOR_VECTOR (v, arcLink.VolumePaths)
        {
          int index = Find_FileName_InSortedVector(arcPathsFull, arcLink.VolumePaths[v]);
          if (index >= 0)
          {
            if ((unsigned)index > i)
            {
              skipArcs[(unsigned)index] = true;
              correctionSize -= arcSizes[(unsigned)index];
            }
          }
        }
        if (correctionSize != 0)
        {
          Int64 newPackSize = (Int64)totalPackSize + correctionSize;
          if (newPackSize < 0)
            newPackSize = 0;
          totalPackSize = (UInt64)newPackSize;
          RINOK(faeCallback->SetTotal(totalPackSize))
        }
      }
    }

    /*
    // Now openCallback and extractCallback use same object. So we don't need to send password.

    #ifndef Z7_NO_CRYPTO
    bool passwordIsDefined;
    UString password;
    RINOK(openCallback->Open_GetPasswordIfAny(passwordIsDefined, password))
    if (passwordIsDefined)
    {
      RINOK(extractCallback->SetPassword(password))
    }
    #endif
    */

    CArc &arc = arcLink.Arcs.Back();
    arc.MTime.Def = !options.StdInMode
        #ifdef _WIN32
        && !fi.IsDevice
        #endif
        ;
    if (arc.MTime.Def)
      arc.MTime.Set_From_FiTime(fi.MTime);

    UInt64 packProcessed;
    const bool calcCrc =
        #ifndef Z7_SFX
          (hash != NULL);
        #else
          false;
        #endif

    RINOK(DecompressArchive(
        codecs,
        arcLink,
        fi.Size + arcLink.VolumesSize,
        wildcardCensor,
        options,
        calcCrc,
        extractCallback, faeCallback, ecs,
        errorMessage, packProcessed, passwordRecordedInOpen))

    if (!options.StdInMode)
      packProcessed = fi.Size + arcLink.VolumesSize;
    totalPackProcessed += packProcessed;
    ecs->LocalProgressSpec->InSize += packProcessed;
    ecs->LocalProgressSpec->OutSize = ecs->UnpackSize;
    if (!errorMessage.IsEmpty())
      return E_FAIL;
  }

  if (multi || thereAreNotOpenArcs)
  {
    RINOK(faeCallback->SetTotal(totalPackSize))
    RINOK(faeCallback->SetCompleted(&totalPackProcessed))
  }

  st.NumFolders = ecs->NumFolders;
  st.NumFiles = ecs->NumFiles;
  st.NumAltStreams = ecs->NumAltStreams;
  st.UnpackSize = ecs->UnpackSize;
  st.AltStreams_UnpackSize = ecs->AltStreams_UnpackSize;
  st.NumArchives = arcPaths.Size();
  st.PackSize = ecs->LocalProgressSpec->InSize;
  // **************** NanaZip Modification Start ****************
  st.OutDir = ecs->OutDir;
  // **************** NanaZip Modification End ****************
  return S_OK;
}
