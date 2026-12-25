/*
 * PROJECT:    bzip
 * FILE:       BzipPasswordBar.cpp
 * PURPOSE:    Inline clickable toolbar password indicator (zero extra vertical bar)
 *
 * LICENSE:    The MIT License
 */

#include "BzipPasswordBar.h"

#include <CommCtrl.h>

#include <cstring>
#include <string>

namespace
{
    constexpr UINT_PTR kCopiedResetTimerId = 0x7B21;

    struct ActivePwdState
    {
        UINT CommandId = 0;
        HWND MainWindow = nullptr;
        HWND ToolBar = nullptr;
        std::wstring ActivePassword;
        bool ShowingCopied = false;

        void Wipe()
        {
            if (!ActivePassword.empty())
            {
                ::SecureZeroMemory(ActivePassword.data(), ActivePassword.size() * sizeof(wchar_t));
                ActivePassword.clear();
            }
        }
    };

    ActivePwdState g_State;

    std::wstring FormatButtonLabel(const std::wstring& pwd)
    {
        constexpr size_t kMaxChars = 24;
        if (pwd.size() <= kMaxChars)
            return pwd;
        return pwd.substr(0, kMaxChars - 3) + L"...";
    }

    void ApplyToolbarButton(HWND toolBar, bool visible, const std::wstring& label)
    {
        if (!toolBar || !::IsWindow(toolBar) || g_State.CommandId == 0)
            return;

        std::wstring mutableLabel = label;
        TBBUTTONINFOW tbi = {};
        tbi.cbSize = sizeof(tbi);
        tbi.dwMask = TBIF_STATE | TBIF_STYLE | TBIF_TEXT;
        tbi.fsState = visible ? TBSTATE_ENABLED : TBSTATE_HIDDEN;
        tbi.fsStyle = static_cast<BYTE>(TBSTYLE_BUTTON | TBSTYLE_AUTOSIZE);
        tbi.pszText = visible ? mutableLabel.data() : const_cast<LPWSTR>(L"");

        ::SendMessageW(toolBar, TB_SETBUTTONINFOW, static_cast<WPARAM>(g_State.CommandId), reinterpret_cast<LPARAM>(&tbi));
        ::SendMessageW(toolBar, TB_AUTOSIZE, 0, 0);
        ::InvalidateRect(toolBar, nullptr, TRUE);
    }

    void CALLBACK ResetCopiedTimerProc(HWND hwnd, UINT, UINT_PTR idEvent, DWORD)
    {
        ::KillTimer(hwnd, idEvent);
        g_State.ShowingCopied = false;
        if (!g_State.ActivePassword.empty() && g_State.ToolBar && ::IsWindow(g_State.ToolBar))
            ApplyToolbarButton(g_State.ToolBar, true, FormatButtonLabel(g_State.ActivePassword));
    }

    void CopyToClipboard(HWND owner, const std::wstring& text)
    {
        if (text.empty() || !::OpenClipboard(owner))
            return;
        ::EmptyClipboard();
        const size_t bytes = (text.size() + 1) * sizeof(wchar_t);
        HGLOBAL hMem = ::GlobalAlloc(GMEM_MOVEABLE, bytes);
        if (hMem)
        {
            void* ptr = ::GlobalLock(hMem);
            if (ptr)
            {
                std::memcpy(ptr, text.c_str(), bytes);
                ::GlobalUnlock(hMem);
                ::SetClipboardData(CF_UNICODETEXT, hMem);
            }
            else
            {
                ::GlobalFree(hMem);
            }
        }
        ::CloseClipboard();
    }
}

void Bzip::PasswordBar::Initialize(UINT ButtonCommandId)
{
    g_State.CommandId = ButtonCommandId;
}

void Bzip::PasswordBar::Update(_In_opt_ HWND MainWindow, _In_opt_ HWND ToolBar, _In_opt_ LPCWSTR Password)
{
    g_State.MainWindow = MainWindow;
    g_State.ToolBar = ToolBar;

    const bool hasPwd = (Password != nullptr && Password[0] != L'\0');
    if (!hasPwd)
    {
        if (MainWindow && ::IsWindow(MainWindow))
            ::KillTimer(MainWindow, kCopiedResetTimerId);
        g_State.Wipe();
        g_State.ShowingCopied = false;
        ApplyToolbarButton(ToolBar, false, L"");
        return;
    }

    if (g_State.ActivePassword != Password)
    {
        if (MainWindow && ::IsWindow(MainWindow))
            ::KillTimer(MainWindow, kCopiedResetTimerId);
        g_State.Wipe();
        g_State.ActivePassword = Password;
        g_State.ShowingCopied = false;
    }

    if (!g_State.ShowingCopied)
        ApplyToolbarButton(ToolBar, true, FormatButtonLabel(g_State.ActivePassword));
}

void Bzip::PasswordBar::CopyActivePassword(_In_opt_ HWND MainWindow, _In_opt_ HWND ToolBar)
{
    if (g_State.ActivePassword.empty())
        return;

    g_State.MainWindow = MainWindow;
    g_State.ToolBar = ToolBar;

    CopyToClipboard(MainWindow, g_State.ActivePassword);
    g_State.ShowingCopied = true;
    ApplyToolbarButton(ToolBar, true, L"Copied!");

    if (MainWindow && ::IsWindow(MainWindow))
        ::SetTimer(MainWindow, kCopiedResetTimerId, 1300, ResetCopiedTimerProc);
}

void Bzip::PasswordBar::Clear(_In_opt_ HWND MainWindow, _In_opt_ HWND ToolBar)
{
    if (MainWindow && ::IsWindow(MainWindow))
        ::KillTimer(MainWindow, kCopiedResetTimerId);
    g_State.Wipe();
    g_State.ShowingCopied = false;
    ApplyToolbarButton(ToolBar, false, L"");
}