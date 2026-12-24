// FileFolderPluginOpen.cpp

#include "StdAfx.h"

#include "resource.h"

#include "../../../Windows/FileName.h"
#include "../../../Windows/Thread.h"

#include "../Agent/Agent.h"
#include "../GUI/ExtractRes.h"

#include "FileFolderPluginOpen.h"
#include "FormatUtils.h"
#include "LangUtils.h"
#include "OpenCallback.h"
#include "PluginLoader.h"
#include "PropertyName.h"
#include "RegistryPlugins.h"
#include <K7Base.h>
#include <vector>

namespace
{
  static void K7ZeroUString_FM(UString &s)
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

  static bool K7IsSafeParallelHeaderArchive_FM(const UString &path)
  {
    if (path.Len() < 4)
      return false;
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
      UString baseName = path.Ptr(static_cast<unsigned>(lastSlash + 1));
      baseName.MakeLower_Ascii();
      if (baseName.Find(L".part") >= 0)
        return false;
      return true;
    }
    return false;
  }

  static unsigned K7ComputeSafeProbeThreads_FM(MO_UINT32 remainingCandidates)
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

  class CParallelFolderOpenCallback_FM final :
    public IArchiveOpenCallback,
    public IProgress,
    public ICryptoGetTextPassword
  {
    volatile LONG _refCount;

  public:
    UString CandidatePassword;
    volatile LONG *StopFlag;
    bool PasswordWasAsked;

    CParallelFolderOpenCallback_FM(volatile LONG *stopFlag) :
      _refCount(0),
      StopFlag(stopFlag),
      PasswordWasAsked(false)
    {}

    virtual ~CParallelFolderOpenCallback_FM() {}

    STDMETHOD(QueryInterface)(REFIID iid, void **outObject)
    {
      if (!outObject)
        return E_POINTER;
      if (::IsEqualGUID(iid, IID_IUnknown))
        *outObject = static_cast<IProgress *>(this);
      else if (::IsEqualGUID(iid, IID_IArchiveOpenCallback))
        *outObject = static_cast<IArchiveOpenCallback *>(this);
      else if (::IsEqualGUID(iid, IID_IProgress))
        *outObject = static_cast<IProgress *>(this);
      else if (::IsEqualGUID(iid, IID_ICryptoGetTextPassword))
        *outObject = static_cast<ICryptoGetTextPassword *>(this);
      else
      {
        *outObject = NULL;
        return E_NOINTERFACE;
      }
      AddRef();
      return S_OK;
    }

    STDMETHOD_(ULONG, AddRef)()
    {
      return static_cast<ULONG>(::InterlockedIncrement(&_refCount));
    }

    STDMETHOD_(ULONG, Release)()
    {
      const ULONG n = static_cast<ULONG>(::InterlockedDecrement(&_refCount));
      if (n == 0)
        delete this;
      return n;
    }

    STDMETHOD(SetTotal)(const UInt64 *, const UInt64 *)
    {
      return (StopFlag && ::InterlockedCompareExchange(StopFlag, 0, 0) != 0) ? E_ABORT : S_OK;
    }

    STDMETHOD(SetCompleted)(const UInt64 *, const UInt64 *)
    {
      return (StopFlag && ::InterlockedCompareExchange(StopFlag, 0, 0) != 0) ? E_ABORT : S_OK;
    }

    STDMETHOD(SetTotal)(UInt64)
    {
      return (StopFlag && ::InterlockedCompareExchange(StopFlag, 0, 0) != 0) ? E_ABORT : S_OK;
    }

    STDMETHOD(SetCompleted)(const UInt64 *)
    {
      return (StopFlag && ::InterlockedCompareExchange(StopFlag, 0, 0) != 0) ? E_ABORT : S_OK;
    }

    STDMETHOD(CryptoGetTextPassword)(BSTR *password)
    {
      PasswordWasAsked = true;
      if (!password)
        return E_INVALIDARG;
      *password = ::SysAllocStringLen(CandidatePassword, CandidatePassword.Len());
      return (*password != NULL) ? S_OK : E_OUTOFMEMORY;
    }
  };

  struct CParallelFolderShared_FM
  {
    IFolderManager *FolderManager;
    UString Path;
    UString ArcFormat;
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

  static DWORD WINAPI K7ParallelFolderWorker_FM(LPVOID param)
  {
    CParallelFolderShared_FM *sh = reinterpret_cast<CParallelFolderShared_FM *>(param);
    const HRESULT comHr = ::CoInitializeEx(NULL, COINIT_MULTITHREADED);

    for (;;)
    {
      if (::InterlockedCompareExchange(&sh->StopFlag, 0, 0) != 0)
        break;
      if (::GetTickCount64() >= sh->DeadlineTick)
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

      CParallelFolderOpenCallback_FM *cbSpec = new CParallelFolderOpenCallback_FM(&sh->StopFlag);
      CMyComPtr<IProgress> workerCb = static_cast<IProgress *>(cbSpec);
      cbSpec->CandidatePassword = candidateBuf;
      ::SecureZeroMemory(candidateBuf, sizeof(candidateBuf));

      CMyComPtr<IFolderFolder> localFolder;
      HRESULT hr = E_FAIL;
      try
      {
        hr = sh->FolderManager->OpenFolderFile(NULL, sh->Path, sh->ArcFormat, &localFolder, workerCb);
      }
      catch (...)
      {
        hr = E_FAIL;
      }
      localFolder.Release();

      if (hr == S_OK)
      {
        ::EnterCriticalSection(&sh->ResultCs);
        if (::InterlockedCompareExchange(&sh->FoundFlag, 1, 0) == 0)
        {
          sh->WinningPassword = cbSpec->CandidatePassword;
        }
        ::LeaveCriticalSection(&sh->ResultCs);
        ::InterlockedExchange(&sh->StopFlag, 1);
        sh->TestedFlags[rank] = 1;
        K7ZeroUString_FM(cbSpec->CandidatePassword);
        break;
      }

      K7ZeroUString_FM(cbSpec->CandidatePassword);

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
}

using namespace NWindows;

struct CThreadArchiveOpen
{
  UString Path;
  UString ArcFormat;
  CMyComPtr<IInStream> InStream;
  CMyComPtr<IFolderManager> FolderManager;
  CMyComPtr<IProgress> OpenCallback;
  COpenArchiveCallback *OpenCallbackSpec;

  CMyComPtr<IFolderFolder> Folder;
  HRESULT Result;

  void Process()
  {
    try
    {
      CProgressCloser closer(OpenCallbackSpec->ProgressDialog);
      const bool initialPasswordDefined = OpenCallbackSpec->PasswordIsDefined;
      bool passwordRecorded = false;
      const MO_UINT32 timeoutSeconds = ::K7BaseGetAutoPasswordTimeoutSeconds();
      const MO_UINT32 vaultCount = ::K7BasePasswordVaultGetCount();

      if (!initialPasswordDefined && timeoutSeconds > 0 && vaultCount > 0)
      {
        OpenCallbackSpec->SuppressPasswordDialog = true;
        Result = FolderManager->OpenFolderFile(InStream, Path, ArcFormat, &Folder, OpenCallback);
        OpenCallbackSpec->SuppressPasswordDialog = false;

        if (Result != S_OK && OpenCallbackSpec->PasswordWasAsked)
        {
          const ULONGLONG startTick = ::GetTickCount64();
          const ULONGLONG deadlineTick = startTick + static_cast<ULONGLONG>(timeoutSeconds) * 1000ULL;

          // Phase 1: Always test top-5 most frequent passwords single-threaded
          const MO_UINT32 phase1Limit = (vaultCount < 5) ? vaultCount : 5;
          MO_UINT32 nextSingleRank = 0;
          for (MO_UINT32 rank = 0; rank < phase1Limit; ++rank)
          {
            nextSingleRank = rank + 1;
            if (::GetTickCount64() >= deadlineTick)
              break;
            if (OpenCallbackSpec->ProgressDialog.Sync.CheckStop() != S_OK)
            {
              Result = E_ABORT;
              break;
            }

            wchar_t candidateBuf[4096];
            if (MO_RESULT_SUCCESS_OK != ::K7BasePasswordVaultGetPasswordByRank(
                rank, candidateBuf, static_cast<MO_UINT32>(ARRAY_SIZE(candidateBuf))))
              continue;

            if (InStream)
            {
              UInt64 newPos = 0;
              InStream->Seek(0, STREAM_SEEK_SET, &newPos);
            }
            Folder.Release();
            OpenCallbackSpec->Password = candidateBuf;
            OpenCallbackSpec->PasswordIsDefined = true;
            OpenCallbackSpec->PasswordWasAsked = false;
            ::SecureZeroMemory(candidateBuf, sizeof(candidateBuf));

            OpenCallbackSpec->SuppressPasswordDialog = true;
            Result = FolderManager->OpenFolderFile(InStream, Path, ArcFormat, &Folder, OpenCallback);
            OpenCallbackSpec->SuppressPasswordDialog = false;

            if (Result == S_OK)
            {
              ::K7BasePasswordVaultRecordSuccess(OpenCallbackSpec->Password);
              passwordRecorded = true;
              break;
            }
          }

          // Phase 2: Adaptive CPU + RAM Safe Hybrid for heavy local headers (.7z / .rar)
          std::vector<BYTE> testedFlags;
          bool useFallbackSingle = true;
          if (Result != S_OK &&
              Result != E_ABORT &&
              nextSingleRank < vaultCount &&
              ::GetTickCount64() < deadlineTick &&
              !InStream &&
              K7IsSafeParallelHeaderArchive_FM(Path))
          {
            const unsigned workers = K7ComputeSafeProbeThreads_FM(vaultCount - nextSingleRank);
            if (workers > 1)
            {
              Folder.Release();
              CParallelFolderShared_FM shared;
              shared.FolderManager = FolderManager;
              shared.Path = Path;
              shared.ArcFormat = ArcFormat;
              shared.VaultCount = vaultCount;
              shared.DeadlineTick = deadlineTick;
              shared.NextRank = static_cast<LONG>(nextSingleRank);
              shared.StopFlag = 0;
              shared.FoundFlag = 0;
              shared.IoFallbackFlag = 0;
              shared.FinishedWorkers = 0;
              shared.TestedFlags.assign(vaultCount, 0);
              for (MO_UINT32 r = 0; r < nextSingleRank; ++r)
                shared.TestedFlags[r] = 1;
              ::InitializeCriticalSection(&shared.VaultCs);
              ::InitializeCriticalSection(&shared.ResultCs);

              HANDLE handles[4] = {};
              unsigned created = 0;
              for (unsigned i = 0; i < workers && i < 4; ++i)
              {
                HANDLE h = ::CreateThread(NULL, 0, K7ParallelFolderWorker_FM, &shared, 0, NULL);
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
                  if (::GetTickCount64() >= deadlineTick)
                  {
                    ::InterlockedExchange(&shared.StopFlag, 1);
                    break;
                  }
                  if (OpenCallbackSpec->ProgressDialog.Sync.CheckStop() != S_OK)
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
                Folder.Release();
                OpenCallbackSpec->Password = shared.WinningPassword;
                OpenCallbackSpec->PasswordIsDefined = true;
                OpenCallbackSpec->PasswordWasAsked = false;
                K7ZeroUString_FM(shared.WinningPassword);

                OpenCallbackSpec->SuppressPasswordDialog = true;
                Result = FolderManager->OpenFolderFile(InStream, Path, ArcFormat, &Folder, OpenCallback);
                OpenCallbackSpec->SuppressPasswordDialog = false;
                if (Result == S_OK)
                {
                  ::K7BasePasswordVaultRecordSuccess(OpenCallbackSpec->Password);
                  passwordRecorded = true;
                }
                useFallbackSingle = false;
              }
              else if (userAborted)
              {
                K7ZeroUString_FM(shared.WinningPassword);
                Result = E_ABORT;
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

          // Single-threaded path (for ZIP / nested streams / old CPUs / low RAM / lock fallback)
          if (useFallbackSingle && Result != S_OK && Result != E_ABORT)
          {
            for (MO_UINT32 rank = nextSingleRank; rank < vaultCount; ++rank)
            {
              if (!testedFlags.empty() && testedFlags[rank] != 0)
                continue;
              if (::GetTickCount64() >= deadlineTick)
                break;
              if (OpenCallbackSpec->ProgressDialog.Sync.CheckStop() != S_OK)
              {
                Result = E_ABORT;
                break;
              }

              wchar_t candidateBuf[4096];
              if (MO_RESULT_SUCCESS_OK != ::K7BasePasswordVaultGetPasswordByRank(
                  rank, candidateBuf, static_cast<MO_UINT32>(ARRAY_SIZE(candidateBuf))))
                continue;

              if (InStream)
              {
                UInt64 newPos = 0;
                InStream->Seek(0, STREAM_SEEK_SET, &newPos);
              }
              Folder.Release();
              OpenCallbackSpec->Password = candidateBuf;
              OpenCallbackSpec->PasswordIsDefined = true;
              OpenCallbackSpec->PasswordWasAsked = false;
              ::SecureZeroMemory(candidateBuf, sizeof(candidateBuf));

              OpenCallbackSpec->SuppressPasswordDialog = true;
              Result = FolderManager->OpenFolderFile(InStream, Path, ArcFormat, &Folder, OpenCallback);
              OpenCallbackSpec->SuppressPasswordDialog = false;

              if (Result == S_OK)
              {
                ::K7BasePasswordVaultRecordSuccess(OpenCallbackSpec->Password);
                passwordRecorded = true;
                break;
              }
            }
          }

          if (Result != S_OK && Result != E_ABORT && OpenCallbackSpec->ProgressDialog.Sync.CheckStop() == S_OK)
          {
            bool wrongAttempt = false;
            while (Result != S_OK && OpenCallbackSpec->ProgressDialog.Sync.CheckStop() == S_OK)
            {
              if (InStream)
              {
                UInt64 newPos = 0;
                InStream->Seek(0, STREAM_SEEK_SET, &newPos);
              }
              Folder.Release();
              K7ZeroUString_FM(OpenCallbackSpec->Password);
              OpenCallbackSpec->PasswordIsDefined = false;
              OpenCallbackSpec->PasswordWasAsked = false;
              OpenCallbackSpec->SuppressPasswordDialog = false;
              OpenCallbackSpec->WrongPasswordHint = wrongAttempt;
              Result = FolderManager->OpenFolderFile(InStream, Path, ArcFormat, &Folder, OpenCallback);
              if (Result == S_OK)
                break;
              if (Result == E_ABORT || !OpenCallbackSpec->PasswordWasAsked || !OpenCallbackSpec->PasswordIsDefined)
                break;
              wrongAttempt = true;
            }
          }
        }
      }
      else
      {
        OpenCallbackSpec->WrongPasswordHint = false;
        Result = FolderManager->OpenFolderFile(InStream, Path, ArcFormat, &Folder, OpenCallback);
        if (!initialPasswordDefined &&
            Result != S_OK &&
            Result != E_ABORT &&
            OpenCallbackSpec->PasswordWasAsked &&
            OpenCallbackSpec->PasswordIsDefined)
        {
          while (Result != S_OK && OpenCallbackSpec->ProgressDialog.Sync.CheckStop() == S_OK)
          {
            if (InStream)
            {
              UInt64 newPos = 0;
              InStream->Seek(0, STREAM_SEEK_SET, &newPos);
            }
            Folder.Release();
            K7ZeroUString_FM(OpenCallbackSpec->Password);
            OpenCallbackSpec->PasswordIsDefined = false;
            OpenCallbackSpec->PasswordWasAsked = false;
            OpenCallbackSpec->SuppressPasswordDialog = false;
            OpenCallbackSpec->WrongPasswordHint = true;
            Result = FolderManager->OpenFolderFile(InStream, Path, ArcFormat, &Folder, OpenCallback);
            if (Result == S_OK)
              break;
            if (Result == E_ABORT || !OpenCallbackSpec->PasswordWasAsked || !OpenCallbackSpec->PasswordIsDefined)
              break;
          }
        }
      }

      if (!passwordRecorded &&
          !initialPasswordDefined &&
          Result == S_OK &&
          OpenCallbackSpec->PasswordWasAsked &&
          OpenCallbackSpec->PasswordIsDefined &&
          !OpenCallbackSpec->Password.IsEmpty())
      {
        ::K7BasePasswordVaultRecordSuccess(OpenCallbackSpec->Password);
      }
    }
        catch(...) { Result = E_FAIL; }
  }

  static THREAD_FUNC_DECL MyThreadFunction(void *param)
  {
    ((CThreadArchiveOpen *)param)->Process();
    return 0;
  }
};

/*
static int FindPlugin(const CObjectVector<CPluginInfo> &plugins, const UString &pluginName)
{
  for (int i = 0; i < plugins.Size(); i++)
    if (plugins[i].Name.CompareNoCase(pluginName) == 0)
      return i;
  return -1;
}
*/

static void SplitNameToPureNameAndExtension(const FString &fullName,
    FString &pureName, FString &extensionDelimiter, FString &extension)
{
  int index = fullName.ReverseFind_Dot();
  if (index < 0)
  {
    pureName = fullName;
    extensionDelimiter.Empty();
    extension.Empty();
  }
  else
  {
    pureName.SetFrom(fullName, index);
    extensionDelimiter = '.';
    extension = fullName.Ptr((unsigned)index + 1);
  }
}


struct CArcLevelInfo
{
  UString Error;
  UString Path;
  UString Type;
  UString ErrorType;
  UString ErrorFlags;
};


struct CArcLevelsInfo
{
  CObjectVector<CArcLevelInfo> Levels; // LastLevel Is NON-OPEN
};


UString GetOpenArcErrorMessage(UInt32 errorFlags);


static void GetFolderLevels(CMyComPtr<IFolderFolder> &folder, CArcLevelsInfo &levels)
{
  levels.Levels.Clear();

  CMyComPtr<IGetFolderArcProps> getFolderArcProps;
  folder.QueryInterface(IID_IGetFolderArcProps, &getFolderArcProps);

  if (!getFolderArcProps)
    return;
  CMyComPtr<IFolderArcProps> arcProps;
  getFolderArcProps->GetFolderArcProps(&arcProps);
  if (!arcProps)
    return;

  UInt32 numLevels;
  if (arcProps->GetArcNumLevels(&numLevels) != S_OK)
    numLevels = 0;

  for (UInt32 level = 0; level <= numLevels; level++)
  {
    const PROPID propIDs[] = { kpidError, kpidPath, kpidType, kpidErrorType };

    CArcLevelInfo lev;

    for (Int32 i = 0; i < 4; i++)
    {
      CMyComBSTR name;
      NCOM::CPropVariant prop;
      if (arcProps->GetArcProp(level, propIDs[i], &prop) != S_OK)
        continue;
      if (prop.vt != VT_EMPTY)
      {
        UString *s = NULL;
        switch (propIDs[i])
        {
          case kpidError: s = &lev.Error; break;
          case kpidPath: s = &lev.Path; break;
          case kpidType: s = &lev.Type; break;
          case kpidErrorType: s = &lev.ErrorType; break;
        }
        *s = (prop.vt == VT_BSTR) ? prop.bstrVal : L"?";
      }
    }

    {
      NCOM::CPropVariant prop;
      if (arcProps->GetArcProp(level, kpidErrorFlags, &prop) == S_OK)
      {
        UInt32 flags = GetOpenArcErrorFlags(prop);
        if (flags != 0)
          lev.ErrorFlags = GetOpenArcErrorMessage(flags);
      }
    }

    levels.Levels.Add(lev);
  }
}

static UString GetBracedType(const wchar_t *type)
{
  UString s ('[');
  s += type;
  s += ']';
  return s;
}

static void GetFolderError(CMyComPtr<IFolderFolder> &folder, UString &open_Errors, UString &nonOpen_Errors)
{
  CArcLevelsInfo levs;
  GetFolderLevels(folder, levs);
  open_Errors.Empty();
  nonOpen_Errors.Empty();

  FOR_VECTOR (i, levs.Levels)
  {
    bool isNonOpenLevel = (i == 0);
    const CArcLevelInfo &lev = levs.Levels[levs.Levels.Size() - 1 - i];

    UString m;

    if (!lev.ErrorType.IsEmpty())
    {
      m = MyFormatNew(IDS_CANT_OPEN_AS_TYPE, GetBracedType(lev.ErrorType));
      if (!isNonOpenLevel)
      {
        m.Add_LF();
        m += MyFormatNew(IDS_IS_OPEN_AS_TYPE, GetBracedType(lev.Type));
      }
    }

    if (!lev.Error.IsEmpty())
    {
      if (!m.IsEmpty())
        m.Add_LF();
      m += GetBracedType(lev.Type);
      m += " : ";
      m += GetNameOfProperty(kpidError, L"Error");
      m += " : ";
      m += lev.Error;
    }

    if (!lev.ErrorFlags.IsEmpty())
    {
      if (!m.IsEmpty())
        m.Add_LF();
      m += GetNameOfProperty(kpidErrorFlags, L"Errors");
      m += ": ";
      m += lev.ErrorFlags;
    }

    if (!m.IsEmpty())
    {
      if (isNonOpenLevel)
      {
        UString &s = nonOpen_Errors;
        s += lev.Path;
        s.Add_LF();
        s += m;
      }
      else
      {
        UString &s = open_Errors;
        if (!s.IsEmpty())
          s += "--------------------\n";
        s += lev.Path;
        s.Add_LF();
        s += m;
      }
    }
  }
}


HRESULT CFfpOpen::OpenFileFolderPlugin(IInStream *inStream,
    const FString &path, const UString &arcFormat, HWND parentWindow)
{
  CObjectVector<CPluginInfo> plugins;
  ReadFileFolderPluginInfoList(plugins);

  FString extension, name, pureName, dot;

  int slashPos = path.ReverseFind_PathSepar();
  FString dirPrefix;
  FString fileName;
  if (slashPos >= 0)
  {
    dirPrefix.SetFrom(path, (unsigned)(slashPos + 1));
    fileName = path.Ptr((unsigned)(slashPos + 1));
  }
  else
    fileName = path;

  SplitNameToPureNameAndExtension(fileName, pureName, dot, extension);

  /*
  if (!extension.IsEmpty())
  {
    CExtInfo extInfo;
    if (ReadInternalAssociation(extension, extInfo))
    {
      for (int i = extInfo.Plugins.Size() - 1; i >= 0; i--)
      {
        int pluginIndex = FindPlugin(plugins, extInfo.Plugins[i]);
        if (pluginIndex >= 0)
        {
          const CPluginInfo plugin = plugins[pluginIndex];
          plugins.Delete(pluginIndex);
          plugins.Insert(0, plugin);
        }
      }
    }
  }
  */

  ErrorMessage.Empty();

  FOR_VECTOR (i, plugins)
  {
    const CPluginInfo &plugin = plugins[i];
    if (!plugin.ClassIDDefined)
      continue;
    CPluginLibrary library;

    CThreadArchiveOpen t;

    if (plugin.FilePath.IsEmpty())
      t.FolderManager = new CArchiveFolderManager;
    else if (library.LoadAndCreateManager(plugin.FilePath, plugin.ClassID, &t.FolderManager) != S_OK)
      continue;

    t.OpenCallbackSpec = new COpenArchiveCallback;
    t.OpenCallback = t.OpenCallbackSpec;
    t.OpenCallbackSpec->PasswordIsDefined = Encrypted;
    t.OpenCallbackSpec->Password = Password;
    t.OpenCallbackSpec->ParentWindow = parentWindow;

    if (inStream)
      t.OpenCallbackSpec->SetSubArchiveName(fs2us(fileName));
    else
    {
      RINOK(t.OpenCallbackSpec->LoadFileInfo2(dirPrefix, fileName));
    }

    t.InStream = inStream;
    t.Path = fs2us(path);
    t.ArcFormat = arcFormat;

    const UString progressTitle = LangString(IDS_OPENNING);
    {
      CProgressDialog &pd = t.OpenCallbackSpec->ProgressDialog;
      pd.MainWindow = parentWindow;
      pd.MainTitle = "bzip"; // LangString(IDS_APP_TITLE);
      pd.MainAddTitle = progressTitle + L' ';
      pd.WaitMode = true;
    }

    {
      NWindows::CThread thread;
      RINOK(thread.Create(CThreadArchiveOpen::MyThreadFunction, &t));
      t.OpenCallbackSpec->StartProgressDialog(progressTitle, thread);
    }

    if (t.Result != S_FALSE && t.Result != S_OK)
      return t.Result;

    if (t.Folder)
    {
      UString open_Errors, nonOpen_Errors;
      GetFolderError(t.Folder, open_Errors, nonOpen_Errors);
      if (!nonOpen_Errors.IsEmpty())
      {
        ErrorMessage = nonOpen_Errors;
        // if (t.Result != S_OK) return t.Result;
        /* if there are good open leves, and non0open level,
           we could force error as critical error and return error here
           but it's better to allow to open such rachives */
        // return S_FALSE;
      }
    }

    // if (openCallbackSpec->PasswordWasAsked)
    {
      Encrypted = t.OpenCallbackSpec->PasswordIsDefined;
      Password = t.OpenCallbackSpec->Password;
    }

    if (t.Result == S_OK)
    {
      Library.Attach(library.Detach());
      // Folder.Attach(t.Folder.Detach());
      Folder = t.Folder;
    }

    return t.Result;
  }

  return S_FALSE;
}
