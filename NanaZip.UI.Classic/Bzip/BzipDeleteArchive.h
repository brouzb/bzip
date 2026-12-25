/*
 * PROJECT:    bzip
 * FILE:       BzipDeleteArchive.h
 * PURPOSE:    Safe permanent deletion of an archive (+ multi-volume parts + isolated cache)
 *
 * LICENSE:    The MIT License
 */

#ifndef BZIP_DELETE_ARCHIVE_H
#define BZIP_DELETE_ARCHIVE_H

#include <Windows.h>
#include <string>
#include <vector>

namespace Bzip::DeleteArchive
{
    bool IsKnownArchiveExtension(_In_ LPCWSTR FilePath);
    std::vector<std::wstring> FindArchiveParts(_In_ LPCWSTR PrimaryArchivePath);
    bool ConfirmPermanentDelete(
        _In_opt_ HWND ParentWindow,
        _In_ LPCWSTR PrimaryArchivePath,
        _In_ const std::vector<std::wstring>& Parts);
    bool ExecutePermanentDelete(
        _In_ LPCWSTR PrimaryArchivePath,
        _In_ const std::vector<std::wstring>& Parts,
        _Out_ std::wstring& OutErrorMessage,
        _Out_ bool& OutHadLockedCache);
}

#endif // !BZIP_DELETE_ARCHIVE_H