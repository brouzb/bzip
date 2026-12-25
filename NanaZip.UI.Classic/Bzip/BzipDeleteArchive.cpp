/*
 * PROJECT:    bzip
 * FILE:       BzipDeleteArchive.cpp
 * PURPOSE:    Multi-volume aware permanent archive & cache deletion
 *
 * LICENSE:    The MIT License
 */

#include "BzipDeleteArchive.h"
#include "BzipTempManager.h"

#include <algorithm>
#include <cwctype>

namespace
{
    std::wstring ToLowerCopy(const std::wstring& s)
    {
        std::wstring out = s;
        for (wchar_t& c : out)
            c = static_cast<wchar_t>(std::towlower(c));
        return out;
    }

    bool IsAllDigits(const std::wstring& s)
    {
        if (s.empty())
            return false;
        for (wchar_t c : s)
        {
            if (c < L'0' || c > L'9')
                return false;
        }
        return true;
    }

    std::wstring FormatBytes(unsigned long long bytes)
    {
        wchar_t buf[64] = {};
        if (bytes >= (1024ULL * 1024ULL * 1024ULL))
            ::swprintf_s(buf, 64, L"%.2f GB", static_cast<double>(bytes) / (1024.0 * 1024.0 * 1024.0));
        else if (bytes >= (1024ULL * 1024ULL))
            ::swprintf_s(buf, 64, L"%.2f MB", static_cast<double>(bytes) / (1024.0 * 1024.0));
        else if (bytes >= 1024ULL)
            ::swprintf_s(buf, 64, L"%.1f KB", static_cast<double>(bytes) / 1024.0);
        else
            ::swprintf_s(buf, 64, L"%llu bytes", bytes);
        return buf;
    }

    unsigned long long GetFileSizeSafe(const std::wstring& path)
    {
        WIN32_FILE_ATTRIBUTE_DATA data = {};
        if (!::GetFileAttributesExW(path.c_str(), GetFileExInfoStandard, &data))
            return 0;
        ULARGE_INTEGER uli = {};
        uli.LowPart = data.nFileSizeLow;
        uli.HighPart = data.nFileSizeHigh;
        return uli.QuadPart;
    }

    void AddUniquePath(std::vector<std::wstring>& list, const std::wstring& path)
    {
        for (const auto& item : list)
        {
            if (::_wcsicmp(item.c_str(), path.c_str()) == 0)
                return;
        }
        list.push_back(path);
    }
}

bool Bzip::DeleteArchive::IsKnownArchiveExtension(_In_ LPCWSTR FilePath)
{
    if (!FilePath || FilePath[0] == L'\0')
        return false;

    const std::wstring lower = ToLowerCopy(FilePath);
    const size_t dot = lower.rfind(L'.');
    if (dot == std::wstring::npos)
        return false;

    const std::wstring ext = lower.substr(dot + 1);
    if (ext == L"001")
        return true;

    static const LPCWSTR kExts[] = {
        L"zip", L"7z", L"rar", L"tar", L"gz", L"tgz", L"xz", L"txz",
        L"bz2", L"tbz2", L"zst", L"lz4", L"cab", L"iso", L"wim", L"arj", L"lzh"
    };
    for (LPCWSTR e : kExts)
    {
        if (ext == e)
            return true;
    }
    return false;
}

std::vector<std::wstring> Bzip::DeleteArchive::FindArchiveParts(_In_ LPCWSTR PrimaryArchivePath)
{
    std::vector<std::wstring> parts;
    if (!PrimaryArchivePath || PrimaryArchivePath[0] == L'\0')
        return parts;

    const std::wstring primary(PrimaryArchivePath);
    AddUniquePath(parts, primary);

    const size_t slash = primary.find_last_of(L"\\/");
    if (slash == std::wstring::npos)
        return parts;

    const std::wstring dir = primary.substr(0, slash + 1);
    const std::wstring fileName = primary.substr(slash + 1);
    const std::wstring lowerName = ToLowerCopy(fileName);

    // Case 1: *.partN.rar (e.g., archive.part1.rar, archive.part01.rar)
    const size_t partPos = lowerName.rfind(L".part");
    if (partPos != std::wstring::npos && lowerName.size() > 4 &&
        lowerName.substr(lowerName.size() - 4) == L".rar")
    {
        const std::wstring digits = lowerName.substr(partPos + 5, lowerName.size() - 4 - (partPos + 5));
        if (IsAllDigits(digits))
        {
            const std::wstring stem = fileName.substr(0, partPos);
            WIN32_FIND_DATAW ffd = {};
            HANDLE hFind = ::FindFirstFileW((dir + stem + L".part*.rar").c_str(), &ffd);
            if (hFind != INVALID_HANDLE_VALUE)
            {
                do
                {
                    if ((ffd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) == 0)
                        AddUniquePath(parts, dir + ffd.cFileName);
                } while (::FindNextFileW(hFind, &ffd));
                ::FindClose(hFind);
            }
            return parts;
        }
    }

    // Case 2: *.001, *.002, ... (split 7z/zip)
    const size_t dot = lowerName.rfind(L'.');
    if (dot != std::wstring::npos)
    {
        const std::wstring ext = lowerName.substr(dot + 1);
        if (ext.size() == 3 && IsAllDigits(ext))
        {
            const std::wstring stem = fileName.substr(0, dot);
            WIN32_FIND_DATAW ffd = {};
            HANDLE hFind = ::FindFirstFileW((dir + stem + L".???").c_str(), &ffd);
            if (hFind != INVALID_HANDLE_VALUE)
            {
                do
                {
                    if ((ffd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0)
                        continue;
                    const std::wstring fn = ffd.cFileName;
                    const size_t d2 = fn.rfind(L'.');
                    if (d2 != std::wstring::npos && IsAllDigits(fn.substr(d2 + 1)))
                        AddUniquePath(parts, dir + fn);
                } while (::FindNextFileW(hFind, &ffd));
                ::FindClose(hFind);
            }
            return parts;
        }

        // Case 3: legacy multi-volume .rar + .r00, .r01, ...
        if (ext == L"rar")
        {
            const std::wstring stem = fileName.substr(0, dot);
            WIN32_FIND_DATAW ffd = {};
            HANDLE hFind = ::FindFirstFileW((dir + stem + L".r??").c_str(), &ffd);
            if (hFind != INVALID_HANDLE_VALUE)
            {
                do
                {
                    if ((ffd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0)
                        continue;
                    const std::wstring fn = ffd.cFileName;
                    const size_t d2 = fn.rfind(L'.');
                    if (d2 != std::wstring::npos && fn.size() >= d2 + 4 &&
                        (fn[d2 + 1] == L'r' || fn[d2 + 1] == L'R') &&
                        IsAllDigits(fn.substr(d2 + 2)))
                    {
                        AddUniquePath(parts, dir + fn);
                    }
                } while (::FindNextFileW(hFind, &ffd));
                ::FindClose(hFind);
            }
        }
    }

    return parts;
}

bool Bzip::DeleteArchive::ConfirmPermanentDelete(
    _In_opt_ HWND ParentWindow,
    _In_ LPCWSTR PrimaryArchivePath,
    _In_ const std::vector<std::wstring>& Parts)
{
    unsigned long long totalBytes = 0;
    for (const std::wstring& p : Parts)
        totalBytes += GetFileSizeSafe(p);

    std::wstring msg = L"Permanently delete this archive and all of its temporary cache?\n\n";
    msg += L"Archive: ";
    msg += PrimaryArchivePath;
    msg += L"\nSize: ";
    msg += FormatBytes(totalBytes);
    if (Parts.size() > 1)
    {
        wchar_t partBuf[64] = {};
        ::swprintf_s(partBuf, 64, L"\nVolumes: %zu parts will be deleted", Parts.size());
        msg += partBuf;
    }
    msg += L"\n\nThis cannot be undone (files will not be sent to the Recycle Bin).";

    const int res = ::MessageBoxW(
        ParentWindow,
        msg.c_str(),
        L"bzip — Delete Archive",
        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2);
    return (res == IDYES);
}

bool Bzip::DeleteArchive::ExecutePermanentDelete(
    _In_ LPCWSTR PrimaryArchivePath,
    _In_ const std::vector<std::wstring>& Parts,
    _Out_ std::wstring& OutErrorMessage,
    _Out_ bool& OutHadLockedCache)
{
    OutErrorMessage.clear();
    OutHadLockedCache = false;

    Bzip::TempManager::PurgeArchiveCache(PrimaryArchivePath, &OutHadLockedCache);

    bool allDeleted = true;
    for (const std::wstring& part : Parts)
    {
        if (::GetFileAttributesW(part.c_str()) == INVALID_FILE_ATTRIBUTES)
            continue;

        ::SetFileAttributesW(part.c_str(), FILE_ATTRIBUTE_NORMAL);
        BOOL deleted = ::DeleteFileW(part.c_str());
        if (!deleted)
        {
            // Brief retry in case AV scanner or OS handle release lags a few ms
            ::Sleep(120);
            ::SetFileAttributesW(part.c_str(), FILE_ATTRIBUTE_NORMAL);
            deleted = ::DeleteFileW(part.c_str());
        }
        if (!deleted)
        {
            const DWORD err = ::GetLastError();
            if (err != ERROR_FILE_NOT_FOUND)
            {
                allDeleted = false;
                wchar_t errLine[64] = {};
                ::swprintf_s(errLine, 64, L" (Win32 error %lu)\n", err);
                OutErrorMessage += part + errLine;
            }
        }
    }

    return allDeleted;
}