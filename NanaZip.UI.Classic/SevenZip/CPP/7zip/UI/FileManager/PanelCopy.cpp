/// PanelCopy.cpp

#include "StdAfx.h"

#include "../../../Common/MyException.h"

#include "../Common/ZipRegistry.h"

#include "../GUI/HashGUI.h"

#include "ExtractCallback.h"
#ifndef _NO_CRYPTO
#include "PasswordDialog.h"
#endif
#include "LangUtils.h"
#include "Panel.h"
#include "resource.h"
#include "UpdateCallback100.h"

#include "../../../Common/StringConvert.h"
#include "../../../Windows/PropVariant.h"
#include "../../PropID.h"
#include "../Agent/Agent.h"
#include <K7Base.h>

using namespace NWindows;

class CPanelCopyThread: public CProgressThreadVirt
{
  bool ResultsWereShown;
  bool NeedShowRes;

  HRESULT ProcessVirt();
  virtual void ProcessWasFinished_GuiVirt();
public:
  const CCopyToOptions *options;
  CMyComPtr<IFolderOperations> FolderOperations;
  CRecordVector<UInt32> Indices;
  CExtractCallbackImp *ExtractCallbackSpec;
  CMyComPtr<IFolderOperationsExtractCallback> ExtractCallback;

  CHashBundle Hash;
  // UString FirstFilePath;

  // HRESULT Result2;

  void ShowFinalResults(HWND hwnd);

  CPanelCopyThread():
    ResultsWereShown(false),
    NeedShowRes(false)
    // , Result2(E_FAIL)
    {}
};

void CPanelCopyThread::ShowFinalResults(HWND hwnd)
{
  if (NeedShowRes)
  if (!ResultsWereShown)
  {
    ResultsWereShown = true;
    ShowHashResults(Hash, hwnd);
  }
}

void CPanelCopyThread::ProcessWasFinished_GuiVirt()
{
  ShowFinalResults(*this);
}

namespace
{
  static void K7ZeroUString_PC(UString &s)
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

  class CAutoPasswordProbeCallback :
    public IArchiveExtractCallback,
    public ICryptoGetTextPassword,
    public CMyUnknownImp
  {
  public:
    UString CandidatePassword;
    ULONGLONG DeadlineTick;
    CProgressSync *Sync;
    bool AllowEarlyVerify;
    bool EarlyVerified;
    bool PasswordWasAsked;
    bool Succeeded;
    bool Failed;
    Int32 LastAskMode;

    CAutoPasswordProbeCallback() :
      DeadlineTick(0),
      Sync(NULL),
      AllowEarlyVerify(false),
      EarlyVerified(false),
      PasswordWasAsked(false),
      Succeeded(false),
      Failed(false),
      LastAskMode(-1)
    {}

    MY_UNKNOWN_IMP3(IArchiveExtractCallback, IProgress, ICryptoGetTextPassword)

    STDMETHOD(SetTotal)(UInt64 /* total */)
    {
      return CheckAbort();
    }

    STDMETHOD(SetCompleted)(const UInt64 *completeValue)
    {
      if (AllowEarlyVerify && PasswordWasAsked && !Failed &&
          completeValue && *completeValue >= (4ULL * 1024ULL * 1024ULL))
      {
        EarlyVerified = true;
        return E_ABORT;
      }
      return CheckAbort();
    }

    STDMETHOD(GetStream)(UInt32 /* index */, ISequentialOutStream **outStream, Int32 askExtractMode)
    {
      *outStream = NULL;
      LastAskMode = askExtractMode;
      return CheckAbort();
    }

    STDMETHOD(PrepareOperation)(Int32 askExtractMode)
    {
      LastAskMode = askExtractMode;
      return CheckAbort();
    }

    STDMETHOD(SetOperationResult)(Int32 opRes)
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

    STDMETHOD(CryptoGetTextPassword)(BSTR *password)
    {
      PasswordWasAsked = true;
      return StringToBstr(CandidatePassword, password);
    }

  private:
    HRESULT CheckAbort()
    {
      if (Sync)
      {
        const HRESULT stopRes = Sync->CheckStop();
        if (stopRes != S_OK)
          return stopRes;
      }
      if (DeadlineTick != 0 && ::GetTickCount64() >= DeadlineTick)
        return E_ABORT;
      return S_OK;
    }
  };

  static bool ReadPropBoolSafe(IInArchive *archive, UInt32 index, PROPID propId, bool defaultVal)
  {
    NWindows::NCOM::CPropVariant prop;
    if (archive->GetProperty(index, propId, &prop) == S_OK && prop.vt == VT_BOOL)
      return prop.boolVal != VARIANT_FALSE;
    return defaultVal;
  }

  static bool ReadArcPropBoolSafe(IInArchive *archive, PROPID propId, bool defaultVal)
  {
    NWindows::NCOM::CPropVariant prop;
    if (archive->GetArchiveProperty(propId, &prop) == S_OK && prop.vt == VT_BOOL)
      return prop.boolVal != VARIANT_FALSE;
    return defaultVal;
  }

  static bool ReadPropUInt64Safe(IInArchive *archive, UInt32 index, PROPID propId, UInt64 &val)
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

  static bool FindBestEncryptedProbeIndex(
      IInArchive *archive,
      const CUIntVector &realIndices,
      UInt32 &outIndex,
      UInt64 &outSize)
  {
    const bool isSolid = ReadArcPropBoolSafe(archive, kpidSolid, false);

    bool foundNonEmpty = false;
    UInt64 bestNonEmptySize = static_cast<UInt64>(-1);
    UInt32 bestNonEmpty = 0;

    bool foundAny = false;
    UInt32 firstAny = 0;

    FOR_VECTOR (i, realIndices)
    {
      const UInt32 arcIdx = realIndices[i];
      if (ReadPropBoolSafe(archive, arcIdx, kpidIsDir, false))
        continue;
      if (!ReadPropBoolSafe(archive, arcIdx, kpidEncrypted, false))
        continue;

      UInt64 itemSize = 0;
      const bool hasSize = ReadPropUInt64Safe(archive, arcIdx, kpidSize, itemSize);
      if (hasSize && itemSize > 0)
      {
        if (isSolid)
        {
          // For Solid .7z/.rar, pick lowest archive index so we don't decompress preceding solid files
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
HRESULT CPanelCopyThread::ProcessVirt()
{
  /*
  CMyComPtr<IFolderSetReplaceAltStreamCharsMode> iReplace;
  FolderOperations.QueryInterface(IID_IFolderSetReplaceAltStreamCharsMode, &iReplace);
  if (iReplace)
  {
    RINOK(iReplace->SetReplaceAltStreamCharsMode(ReplaceAltStreamChars ? 1 : 0));
  }
  */

  HRESULT result2;

  // **************** NanaZip Modification Start ****************
  // Backported from 24.09.
  if (FolderOperations)
  {
    {
      CMyComPtr<IFolderSetZoneIdMode> setZoneMode;
      FolderOperations.QueryInterface(IID_IFolderSetZoneIdMode, &setZoneMode);
      if (setZoneMode)
      {
        RINOK(setZoneMode->SetZoneIdMode(options->ZoneIdMode))
      }
    }
    {
      CMyComPtr<IFolderSetZoneIdFile> setZoneFile;
      FolderOperations.QueryInterface(IID_IFolderSetZoneIdFile, &setZoneFile);
      if (setZoneFile)
      {
        RINOK(setZoneFile->SetZoneIdFile(options->ZoneBuf, (UInt32)options->ZoneBuf.Size()))
      }
    }
  }
  // **************** NanaZip Modification End ****************

  const bool initialPasswordDefined = ExtractCallbackSpec->PasswordIsDefined;
  bool passwordAutoMatched = false;

#ifndef _NO_CRYPTO
  if (!initialPasswordDefined && FolderOperations && !Indices.IsEmpty())
  {
    CMyComPtr<IArchiveFolderInternal> afi;
    FolderOperations.QueryInterface(IID_IArchiveFolderInternal, (void **)&afi);
    CAgentFolder *agentFolder = NULL;
    if (afi && afi->GetAgentFolder(&agentFolder) == S_OK &&
        agentFolder && agentFolder->_agentSpec)
    {
      IInArchive *archive = agentFolder->_agentSpec->GetArchive();
      if (archive)
      {
        CUIntVector realIndices;
        agentFolder->GetRealIndices(
            &Indices.Front(),
            Indices.Size(),
            options->includeAltStreams,
            true,
            realIndices);

        UInt32 probeIndex = 0;
        UInt64 probeSize = 0;
        if (FindBestEncryptedProbeIndex(archive, realIndices, probeIndex, probeSize))
        {
          const bool allowEarlyVerify = (probeSize > (32ULL * 1024ULL * 1024ULL));
          bool archiveActuallyAskedPassword = true;

          const MO_UINT32 timeoutSeconds = ::K7BaseGetAutoPasswordTimeoutSeconds();
          const MO_UINT32 vaultCount = ::K7BasePasswordVaultGetCount();
          if (timeoutSeconds > 0 && vaultCount > 0)
          {
            const ULONGLONG startTick = ::GetTickCount64();
            const ULONGLONG deadlineTick = startTick + static_cast<ULONGLONG>(timeoutSeconds) * 1000ULL;

            for (MO_UINT32 rank = 0; rank < vaultCount; ++rank)
            {
              if (::GetTickCount64() >= deadlineTick)
                break;
              if (ExtractCallbackSpec->ProgressDialog &&
                  ExtractCallbackSpec->ProgressDialog->Sync.CheckStop() != S_OK)
                return E_ABORT;

              wchar_t candidateBuf[4096];
              if (MO_RESULT_SUCCESS_OK != ::K7BasePasswordVaultGetPasswordByRank(
                  rank, candidateBuf, static_cast<MO_UINT32>(ARRAY_SIZE(candidateBuf))))
                continue;

              CAutoPasswordProbeCallback *probeSpec = new CAutoPasswordProbeCallback();
              CMyComPtr<IArchiveExtractCallback> probeCb = probeSpec;
              probeSpec->CandidatePassword = candidateBuf;
              probeSpec->DeadlineTick = deadlineTick;
              probeSpec->AllowEarlyVerify = allowEarlyVerify;
              probeSpec->Sync = ExtractCallbackSpec->ProgressDialog ? &ExtractCallbackSpec->ProgressDialog->Sync : NULL;
              ::SecureZeroMemory(candidateBuf, sizeof(candidateBuf));

              const HRESULT probeHr = archive->Extract(&probeIndex, 1, 1, probeCb);
              const bool fullVerified = (probeHr == S_OK && probeSpec->PasswordWasAsked && probeSpec->Succeeded && !probeSpec->Failed);
              const bool earlyOk = (probeSpec->EarlyVerified && probeSpec->PasswordWasAsked && !probeSpec->Failed);

              if (fullVerified || earlyOk)
              {
                ExtractCallbackSpec->Password = probeSpec->CandidatePassword;
                ExtractCallbackSpec->PasswordIsDefined = true;
                ExtractCallbackSpec->PasswordWasAsked = true;
                if (fullVerified && probeSize > 0 && !ExtractCallbackSpec->Password.IsEmpty())
                {
                  ::K7BasePasswordVaultRecordSuccess(ExtractCallbackSpec->Password);
                  passwordAutoMatched = true;
                }
                K7ZeroUString_PC(probeSpec->CandidatePassword);
                break;
              }
              K7ZeroUString_PC(probeSpec->CandidatePassword);
              if (!probeSpec->PasswordWasAsked)
              {
                archiveActuallyAskedPassword = false;
                break;
              }
            }
          }

          // Instant retry loop for manual password entry (zero extra clicks on wrong password)
          if (!ExtractCallbackSpec->PasswordIsDefined && archiveActuallyAskedPassword)
          {
            bool wrongAttempt = false;
            for (;;)
            {
              if (ExtractCallbackSpec->ProgressDialog &&
                  ExtractCallbackSpec->ProgressDialog->Sync.CheckStop() != S_OK)
                return E_ABORT;

              CPasswordDialog dialog;
              dialog.ShowPassword = true;
              if (wrongAttempt)
                dialog.PromptText = L"Wrong password. Try again:";
              if (ExtractCallbackSpec->ProgressDialog)
                ExtractCallbackSpec->ProgressDialog->WaitCreating();
              HWND parentHwnd = ExtractCallbackSpec->ProgressDialog ? (HWND)(*ExtractCallbackSpec->ProgressDialog) : NULL;
              if (dialog.Create(parentHwnd) != IDOK)
                return E_ABORT;

              UString enteredPwd = dialog.Password;
              NExtract::Save_ShowPassword(dialog.ShowPassword);

              CAutoPasswordProbeCallback *probeSpec = new CAutoPasswordProbeCallback();
              CMyComPtr<IArchiveExtractCallback> probeCb = probeSpec;
              probeSpec->CandidatePassword = enteredPwd;
              probeSpec->DeadlineTick = 0;
              probeSpec->AllowEarlyVerify = allowEarlyVerify;
              probeSpec->Sync = ExtractCallbackSpec->ProgressDialog ? &ExtractCallbackSpec->ProgressDialog->Sync : NULL;

              const HRESULT probeHr = archive->Extract(&probeIndex, 1, 1, probeCb);
              if (ExtractCallbackSpec->ProgressDialog &&
                  ExtractCallbackSpec->ProgressDialog->Sync.CheckStop() != S_OK)
              {
                K7ZeroUString_PC(enteredPwd);
                K7ZeroUString_PC(probeSpec->CandidatePassword);
                return E_ABORT;
              }

              const bool fullVerified = (probeHr == S_OK && probeSpec->PasswordWasAsked && probeSpec->Succeeded && !probeSpec->Failed);
              const bool earlyOk = (probeSpec->EarlyVerified && probeSpec->PasswordWasAsked && !probeSpec->Failed);

              if (fullVerified || earlyOk)
              {
                ExtractCallbackSpec->Password = enteredPwd;
                ExtractCallbackSpec->PasswordIsDefined = true;
                ExtractCallbackSpec->PasswordWasAsked = true;
                if (fullVerified && probeSize > 0 && !enteredPwd.IsEmpty())
                {
                  ::K7BasePasswordVaultRecordSuccess(enteredPwd);
                  passwordAutoMatched = true;
                }
                K7ZeroUString_PC(enteredPwd);
                K7ZeroUString_PC(probeSpec->CandidatePassword);
                break;
              }

              K7ZeroUString_PC(probeSpec->CandidatePassword);
              if (!probeSpec->PasswordWasAsked)
              {
                ExtractCallbackSpec->Password = enteredPwd;
                ExtractCallbackSpec->PasswordIsDefined = !enteredPwd.IsEmpty();
                K7ZeroUString_PC(enteredPwd);
                break;
              }

              K7ZeroUString_PC(enteredPwd);
              wrongAttempt = true;
            }
          }
        }
      }
    }
  }
#endif
  if (options->testMode)
  {
    CMyComPtr<IArchiveFolder> archiveFolder;
    FolderOperations.QueryInterface(IID_IArchiveFolder, &archiveFolder);
    if (!archiveFolder)
      return E_NOTIMPL;
    CMyComPtr<IFolderArchiveExtractCallback> extractCallback2;
    RINOK(ExtractCallback.QueryInterface(IID_IFolderArchiveExtractCallback, &extractCallback2));
    NExtract::NPathMode::EEnum pathMode =
        NExtract::NPathMode::kCurPaths;
        // NExtract::NPathMode::kFullPathnames;
    result2 = archiveFolder->Extract(&Indices.Front(), Indices.Size(),
        BoolToInt(options->includeAltStreams),
        BoolToInt(options->replaceAltStreamChars),
        pathMode, NExtract::NOverwriteMode::kAsk,
        options->folder, BoolToInt(true), extractCallback2);
  }
  else
    result2 = FolderOperations->CopyTo(
      BoolToInt(options->moveMode),
      &Indices.Front(), Indices.Size(),
      BoolToInt(options->includeAltStreams),
      BoolToInt(options->replaceAltStreamChars),
      options->folder, ExtractCallback);

  if (!passwordAutoMatched &&
      !initialPasswordDefined &&
      result2 == S_OK &&
      ExtractCallbackSpec->IsOK() &&
      !ExtractCallbackSpec->ThereAreMessageErrors &&
      ExtractCallbackSpec->PasswordWasAsked &&
      ExtractCallbackSpec->PasswordIsDefined &&
      !ExtractCallbackSpec->Password.IsEmpty())
  {
    ::K7BasePasswordVaultRecordSuccess(ExtractCallbackSpec->Password);
  }

  if (result2 == S_OK && !ExtractCallbackSpec->ThereAreMessageErrors)
  {
    if (!options->hashMethods.IsEmpty())
      NeedShowRes = true;
    else if (options->testMode)
    {
      CProgressMessageBoxPair &pair = GetMessagePair(false); // GetMessagePair(ExtractCallbackSpec->Hash.NumErrors != 0);
      AddHashBundleRes(pair.Message, Hash);
    }
  }

  return result2;
}


/*
#ifdef EXTERNAL_CODECS

static void ThrowException_if_Error(HRESULT res)
{
  if (res != S_OK)
    throw CSystemException(res);
}

#endif
*/

// **************** NanaZip Modification Start ****************
// Backported from 24.09.
void CPanel::Get_ZoneId_Stream_from_ParentFolders(CByteBuffer &buf)
{
  // we suppose that ZoneId of top parent has priority over ZoneId from childs.
  FOR_VECTOR (i, _parentFolders)
  {
    // _parentFolders[0] = is top level archive
    // _parentFolders[1 ... ].isVirtual == true is possible
    //           if extracted size meets size conditions derived from g_RAM_Size.
    const CFolderLink &fl = _parentFolders[i];
    if (fl.IsVirtual)
    {
      if (fl.ZoneBuf.Size() != 0)
      {
        buf = fl.ZoneBuf;
        return;
      }
    }
    else if (!fl.FilePath.IsEmpty())
    {
      ReadZoneFile_Of_BaseFile(fl.FilePath, buf);
      if (buf.Size() != 0)
        return;
    }
  }
}
// **************** NanaZip Modification End ****************

HRESULT CPanel::CopyTo(CCopyToOptions &options, const CRecordVector<UInt32> &indices,
    UStringVector *messages,
    bool &usePassword, UString &password)
{
  if (options.NeedRegistryZone && !options.testMode)
  {
    CContextMenuInfo ci;
    ci.Load();
    if (ci.WriteZone != (UInt32)(Int32)-1)
      options.ZoneIdMode = (NExtract::NZoneIdMode::EEnum)(int)(Int32)ci.WriteZone;
  }

  // **************** NanaZip Modification Start ****************
  // Backported from 24.09.
  if (options.ZoneBuf.Size() == 0
      && options.ZoneIdMode != NExtract::NZoneIdMode::kNone)
    Get_ZoneId_Stream_from_ParentFolders(options.ZoneBuf);
  // **************** NanaZip Modification End ****************

  if (IsHashFolder())
  {
    if (!options.testMode)
      return E_NOTIMPL;
  }

  if (!_folderOperations)
  {
    UString errorMessage = LangString(IDS_OPERATION_IS_NOT_SUPPORTED);
    if (options.showErrorMessages)
      MessageBox_Error(errorMessage);
    else if (messages)
      messages->Add(errorMessage);
    return E_FAIL;
  }

  HRESULT res = S_OK;

  {
  /*
  #ifdef EXTERNAL_CODECS
  CExternalCodecs g_ExternalCodecs;
  #endif
  */
  /* extracter.Hash uses g_ExternalCodecs
     extracter must be declared after g_ExternalCodecs for correct destructor order !!! */

  CPanelCopyThread extracter;

  extracter.ExtractCallbackSpec = new CExtractCallbackImp;
  extracter.ExtractCallback = extracter.ExtractCallbackSpec;

  extracter.options = &options;
  extracter.ExtractCallbackSpec->ProgressDialog = &extracter;
  extracter.CompressingMode = false;

  extracter.ExtractCallbackSpec->StreamMode = options.streamMode;


  if (indices.Size() == 1)
  {
    extracter.Hash.FirstFileName = GetItemRelPath(indices[0]);
    extracter.Hash.MainName = extracter.Hash.FirstFileName;
  }

  // **************** NanaZip Modification Start ****************
  // Backported from 24.09.
  // VirtFileSystem -> VirtFileSystemSpec
  if (options.VirtFileSystemSpec)
  {
    extracter.ExtractCallbackSpec->VirtFileSystem = options.VirtFileSystemSpec;
    extracter.ExtractCallbackSpec->VirtFileSystemSpec = options.VirtFileSystemSpec;
  }
  // **************** NanaZip Modification End ****************
  extracter.ExtractCallbackSpec->ProcessAltStreams = options.includeAltStreams;

  if (!options.hashMethods.IsEmpty())
  {
    /* this code is used when we call CRC calculation for files in side archive
       But new code uses global codecs so we don't need to call LoadGlobalCodecs again */

    /*
    #ifdef EXTERNAL_CODECS
    ThrowException_if_Error(LoadGlobalCodecs());
    #endif
    */

    extracter.Hash.SetMethods(EXTERNAL_CODECS_VARS_G options.hashMethods);
    extracter.ExtractCallbackSpec->SetHashMethods(&extracter.Hash);
  }
  else if (options.testMode)
  {
    extracter.ExtractCallbackSpec->SetHashCalc(&extracter.Hash);
  }

  // extracter.Hash.Init();

  UString title;
  {
    UInt32 titleID = IDS_COPYING;
    if (options.moveMode)
      titleID = IDS_MOVING;
    else if (!options.hashMethods.IsEmpty() && options.streamMode)
    {
      titleID = IDS_CHECKSUM_CALCULATING;
      if (options.hashMethods.Size() == 1)
      {
        const UString &s = options.hashMethods[0];
        if (s != L"*")
          title = s;
      }
    }
    else if (options.testMode)
      titleID = IDS_PROGRESS_TESTING;

    if (title.IsEmpty())
      title = LangString(titleID);
  }

  const UString progressWindowTitle ("bzip"); // LangString(IDS_APP_TITLE);

  extracter.MainWindow = GetParent();
  extracter.MainTitle = progressWindowTitle;
  extracter.MainAddTitle = title + L' ';

  extracter.ExtractCallbackSpec->OverwriteMode = NExtract::NOverwriteMode::kAsk;
  extracter.ExtractCallbackSpec->Init();
  extracter.Indices = indices;
  extracter.FolderOperations = _folderOperations;

  extracter.ExtractCallbackSpec->PasswordIsDefined = usePassword;
  extracter.ExtractCallbackSpec->Password = password;

  RINOK(extracter.Create(title, GetParent()));


  if (messages)
    *messages = extracter.Sync.Messages;

  // res = extracter.Result2;
  res = extracter.Result;

  if (res == S_OK && extracter.ExtractCallbackSpec->IsOK())
  {
    usePassword = extracter.ExtractCallbackSpec->PasswordIsDefined;
    password = extracter.ExtractCallbackSpec->Password;
    if (usePassword && !password.IsEmpty() && !_parentFolders.IsEmpty())
    {
      CFolderLink &fl = _parentFolders.Back();
      fl.UsePassword = true;
      fl.Password = password;
    }
  }

  extracter.ShowFinalResults(_window);

  }

  RefreshTitleAlways();
  return res;
}


struct CThreadUpdate
{
  CMyComPtr<IFolderOperations> FolderOperations;
  UString FolderPrefix;
  UStringVector FileNames;
  CRecordVector<const wchar_t *> FileNamePointers;
  CProgressDialog ProgressDialog;
  CMyComPtr<IFolderArchiveUpdateCallback> UpdateCallback;
  CUpdateCallback100Imp *UpdateCallbackSpec;
  HRESULT Result;
  bool MoveMode;

  void Process()
  {
    try
    {
      CProgressCloser closer(ProgressDialog);
      Result = FolderOperations->CopyFrom(
        MoveMode,
        FolderPrefix,
        &FileNamePointers.Front(),
        FileNamePointers.Size(),
        UpdateCallback);
    }
    catch(...) { Result = E_FAIL; }
  }
  static THREAD_FUNC_DECL MyThreadFunction(void *param)
  {
    ((CThreadUpdate *)param)->Process();
    return 0;
  }
};


HRESULT CPanel::CopyFrom(bool moveMode, const UString &folderPrefix, const UStringVector &filePaths,
    bool showErrorMessages, UStringVector *messages)
{
  if (IsHashFolder())
  {
    if (moveMode)
      return E_NOTIMPL;
  }
  // CDisableNotify disableNotify(*this);

  HRESULT res;
  if (!_folderOperations)
    res = E_NOINTERFACE;
  else
  {
  CThreadUpdate updater;
  updater.MoveMode = moveMode;
  updater.UpdateCallbackSpec = new CUpdateCallback100Imp;
  updater.UpdateCallback = updater.UpdateCallbackSpec;
  updater.UpdateCallbackSpec->Init();

  updater.UpdateCallbackSpec->ProgressDialog = &updater.ProgressDialog;

  UString title = LangString(IDS_COPYING);
  UString progressWindowTitle ("bzip"); // LangString(IDS_APP_TITLE);

  updater.ProgressDialog.MainWindow = GetParent();
  updater.ProgressDialog.MainTitle = progressWindowTitle;
  updater.ProgressDialog.MainAddTitle = title + L' ';

  {
    if (!_parentFolders.IsEmpty())
    {
      const CFolderLink &fl = _parentFolders.Back();
      updater.UpdateCallbackSpec->PasswordIsDefined = fl.UsePassword;
      updater.UpdateCallbackSpec->Password = fl.Password;
    }
  }

  updater.FolderOperations = _folderOperations;
  updater.FolderPrefix = folderPrefix;
  updater.FileNames.ClearAndReserve(filePaths.Size());
  unsigned i;
  for (i = 0; i < filePaths.Size(); i++)
    updater.FileNames.AddInReserved(filePaths[i]);
  updater.FileNamePointers.ClearAndReserve(updater.FileNames.Size());
  for (i = 0; i < updater.FileNames.Size(); i++)
    updater.FileNamePointers.AddInReserved(updater.FileNames[i]);

  {
    NWindows::CThread thread;
    RINOK(thread.Create(CThreadUpdate::MyThreadFunction, &updater));
    updater.ProgressDialog.Create(title, thread, GetParent());
  }

  if (messages)
    *messages = updater.ProgressDialog.Sync.Messages;

  res = updater.Result;
  }

  if (res == E_NOINTERFACE)
  {
    UString errorMessage = LangString(IDS_OPERATION_IS_NOT_SUPPORTED);
    if (showErrorMessages)
      MessageBox_Error(errorMessage);
    else if (messages)
      messages->Add(errorMessage);
    return E_ABORT;
  }

  RefreshTitleAlways();
  return res;
}

void CPanel::CopyFromNoAsk(const UStringVector &filePaths)
{
  CDisableTimerProcessing disableTimerProcessing(*this);

  CSelectedState srcSelState;
  SaveSelectedState(srcSelState);

  CDisableNotify disableNotify(*this);

  HRESULT result = CopyFrom(false, L"", filePaths, true, 0);

  if (result != S_OK)
  {
    disableNotify.Restore();
    // For Password:
    SetFocusToList();
    if (result != E_ABORT)
      MessageBox_Error_HRESULT(result);
    return;
  }

  RefreshListCtrl(srcSelState);

  disableNotify.Restore();
  SetFocusToList();
}

void CPanel::CopyFromAsk(const UStringVector &filePaths)
{
  UString title = LangString(IDS_CONFIRM_FILE_COPY);
  UString message = LangString(IDS_WANT_TO_COPY_FILES);
  message += "\n\'";
  message += _currentFolderPrefix;
  message += "\' ?";
  int res = ::MessageBoxW(*(this), message, title, MB_YESNOCANCEL | MB_ICONQUESTION);
  if (res != IDYES)
    return;

  CopyFromNoAsk(filePaths);
}
