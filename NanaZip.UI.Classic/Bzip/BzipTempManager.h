/*
 * PROJECT:    bzip
 * FILE:       BzipTempManager.h
 * PURPOSE:    Per-archive isolated temporary cache tracking & safe cleanup
 *
 * LICENSE:    The MIT License
 */

#ifndef BZIP_TEMP_MANAGER_H
#define BZIP_TEMP_MANAGER_H

#include <Windows.h>
#include <string>

namespace Bzip::TempManager
{
    void RegisterTempDir(_In_opt_ LPCWSTR ArchivePath, _In_ LPCWSTR TempDirPath);
    bool CreateIsolatedDir(_In_opt_ LPCWSTR ArchivePath, _Out_ std::wstring& OutTempDirPath);
    bool PurgeArchiveCache(_In_ LPCWSTR ArchivePath, _Out_opt_ bool* OutHadLockedFiles = nullptr);
    void SweepStaleCaches();
    void ShutdownCleanup();
}

#endif // !BZIP_TEMP_MANAGER_H