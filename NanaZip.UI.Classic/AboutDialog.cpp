/*
 * PROJECT:    bzip (forked from NanaZip)
 * FILE:       AboutDialog.cpp
 * PURPOSE:    Implementation for About Dialog
 *
 * LICENSE:    The MIT License
 */

#include "AboutDialog.h"

#include <CommCtrl.h>
#pragma comment(lib,"comctl32.lib")

#include <string>

#include "../SevenZip/CPP/Common/Common.h"
#include <Mile.Project.Version.h>
#include "../SevenZip/C/CpuArch.h"
#include "../SevenZip/CPP/7zip/UI/Common/LoadCodecs.h"
#include "../SevenZip/CPP/7zip/UI/FileManager/LangUtils.h"
#include "../SevenZip/CPP/7zip/UI/FileManager/resourceGui.h"

extern CCodecs* g_CodecsObj;

#define IDB_ABOUT_HOMEPAGE   110

void NanaZip::FileManager::AboutDialog::Show(
    _In_opt_ HWND ParentWindowHandle)
{
    const TASKDIALOG_BUTTON Buttons[] =
    {
        { IDB_ABOUT_HOMEPAGE, L"GitHub" }
    };

    auto TaskDialogCallback = [](
        _In_ HWND hwnd,
        _In_ UINT msg,
        _In_ WPARAM wParam,
        _In_ LPARAM lParam,
        _In_ LONG_PTR lpRefData) -> HRESULT
    {
        UNREFERENCED_PARAMETER(hwnd);
        UNREFERENCED_PARAMETER(lParam);
        UNREFERENCED_PARAMETER(lpRefData);

        if (TDN_BUTTON_CLICKED == msg && IDB_ABOUT_HOMEPAGE == wParam)
        {
            SHELLEXECUTEINFOW ExecInfo = {};
            ExecInfo.cbSize = sizeof(SHELLEXECUTEINFOW);
            ExecInfo.lpVerb = L"open";
            ExecInfo.lpFile = L"https://github.com/brouzb/bzip";
            ExecInfo.nShow = SW_SHOWNORMAL;
            ::ShellExecuteExW(&ExecInfo);
            return S_FALSE;
        }

        return S_OK;
    };

    std::wstring WindowTitle = L"About bzip";

    std::wstring WindowMainInstruction = L"bzip 1.3.0";
    WindowMainInstruction.append(
        UString(" (" MY_CPU_NAME ")"));

    std::wstring WindowContent =
        L"bzip is free, open-source software.\r\n\r\n"
        L"Forked from NanaZip " MILE_PROJECT_VERSION_STRING
        L" (" MILE_PROJECT_DOT_VERSION_STRING L") by M2-Team,\r\n"
        L"based on 7-Zip by Igor Pavlov.";

#ifdef EXTERNAL_CODECS
    if (g_CodecsObj)
    {
        UString s;
        g_CodecsObj->GetCodecsErrorMessage(s);
        if (!s.IsEmpty())
        {
            WindowContent.append(L"\r\n\r\n");
            WindowContent.append(s);
        }
    }
#endif

    TASKDIALOGCONFIG TaskDialogConfig = {};
    TaskDialogConfig.cbSize = sizeof(TASKDIALOGCONFIG);
    TaskDialogConfig.hwndParent = ParentWindowHandle;
    TaskDialogConfig.hInstance = ::GetModuleHandleW(nullptr);
    TaskDialogConfig.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION;
    TaskDialogConfig.dwCommonButtons = TDCBF_OK_BUTTON;
    TaskDialogConfig.pszWindowTitle = WindowTitle.c_str();
    TaskDialogConfig.pszMainIcon = MAKEINTRESOURCEW(IDI_ICON);
    TaskDialogConfig.pszMainInstruction = WindowMainInstruction.c_str();
    TaskDialogConfig.pszContent = WindowContent.c_str();
    TaskDialogConfig.cButtons = ARRAYSIZE(Buttons);
    TaskDialogConfig.pButtons = Buttons;
    TaskDialogConfig.pfCallback = TaskDialogCallback;

    ::TaskDialogIndirect(
        &TaskDialogConfig,
        nullptr,
        nullptr,
        nullptr);
}