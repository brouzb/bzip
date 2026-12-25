/*
 * PROJECT:    bzip
 * FILE:       BzipTempManager.cpp
 * PURPOSE:    Implementation of per-archive temp tracking and non-disruptive cleanup
 *
 * LICENSE:    The MIT License
 */

#include "BzipTempManager.h"

#include <algorithm>
#include <cwctype>
#include <mutex>
#include <string>
#include <vector>

namespace
{
    struct TrackedTempDir
    {
        std::wstring NormalizedArchive;
        std::wstring DirPath;
    };

    std::mutex g_TempMutex;
    std::vector<TrackedTempDir> g_TrackedDirs;

    std::wstring NormalizePath(LPCWSTR path)
    {
        if (!path || path[0] == L'\0')
            return L"";
        std::wstring s(path);
        for (wchar_t& ch : s)
        {
            if (ch == L'/') ch = L'\\';
            else ch = static_cast<wchar_t>(std::towlower(ch));
        }
        while (s.size() > 3 && s.back() == L'\\')
            s.pop_back();
        return s;
    }

    std::wstring GetBzipCacheRoot()
    {
        wchar_t tmp[MAX_PATH * 2] = {};
        const DWORD len = ::GetTempPathW(static_cast<DWORD>(sizeof(tmp) / sizeof(tmp[0])), tmp);
        if (len == 0 || len >= (sizeof(tmp) / sizeof(tmp[0])))
            return L"";
        std::wstring base(tmp, len);
        while (!base.empty() && base.back() == L'\\')
            base.pop_back();
        return base + L"\\bzip_cache";
    }

    unsigned long long Fnv1a64(const std::wstring& s)
    {
        unsigned long long h = 14695981039346656037ULL;
        for (wchar_t c : s)
        {
            h ^= static_cast<unsigned long long>(c);
            h *= 1099511628211ULL;
        }
        return h;
    }

    bool DeleteDirectoryRecursive(const std::wstring& dirPath, bool scheduleLockedOnReboot, bool& hadLocked)
    {
        if (dirPath.empty())
            return true;

        const DWORD attrs = ::GetFileAttributesW(dirPath.c_str());
        if (attrs == INVALID_FILE_ATTRIBUTES)
            return true;

        if ((attrs & FILE_ATTRIBUTE_DIRECTORY) == 0)
        {
            ::SetFileAttributesW(dirPath.c_str(), FILE_ATTRIBUTE_NORMAL);
            if (!::DeleteFileW(dirPath.c_str()))
            {
                hadLocked = true;
                if (scheduleLockedOnReboot)
                    ::MoveFileExW(dirPath.c_str(), nullptr, MOVEFILE_DELAY_UNTIL_REBOOT);
                return false;
            }
            return true;
        }

        WIN32_FIND_DATAW ffd = {};
        std::wstring pattern = dirPath + L"\\*";
        HANDLE hFind = ::FindFirstFileW(pattern.c_str(), &ffd);
        bool allOk = true;
        if (hFind != INVALID_HANDLE_VALUE)
        {
            do
            {
                if (std::wcscmp(ffd.cFileName, L".") == 0 || std::wcscmp(ffd.cFileName, L"..") == 0)
                    continue;
                std::wstring child = dirPath + L"\\" + ffd.cFileName;
                if ((ffd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0)
                {
                    if (!DeleteDirectoryRecursive(child, scheduleLockedOnReboot, hadLocked))
                        allOk = false;
                }
                else
                {
                    ::SetFileAttributesW(child.c_str(), FILE_ATTRIBUTE_NORMAL);
                    if (!::DeleteFileW(child.c_str()))
                    {
                        allOk = false;
                        hadLocked = true;
                        if (scheduleLockedOnReboot)
                            ::MoveFileExW(child.c_str(), nullptr, MOVEFILE_DELAY_UNTIL_REBOOT);
                    }
                }
            } while (::FindNextFileW(hFind, &ffd));
            ::FindClose(hFind);
        }

        ::SetFileAttributesW(dirPath.c_str(), FILE_ATTRIBUTE_NORMAL);
        if (!::RemoveDirectoryW(dirPath.c_str()))
        {
            const DWORD err = ::GetLastError();
            if (err != ERROR_FILE_NOT_FOUND && err != ERROR_PATH_NOT_FOUND)
            {
                allOk = false;
                if (scheduleLockedOnReboot)
                    ::MoveFileExW(dirPath.c_str(), nullptr, MOVEFILE_DELAY_UNTIL_REBOOT);
            }
        }
        return allOk;
    }
}

void Bzip::TempManager::RegisterTempDir(_In_opt_ LPCWSTR ArchivePath, _In_ LPCWSTR TempDirPath)
{
    if (!TempDirPath || TempDirPath[0] == L'\0')
        return;

    TrackedTempDir item;
    item.NormalizedArchive = NormalizePath(ArchivePath);
    item.DirPath = TempDirPath;
    while (item.DirPath.size() > 3 && (item.DirPath.back() == L'\\' || item.DirPath.back() == L'/'))
        item.DirPath.pop_back();

    std::lock_guard<std::mutex> lock(g_TempMutex);
    for (const auto& existing : g_TrackedDirs)
    {
        if (::_wcsicmp(existing.DirPath.c_str(), item.DirPath.c_str()) == 0)
            return;
    }
    g_TrackedDirs.push_back(std::move(item));
}

bool Bzip::TempManager::CreateIsolatedDir(_In_opt_ LPCWSTR ArchivePath, _Out_ std::wstring& OutTempDirPath)
{
    OutTempDirPath.clear();
    const std::wstring root = GetBzipCacheRoot();
    if (root.empty())
        return false;
    ::CreateDirectoryW(root.c_str(), nullptr);

    const std::wstring normArc = NormalizePath(ArchivePath);
    const unsigned long long h = Fnv1a64(normArc.empty() ? L"general" : normArc);
    const DWORD pid = ::GetCurrentProcessId();
    const ULONGLONG tick = ::GetTickCount64();

    for (unsigned attempt = 0; attempt < 32; ++attempt)
    {
        wchar_t sub[128] = {};
        ::swprintf_s(sub, 128, L"%016llx_%lu_%llu_%u", h, pid, tick, attempt);
        std::wstring full = root + L"\\" + sub;
        if (::CreateDirectoryW(full.c_str(), nullptr))
        {
            OutTempDirPath = full;
            RegisterTempDir(ArchivePath, full.c_str());
            return true;
        }
    }
    return false;
}

bool Bzip::TempManager::PurgeArchiveCache(_In_ LPCWSTR ArchivePath, _Out_opt_ bool* OutHadLockedFiles)
{
    if (OutHadLockedFiles) *OutHadLockedFiles = false;
    const std::wstring target = NormalizePath(ArchivePath);
    if (target.empty())
        return true;

    std::vector<std::wstring> toDelete;
    {
        std::lock_guard<std::mutex> lock(g_TempMutex);
        auto it = g_TrackedDirs.begin();
        while (it != g_TrackedDirs.end())
        {
            if (it->NormalizedArchive == target)
            {
                toDelete.push_back(it->DirPath);
                it = g_TrackedDirs.erase(it);
            }
            else
            {
                ++it;
            }
        }
    }

    // Also purge any previous-session bzip_cache subdirs matching this archive's hash prefix
    const std::wstring root = GetBzipCacheRoot();
    if (!root.empty())
    {
        wchar_t prefix[32] = {};
        ::swprintf_s(prefix, 32, L"%016llx_", Fnv1a64(target));
        WIN32_FIND_DATAW ffd = {};
        std::wstring pat = root + L"\\" + prefix + L"*";
        HANDLE hFind = ::FindFirstFileW(pat.c_str(), &ffd);
        if (hFind != INVALID_HANDLE_VALUE)
        {
            do
            {
                if ((ffd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0)
                    toDelete.push_back(root + L"\\" + ffd.cFileName);
            } while (::FindNextFileW(hFind, &ffd));
            ::FindClose(hFind);
        }
    }

    bool hadLocked = false;
    bool allOk = true;
    for (const std::wstring& dir : toDelete)
    {
        if (!DeleteDirectoryRecursive(dir, true, hadLocked))
            allOk = false;
    }

    if (OutHadLockedFiles) *OutHadLockedFiles = hadLocked;
    return allOk;
}

void Bzip::TempManager::SweepStaleCaches()
{
    const std::wstring root = GetBzipCacheRoot();
    if (root.empty())
        return;

    WIN32_FIND_DATAW ffd = {};
    std::wstring pat = root + L"\\*";
    HANDLE hFind = ::FindFirstFileW(pat.c_str(), &ffd);
    if (hFind == INVALID_HANDLE_VALUE)
        return;

    const DWORD curPid = ::GetCurrentProcessId();
    wchar_t curPidTag[32] = {};
    ::swprintf_s(curPidTag, 32, L"_%lu_", curPid);

    do
    {
        if (std::wcscmp(ffd.cFileName, L".") == 0 || std::wcscmp(ffd.cFileName, L"..") == 0)
            continue;
        if (std::wcsstr(ffd.cFileName, curPidTag) != nullptr)
            continue;
        bool hadLocked = false;
        DeleteDirectoryRecursive(root + L"\\" + ffd.cFileName, false, hadLocked);
    } while (::FindNextFileW(hFind, &ffd));
    ::FindClose(hFind);
}

void Bzip::TempManager::ShutdownCleanup()
{
    std::vector<std::wstring> toDelete;
    {
        std::lock_guard<std::mutex> lock(g_TempMutex);
        for (const auto& item : g_TrackedDirs)
            toDelete.push_back(item.DirPath);
        g_TrackedDirs.clear();
    }

    for (const std::wstring& dir : toDelete)
    {
        bool hadLocked = false;
        // Do NOT force-disrupt currently playing audio/video; locked files survive until closed
        DeleteDirectoryRecursive(dir, false, hadLocked);
    }
}