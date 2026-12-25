/*
 * PROJECT:    bzip
 * FILE:       BzipOpenWith.cpp
 * PURPOSE:    Uses SHOpenWithDialog (with ShellExecute fallback) so users can open
 *             archive items in any player or desktop app without manual extraction.
 *
 * LICENSE:    The MIT License
 */

#include "BzipOpenWith.h"

#include <ShellAPI.h>
#include <string>

namespace
{
    struct BzipOpenAsInfo
    {
        LPCWSTR pcszFile;
        LPCWSTR pcszClass;
        DWORD oaifInFlags;
    };

    using PFN_SHOpenWithDialog = HRESULT(WINAPI*)(HWND hwndParent, const BzipOpenAsInfo* poainfo);

    constexpr DWORD kOaifAllowRegistration = 0x00000001u;
    constexpr DWORD kOaifExec              = 0x00000004u;
}

bool Bzip::OpenWith::Launch(_In_opt_ HWND ParentWindow, _In_ LPCWSTR ExtractedFilePath)
{
    if (!ExtractedFilePath || ExtractedFilePath[0] == L'\0')
        return false;

    HMODULE hShell32 = ::GetModuleHandleW(L"shell32.dll");
    if (!hShell32)
        hShell32 = ::LoadLibraryExW(L"shell32.dll", nullptr, LOAD_LIBRARY_SEARCH_SYSTEM32);

    if (hShell32)
    {
        auto pfnOpenWith = reinterpret_cast<PFN_SHOpenWithDialog>(
            ::GetProcAddress(hShell32, "SHOpenWithDialog"));
        if (pfnOpenWith)
        {
            BzipOpenAsInfo info = {};
            info.pcszFile = ExtractedFilePath;
            info.pcszClass = nullptr;
            info.oaifInFlags = kOaifAllowRegistration | kOaifExec;

            const HRESULT hr = pfnOpenWith(ParentWindow, &info);
            if (SUCCEEDED(hr) || hr == HRESULT_FROM_WIN32(ERROR_CANCELLED))
                return true;
        }
    }

    // Fallback for restricted shell configurations
    std::wstring args = L"shell32.dll,OpenAs_RunDLL \"";
    args += ExtractedFilePath;
    args += L"\"";
    HINSTANCE res = ::ShellExecuteW(ParentWindow, L"open", L"rundll32.exe", args.c_str(), nullptr, SW_SHOWNORMAL);
    return reinterpret_cast<INT_PTR>(res) > 32;
}