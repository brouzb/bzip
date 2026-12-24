/*
 * PROJECT:    bzip / NanaZip Platform Base Library (K7Base)
 * FILE:       K7BasePasswordVault.cpp
 * PURPOSE:    Implementation for Smart Password Vault & Frequency Ranking
 *
 * LICENSE:    The MIT License
 */

#include "K7BasePrivate.h"

#include <dpapi.h>

#include <algorithm>
#include <cstdint>
#include <cstring>
#include <iterator>
#include <mutex>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>

namespace
{
    constexpr MO_UINT32 kDefaultAutoPasswordTimeoutSeconds = 30;
    constexpr MO_UINT32 kMaxAutoPasswordTimeoutSeconds = 3600;
    constexpr std::uint32_t kVaultMagic = 0x56505A4E; // 'NZPV'
    constexpr std::uint32_t kVaultVersion = 1;
    constexpr LPCWSTR kSettingsRegPath = L"Software\\NanaZip\\FM";
    constexpr LPCWSTR kTimeoutValueName = L"AutoPasswordTimeoutSeconds";

    // 30 built-in widely used archive passwords (tested AFTER user's own verified passwords,
    // automatically skipped if already saved in user vault so there are zero duplicates)
    constexpr LPCWSTR kBuiltInCommonPasswords[] =
    {
        L"123",
        L"1234",
        L"12345",
        L"123456",
        L"12345678",
        L"123456789",
        L"1234567890",
        L"0000",
        L"1111",
        L"password",
        L"pass",
        L"admin",
        L"qwerty",
        L"abc123",
        L"infected",
        L"soft98.ir",
        L"www.soft98.ir",
        L"www.p30download.com",
        L"p30download.com",
        L"www.downloadha.com",
        L"downloadha.com",
        L"www.yasdl.com",
        L"yasdl.com",
        L"www.sarzamindownload.com",
        L"www.patoghu.com",
        L"www.download.ir",
        L"www.mihandownload.com",
        L"www.softgozar.com",
        L"www.par30games.net",
        L"www.vgdl.ir"
    };

    struct VaultEntry
    {
        std::wstring Password;
        std::uint64_t UseCount = 0;
        std::uint64_t LastUsedUtc = 0;
    };

    std::mutex g_VaultMutex;
    std::vector<VaultEntry> g_VaultEntries;
    bool g_VaultLoaded = false;
    FILETIME g_LoadedLastWriteTime = {};

    using PFN_CryptProtectData = BOOL(WINAPI*)(
        _In_ DATA_BLOB* pDataIn,
        _In_opt_ LPCWSTR szDataDescr,
        _In_opt_ DATA_BLOB* pOptionalEntropy,
        _Reserved_ PVOID pvReserved,
        _In_opt_ CRYPTPROTECT_PROMPTSTRUCT* pPromptStruct,
        _In_ DWORD dwFlags,
        _Out_ DATA_BLOB* pDataOut);

    using PFN_CryptUnprotectData = BOOL(WINAPI*)(
        _In_ DATA_BLOB* pDataIn,
        _Outptr_opt_result_maybenull_ LPWSTR* ppszDataDescr,
        _In_opt_ DATA_BLOB* pOptionalEntropy,
        _Reserved_ PVOID pvReserved,
        _In_opt_ CRYPTPROTECT_PROMPTSTRUCT* pPromptStruct,
        _In_ DWORD dwFlags,
        _Out_ DATA_BLOB* pDataOut);

    struct Crypt32Api
    {
        HMODULE Module = nullptr;
        PFN_CryptProtectData ProtectData = nullptr;
        PFN_CryptUnprotectData UnprotectData = nullptr;

        bool Initialize()
        {
            if (Module)
            {
                return ProtectData != nullptr && UnprotectData != nullptr;
            }
            Module = ::LoadLibraryExW(
                L"crypt32.dll",
                nullptr,
                LOAD_LIBRARY_SEARCH_SYSTEM32);
            if (!Module)
            {
                return false;
            }
            ProtectData = reinterpret_cast<PFN_CryptProtectData>(
                ::GetProcAddress(Module, "CryptProtectData"));
            UnprotectData = reinterpret_cast<PFN_CryptUnprotectData>(
                ::GetProcAddress(Module, "CryptUnprotectData"));
            return ProtectData != nullptr && UnprotectData != nullptr;
        }
    };

    Crypt32Api& GetCrypt32Api()
    {
        static Crypt32Api Instance;
        return Instance;
    }

    std::uint64_t GetCurrentUtcFileTime64()
    {
        FILETIME ft = {};
        ::GetSystemTimeAsFileTime(&ft);
        ULARGE_INTEGER uli = {};
        uli.LowPart = ft.dwLowDateTime;
        uli.HighPart = ft.dwHighDateTime;
        return uli.QuadPart;
    }

    std::wstring GetVaultDirectoryPath()
    {
        wchar_t Buffer[MAX_PATH * 2] = {};
        DWORD Len = ::GetEnvironmentVariableW(
            L"LOCALAPPDATA",
            Buffer,
            static_cast<DWORD>(std::size(Buffer)));
        if (Len == 0 || Len >= std::size(Buffer))
        {
            Len = ::GetEnvironmentVariableW(
                L"USERPROFILE",
                Buffer,
                static_cast<DWORD>(std::size(Buffer)));
        }
        if (Len == 0 || Len >= std::size(Buffer))
        {
            Len = ::GetTempPathW(
                static_cast<DWORD>(std::size(Buffer)),
                Buffer);
        }
        std::wstring BasePath(Buffer, Len);
        while (!BasePath.empty() &&
            (BasePath.back() == L'\\' || BasePath.back() == L'/'))
        {
            BasePath.pop_back();
        }
        if (BasePath.empty())
        {
            return L"";
        }
        return BasePath + L"\\NanaZip";
    }

    std::wstring GetVaultFilePath()
    {
        std::wstring Dir = GetVaultDirectoryPath();
        if (Dir.empty())
        {
            return L"";
        }
        return Dir + L"\\SmartPasswordVault.dat";
    }

    std::string WideToUtf8(const std::wstring& Input)
    {
        if (Input.empty())
        {
            return std::string();
        }
        int Required = ::WideCharToMultiByte(
            CP_UTF8,
            0,
            Input.data(),
            static_cast<int>(Input.size()),
            nullptr,
            0,
            nullptr,
            nullptr);
        if (Required <= 0)
        {
            return std::string();
        }
        std::string Output(static_cast<size_t>(Required), '\0');
        ::WideCharToMultiByte(
            CP_UTF8,
            0,
            Input.data(),
            static_cast<int>(Input.size()),
            Output.data(),
            Required,
            nullptr,
            nullptr);
        return Output;
    }

    std::wstring Utf8ToWide(const char* Data, size_t Length)
    {
        if (!Data || Length == 0)
        {
            return std::wstring();
        }
        int Required = ::MultiByteToWideChar(
            CP_UTF8,
            0,
            Data,
            static_cast<int>(Length),
            nullptr,
            0);
        if (Required <= 0)
        {
            return std::wstring();
        }
        std::wstring Output(static_cast<size_t>(Required), L'\0');
        ::MultiByteToWideChar(
            CP_UTF8,
            0,
            Data,
            static_cast<int>(Length),
            Output.data(),
            Required);
        return Output;
    }

    template <typename T>
    void AppendPod(std::vector<std::uint8_t>& Buffer, const T& Value)
    {
        const auto* Ptr = reinterpret_cast<const std::uint8_t*>(&Value);
        Buffer.insert(Buffer.end(), Ptr, Ptr + sizeof(T));
    }

    template <typename T>
    bool ReadPod(
        const std::uint8_t* Data,
        size_t TotalSize,
        size_t& Offset,
        T& OutValue)
    {
        if (Offset + sizeof(T) > TotalSize)
        {
            return false;
        }
        std::memcpy(&OutValue, Data + Offset, sizeof(T));
        Offset += sizeof(T);
        return true;
    }

    void SortEntriesLocked()
    {
        std::sort(
            g_VaultEntries.begin(),
            g_VaultEntries.end(),
            [](const VaultEntry& A, const VaultEntry& B)
            {
                if (A.UseCount != B.UseCount)
                {
                    return A.UseCount > B.UseCount;
                }
                if (A.LastUsedUtc != B.LastUsedUtc)
                {
                    return A.LastUsedUtc > B.LastUsedUtc;
                }
                return A.Password < B.Password;
            });
    }

    bool IsInUserVaultLocked(LPCWSTR Password)
    {
        if (!Password || Password[0] == L'\0')
            return true;
        for (const VaultEntry& Entry : g_VaultEntries)
        {
            if (Entry.Password == Password)
                return true;
        }
        return false;
    }

    MO_UINT32 GetTotalCandidateCountLocked()
    {
        size_t total = g_VaultEntries.size();
        for (LPCWSTR builtIn : kBuiltInCommonPasswords)
        {
            if (!IsInUserVaultLocked(builtIn))
                ++total;
        }
        return static_cast<MO_UINT32>(total);
    }

    bool GetCandidateByRankLocked(MO_UINT32 Index, std::wstring& OutPassword)
    {
        if (Index < g_VaultEntries.size())
        {
            OutPassword = g_VaultEntries[Index].Password;
            return true;
        }
        size_t targetBuiltIn = static_cast<size_t>(Index) - g_VaultEntries.size();
        size_t seen = 0;
        for (LPCWSTR builtIn : kBuiltInCommonPasswords)
        {
            if (IsInUserVaultLocked(builtIn))
                continue;
            if (seen == targetBuiltIn)
            {
                OutPassword = builtIn;
                return true;
            }
            ++seen;
        }
        return false;
    }

    void LoadVaultLocked()
    {
        std::wstring FilePath = GetVaultFilePath();
        if (FilePath.empty())
        {
            g_VaultLoaded = true;
            return;
        }

        WIN32_FILE_ATTRIBUTE_DATA FileAttr = {};
        if (!::GetFileAttributesExW(
            FilePath.c_str(),
            GetFileExInfoStandard,
            &FileAttr))
        {
            g_VaultEntries.clear();
            g_LoadedLastWriteTime = {};
            g_VaultLoaded = true;
            return;
        }

        if (g_VaultLoaded &&
            ::CompareFileTime(&g_LoadedLastWriteTime, &FileAttr.ftLastWriteTime) == 0)
        {
            return;
        }

        g_VaultEntries.clear();
        g_LoadedLastWriteTime = FileAttr.ftLastWriteTime;
        g_VaultLoaded = true;

        HANDLE FileHandle = ::CreateFileW(
            FilePath.c_str(),
            GENERIC_READ,
            FILE_SHARE_READ,
            nullptr,
            OPEN_EXISTING,
            FILE_ATTRIBUTE_NORMAL,
            nullptr);
        if (FileHandle == INVALID_HANDLE_VALUE)
        {
            return;
        }

        LARGE_INTEGER FileSize = {};
        if (!::GetFileSizeEx(FileHandle, &FileSize) ||
            FileSize.QuadPart <= 0 ||
            FileSize.QuadPart > 16 * 1024 * 1024)
        {
            ::CloseHandle(FileHandle);
            return;
        }

        std::vector<std::uint8_t> EncryptedData(
            static_cast<size_t>(FileSize.QuadPart));
        DWORD BytesRead = 0;
        BOOL ReadOk = ::ReadFile(
            FileHandle,
            EncryptedData.data(),
            static_cast<DWORD>(EncryptedData.size()),
            &BytesRead,
            nullptr);
        ::CloseHandle(FileHandle);
        if (!ReadOk || BytesRead != EncryptedData.size())
        {
            return;
        }

        Crypt32Api& CryptApi = GetCrypt32Api();
        if (!CryptApi.Initialize())
        {
            return;
        }

        DATA_BLOB InputBlob = {};
        InputBlob.pbData = EncryptedData.data();
        InputBlob.cbData = static_cast<DWORD>(EncryptedData.size());
        DATA_BLOB OutputBlob = {};
        if (!CryptApi.UnprotectData(
            &InputBlob,
            nullptr,
            nullptr,
            nullptr,
            nullptr,
            CRYPTPROTECT_UI_FORBIDDEN,
            &OutputBlob))
        {
            return;
        }

        const std::uint8_t* PlainPtr = OutputBlob.pbData;
        size_t PlainSize = OutputBlob.cbData;
        size_t Offset = 0;

        std::uint32_t Magic = 0;
        std::uint32_t Version = 0;
        std::uint32_t Count = 0;
        if (ReadPod(PlainPtr, PlainSize, Offset, Magic) &&
            ReadPod(PlainPtr, PlainSize, Offset, Version) &&
            ReadPod(PlainPtr, PlainSize, Offset, Count) &&
            Magic == kVaultMagic &&
            Version == kVaultVersion &&
            Count <= 10000)
        {
            g_VaultEntries.reserve(Count);
            std::unordered_map<std::wstring, size_t> dedupIndex;
            dedupIndex.reserve(Count);

            for (std::uint32_t i = 0; i < Count; ++i)
            {
                std::uint64_t UseCount = 0;
                std::uint64_t LastUsedUtc = 0;
                std::uint32_t PasswordByteLen = 0;
                if (!ReadPod(PlainPtr, PlainSize, Offset, UseCount) ||
                    !ReadPod(PlainPtr, PlainSize, Offset, LastUsedUtc) ||
                    !ReadPod(PlainPtr, PlainSize, Offset, PasswordByteLen))
                {
                    break;
                }
                if (PasswordByteLen == 0 ||
                    PasswordByteLen > 65536 ||
                    Offset + PasswordByteLen > PlainSize)
                {
                    break;
                }
                std::wstring Password = Utf8ToWide(
                    reinterpret_cast<const char*>(PlainPtr + Offset),
                    PasswordByteLen);
                Offset += PasswordByteLen;
                if (!Password.empty() && UseCount > 0)
                {
                    auto it = dedupIndex.find(Password);
                    if (it != dedupIndex.end())
                    {
                        VaultEntry& Existing = g_VaultEntries[it->second];
                        Existing.UseCount += UseCount;
                        if (LastUsedUtc > Existing.LastUsedUtc)
                            Existing.LastUsedUtc = LastUsedUtc;
                    }
                    else
                    {
                        dedupIndex.emplace(Password, g_VaultEntries.size());
                        VaultEntry Entry;
                        Entry.Password = std::move(Password);
                        Entry.UseCount = UseCount;
                        Entry.LastUsedUtc = LastUsedUtc;
                        g_VaultEntries.push_back(std::move(Entry));
                    }
                }
            }
            SortEntriesLocked();
        }

        if (OutputBlob.pbData)
        {
            ::SecureZeroMemory(OutputBlob.pbData, OutputBlob.cbData);
            ::LocalFree(OutputBlob.pbData);
        }
    }

    MO_RESULT SaveVaultLocked()
    {
        std::wstring DirPath = GetVaultDirectoryPath();
        std::wstring FilePath = GetVaultFilePath();
        if (DirPath.empty() || FilePath.empty())
        {
            return MO_RESULT_ERROR_FAIL;
        }

        ::CreateDirectoryW(DirPath.c_str(), nullptr);

        Crypt32Api& CryptApi = GetCrypt32Api();
        if (!CryptApi.Initialize())
        {
            return MO_RESULT_ERROR_FAIL;
        }

        std::vector<std::uint8_t> PlainData;
        PlainData.reserve(1024);
        AppendPod(PlainData, kVaultMagic);
        AppendPod(PlainData, kVaultVersion);
        const std::uint32_t Count = static_cast<std::uint32_t>(
            (std::min)(g_VaultEntries.size(), static_cast<size_t>(10000)));
        AppendPod(PlainData, Count);

        for (std::uint32_t i = 0; i < Count; ++i)
        {
            const VaultEntry& Entry = g_VaultEntries[i];
            std::string Utf8 = WideToUtf8(Entry.Password);
            const std::uint32_t Len = static_cast<std::uint32_t>(Utf8.size());
            AppendPod(PlainData, Entry.UseCount);
            AppendPod(PlainData, Entry.LastUsedUtc);
            AppendPod(PlainData, Len);
            PlainData.insert(PlainData.end(), Utf8.begin(), Utf8.end());
            if (!Utf8.empty())
            {
                ::SecureZeroMemory(Utf8.data(), Utf8.size());
            }
        }

        DATA_BLOB InputBlob = {};
        InputBlob.pbData = PlainData.data();
        InputBlob.cbData = static_cast<DWORD>(PlainData.size());
        DATA_BLOB OutputBlob = {};
        BOOL ProtectOk = CryptApi.ProtectData(
            &InputBlob,
            L"bzip Smart Password Vault",
            nullptr,
            nullptr,
            nullptr,
            CRYPTPROTECT_UI_FORBIDDEN,
            &OutputBlob);

        if (!PlainData.empty())
        {
            ::SecureZeroMemory(PlainData.data(), PlainData.size());
        }

        if (!ProtectOk)
        {
            return MO_RESULT_ERROR_FAIL;
        }

        std::wstring TempPath = FilePath + L".tmp";
        HANDLE FileHandle = ::CreateFileW(
            TempPath.c_str(),
            GENERIC_WRITE,
            0,
            nullptr,
            CREATE_ALWAYS,
            FILE_ATTRIBUTE_NORMAL,
            nullptr);
        if (FileHandle == INVALID_HANDLE_VALUE)
        {
            ::LocalFree(OutputBlob.pbData);
            return MO_RESULT_ERROR_FAIL;
        }

        DWORD BytesWritten = 0;
        BOOL WriteOk = ::WriteFile(
            FileHandle,
            OutputBlob.pbData,
            OutputBlob.cbData,
            &BytesWritten,
            nullptr);
        ::FlushFileBuffers(FileHandle);
        ::CloseHandle(FileHandle);
        ::LocalFree(OutputBlob.pbData);

        if (!WriteOk || BytesWritten != OutputBlob.cbData)
        {
            ::DeleteFileW(TempPath.c_str());
            return MO_RESULT_ERROR_FAIL;
        }

        if (!::MoveFileExW(
            TempPath.c_str(),
            FilePath.c_str(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH))
        {
            ::DeleteFileW(TempPath.c_str());
            return MO_RESULT_ERROR_FAIL;
        }

        WIN32_FILE_ATTRIBUTE_DATA FileAttr = {};
        if (::GetFileAttributesExW(
            FilePath.c_str(),
            GetFileExInfoStandard,
            &FileAttr))
        {
            g_LoadedLastWriteTime = FileAttr.ftLastWriteTime;
        }
        g_VaultLoaded = true;
        return MO_RESULT_SUCCESS_OK;
    }
}

EXTERN_C MO_UINT32 MOAPI K7BaseGetAutoPasswordTimeoutSeconds()
{
    HKEY KeyHandle = nullptr;
    if (ERROR_SUCCESS != ::RegOpenKeyExW(
        HKEY_CURRENT_USER,
        kSettingsRegPath,
        0,
        KEY_READ,
        &KeyHandle))
    {
        return kDefaultAutoPasswordTimeoutSeconds;
    }

    DWORD Value = kDefaultAutoPasswordTimeoutSeconds;
    DWORD Type = REG_NONE;
    DWORD Size = sizeof(DWORD);
    LSTATUS Status = ::RegQueryValueExW(
        KeyHandle,
        kTimeoutValueName,
        nullptr,
        &Type,
        reinterpret_cast<LPBYTE>(&Value),
        &Size);
    ::RegCloseKey(KeyHandle);

    if (ERROR_SUCCESS != Status || REG_DWORD != Type || sizeof(DWORD) != Size)
    {
        return kDefaultAutoPasswordTimeoutSeconds;
    }

    if (Value > kMaxAutoPasswordTimeoutSeconds)
    {
        Value = kMaxAutoPasswordTimeoutSeconds;
    }
    return Value;
}

EXTERN_C MO_RESULT MOAPI K7BaseSetAutoPasswordTimeoutSeconds(
    _In_ MO_UINT32 Seconds)
{
    if (Seconds > kMaxAutoPasswordTimeoutSeconds)
    {
        Seconds = kMaxAutoPasswordTimeoutSeconds;
    }

    HKEY KeyHandle = nullptr;
    if (ERROR_SUCCESS != ::RegCreateKeyExW(
        HKEY_CURRENT_USER,
        kSettingsRegPath,
        0,
        nullptr,
        REG_OPTION_NON_VOLATILE,
        KEY_SET_VALUE,
        nullptr,
        &KeyHandle,
        nullptr))
    {
        return MO_RESULT_ERROR_FAIL;
    }

    DWORD Value = Seconds;
    LSTATUS Status = ::RegSetValueExW(
        KeyHandle,
        kTimeoutValueName,
        0,
        REG_DWORD,
        reinterpret_cast<const BYTE*>(&Value),
        sizeof(DWORD));
    ::RegCloseKey(KeyHandle);

    return (ERROR_SUCCESS == Status)
        ? MO_RESULT_SUCCESS_OK
        : MO_RESULT_ERROR_FAIL;
}

EXTERN_C MO_RESULT MOAPI K7BasePasswordVaultRecordSuccess(
    _In_ MO_CONSTANT_WIDE_STRING Password)
{
    if (!Password || Password[0] == L'\0')
    {
        return MO_RESULT_ERROR_INVALID_PARAMETER;
    }

    std::lock_guard<std::mutex> Lock(g_VaultMutex);
    LoadVaultLocked();

    const std::uint64_t Now = GetCurrentUtcFileTime64();
    bool Found = false;
    for (VaultEntry& Entry : g_VaultEntries)
    {
        if (Entry.Password == Password)
        {
            ++Entry.UseCount;
            Entry.LastUsedUtc = Now;
            Found = true;
            break;
        }
    }

    if (!Found)
    {
        VaultEntry NewEntry;
        NewEntry.Password = Password;
        NewEntry.UseCount = 1;
        NewEntry.LastUsedUtc = Now;
        g_VaultEntries.push_back(std::move(NewEntry));
    }

    SortEntriesLocked();
    return SaveVaultLocked();
}

EXTERN_C MO_UINT32 MOAPI K7BasePasswordVaultGetCount()
{
    std::lock_guard<std::mutex> Lock(g_VaultMutex);
    LoadVaultLocked();
    return GetTotalCandidateCountLocked();
}

EXTERN_C MO_UINT32 MOAPI K7BasePasswordVaultGetSavedCount()
{
    std::lock_guard<std::mutex> Lock(g_VaultMutex);
    LoadVaultLocked();
    return static_cast<MO_UINT32>(g_VaultEntries.size());
}

EXTERN_C MO_RESULT MOAPI K7BasePasswordVaultGetPasswordByRank(
    _In_ MO_UINT32 Index,
    _Out_writes_(BufferCharCount) PMO_WIDE_CHAR Buffer,
    _In_ MO_UINT32 BufferCharCount)
{
    if (!Buffer || BufferCharCount == 0)
    {
        return MO_RESULT_ERROR_INVALID_PARAMETER;
    }
    Buffer[0] = L'\0';

    std::lock_guard<std::mutex> Lock(g_VaultMutex);
    LoadVaultLocked();

    std::wstring Password;
    if (!GetCandidateByRankLocked(Index, Password))
    {
        return MO_RESULT_ERROR_INVALID_PARAMETER;
    }

    if (Password.size() + 1 > BufferCharCount)
    {
        ::SecureZeroMemory(Password.data(), Password.size() * sizeof(wchar_t));
        return MO_RESULT_ERROR_OUT_OF_MEMORY;
    }

    std::memcpy(
        Buffer,
        Password.c_str(),
        (Password.size() + 1) * sizeof(wchar_t));
    if (!Password.empty())
    {
        ::SecureZeroMemory(Password.data(), Password.size() * sizeof(wchar_t));
    }
    return MO_RESULT_SUCCESS_OK;
}

EXTERN_C MO_RESULT MOAPI K7BasePasswordVaultClear()
{
    std::lock_guard<std::mutex> Lock(g_VaultMutex);
    for (VaultEntry& Entry : g_VaultEntries)
    {
        if (!Entry.Password.empty())
        {
            ::SecureZeroMemory(
                Entry.Password.data(),
                Entry.Password.size() * sizeof(wchar_t));
        }
    }
    g_VaultEntries.clear();
    g_LoadedLastWriteTime = {};
    g_VaultLoaded = true;

    std::wstring FilePath = GetVaultFilePath();
    if (!FilePath.empty())
    {
        ::DeleteFileW(FilePath.c_str());
    }
    return MO_RESULT_SUCCESS_OK;
}