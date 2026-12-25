/*
 * PROJECT:    bzip
 * FILE:       BzipVaultDialog.cpp
 * PURPOSE:    Self-contained Win32 Smart Password Vault manager
 *
 * LICENSE:    The MIT License
 */

#include "BzipVaultDialog.h"

#include <CommCtrl.h>
#include <K7Base.h>
#include <K7User.h>

#include <cwchar>
#include <string>
#include <vector>

#pragma comment(lib, "comctl32.lib")

namespace
{
    constexpr LPCWSTR kVaultWndClass = L"BzipVaultDialogClass";

    constexpr int IDC_ADD_EDIT       = 2101;
    constexpr int IDB_ADD_BTN        = 2102;
    constexpr int IDC_VAULT_LIST     = 2103;
    constexpr int IDC_SHOW_BUILTIN   = 2104;
    constexpr int IDB_COPY_BTN       = 2105;
    constexpr int IDB_REMOVE_BTN     = 2106;
    constexpr int IDB_CLEAR_BTN      = 2107;
    constexpr int IDC_TIMEOUT_EDIT   = 2108;
    constexpr int IDC_STATUS_LABEL   = 2109;
    constexpr int IDB_CLOSE_BTN      = 2110;

    struct DisplayedEntry
    {
        std::wstring Password;
        unsigned long long UseCount = 0;
        MO_UINT32 Flags = 0;
    };

    struct VaultDialogState
    {
        HWND hWnd = nullptr;
        HWND hAddEdit = nullptr;
        HWND hAddBtn = nullptr;
        HWND hList = nullptr;
        HWND hShowBuiltIn = nullptr;
        HWND hCopyBtn = nullptr;
        HWND hRemoveBtn = nullptr;
        HWND hClearBtn = nullptr;
        HWND hTimeoutEdit = nullptr;
        HWND hStatusLabel = nullptr;
        HWND hCloseBtn = nullptr;
        HFONT hFont = nullptr;
        HBRUSH hBgBrush = nullptr;
        bool Running = true;
        bool ShowBuiltIn = true;
        int Dpi = 96;
        std::vector<DisplayedEntry> Items;

        void WipeItems()
        {
            for (DisplayedEntry& e : Items)
            {
                if (!e.Password.empty())
                    ::SecureZeroMemory(e.Password.data(), e.Password.size() * sizeof(wchar_t));
            }
            Items.clear();
        }
    };

    int ScaleDpi(int px, int dpi)
    {
        return ::MulDiv(px, dpi, 96);
    }

    void CopyTextToClipboard(HWND owner, const std::wstring& text)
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

    void UpdateActionButtons(VaultDialogState* st)
    {
        const int sel = ListView_GetNextItem(st->hList, -1, LVNI_SELECTED);
        const bool validSel = (sel >= 0 && static_cast<size_t>(sel) < st->Items.size());
        const bool removable = validSel && ((st->Items[sel].Flags & K7_VAULT_ENTRY_FLAG_BUILTIN) == 0);
        ::EnableWindow(st->hCopyBtn, validSel ? TRUE : FALSE);
        ::EnableWindow(st->hRemoveBtn, removable ? TRUE : FALSE);
        ::EnableWindow(st->hClearBtn, (::K7BasePasswordVaultGetSavedCount() > 0) ? TRUE : FALSE);
    }

    void ReloadVaultList(VaultDialogState* st, const std::wstring& selectPwd = L"")
    {
        ListView_DeleteAllItems(st->hList);
        st->WipeItems();

        const MO_UINT32 total = ::K7BasePasswordVaultGetCount();
        const MO_UINT32 savedCount = ::K7BasePasswordVaultGetSavedCount();
        MO_UINT32 builtInShown = 0;

        int selectIdx = -1;
        for (MO_UINT32 i = 0; i < total; ++i)
        {
            wchar_t buf[4096] = {};
            unsigned long long useCount = 0;
            unsigned long long lastUsed = 0;
            MO_UINT32 flags = 0;
            if (MO_RESULT_SUCCESS_OK != ::K7BasePasswordVaultGetEntryByRank(
                i, buf, static_cast<MO_UINT32>(sizeof(buf) / sizeof(buf[0])),
                &useCount, &lastUsed, &flags))
            {
                continue;
            }

            const bool isBuiltIn = (flags & K7_VAULT_ENTRY_FLAG_BUILTIN) != 0;
            if (isBuiltIn && !st->ShowBuiltIn)
            {
                ::SecureZeroMemory(buf, sizeof(buf));
                continue;
            }
            if (isBuiltIn)
                ++builtInShown;

            DisplayedEntry entry;
            entry.Password = buf;
            entry.UseCount = useCount;
            entry.Flags = flags;
            ::SecureZeroMemory(buf, sizeof(buf));

            const int row = static_cast<int>(st->Items.size());
            if (!selectPwd.empty() && entry.Password == selectPwd)
                selectIdx = row;

            wchar_t rankText[32] = {};
            std::swprintf(rankText, 32, L"%d", row + 1);

            wchar_t usesText[32] = {};
            std::swprintf(usesText, 32, L"%llu", entry.UseCount);

            LPCWSTR typeText = isBuiltIn
                ? L"Built-in"
                : ((entry.Flags & K7_VAULT_ENTRY_FLAG_MANUAL) != 0 && entry.UseCount == 0 ? L"Manual" : L"Saved");

            LVITEMW lvi = {};
            lvi.mask = LVIF_TEXT;
            lvi.iItem = row;
            lvi.pszText = rankText;
            ListView_InsertItem(st->hList, &lvi);
            ListView_SetItemText(st->hList, row, 1, const_cast<LPWSTR>(entry.Password.c_str()));
            ListView_SetItemText(st->hList, row, 2, usesText);
            ListView_SetItemText(st->hList, row, 3, const_cast<LPWSTR>(typeText));

            st->Items.push_back(std::move(entry));
        }

        if (selectIdx >= 0)
        {
            ListView_SetItemState(st->hList, selectIdx, LVIS_SELECTED | LVIS_FOCUSED, LVIS_SELECTED | LVIS_FOCUSED);
            ListView_EnsureVisible(st->hList, selectIdx, FALSE);
        }

        wchar_t statusBuf[128] = {};
        if (st->ShowBuiltIn)
            std::swprintf(statusBuf, 128, L"%u saved  |  %u built-in defaults", savedCount, builtInShown);
        else
            std::swprintf(statusBuf, 128, L"%u saved passwords", savedCount);
        ::SetWindowTextW(st->hStatusLabel, statusBuf);

        UpdateActionButtons(st);
    }

    void SaveTimeoutField(VaultDialogState* st)
    {
        wchar_t tBuf[32] = {};
        ::GetWindowTextW(st->hTimeoutEdit, tBuf, 32);
        wchar_t* endPtr = nullptr;
        unsigned long val = std::wcstoul(tBuf, &endPtr, 10);
        if (endPtr == tBuf)
            val = 30;
        if (val > 3600)
            val = 3600;
        ::K7BaseSetAutoPasswordTimeoutSeconds(static_cast<MO_UINT32>(val));
    }

    void HandleAddPassword(VaultDialogState* st)
    {
        const int len = ::GetWindowTextLengthW(st->hAddEdit);
        if (len <= 0 || len > 4090)
        {
            ::SetFocus(st->hAddEdit);
            return;
        }
        std::wstring pwd(static_cast<size_t>(len) + 1, L'\0');
        ::GetWindowTextW(st->hAddEdit, pwd.data(), len + 1);
        pwd.resize(static_cast<size_t>(len));

        ::K7BasePasswordVaultAddManual(pwd.c_str());
        ::SetWindowTextW(st->hAddEdit, L"");
        ReloadVaultList(st, pwd);
        ::SetWindowTextW(st->hStatusLabel, L"Password added to vault.");
        if (!pwd.empty())
            ::SecureZeroMemory(pwd.data(), pwd.size() * sizeof(wchar_t));
        ::SetFocus(st->hAddEdit);
    }

    void HandleCopySelected(VaultDialogState* st)
    {
        const int sel = ListView_GetNextItem(st->hList, -1, LVNI_SELECTED);
        if (sel >= 0 && static_cast<size_t>(sel) < st->Items.size())
        {
            CopyTextToClipboard(st->hWnd, st->Items[sel].Password);
            ::SetWindowTextW(st->hStatusLabel, L"Copied selected password to clipboard.");
        }
    }

    void HandleRemoveSelected(VaultDialogState* st)
    {
        const int sel = ListView_GetNextItem(st->hList, -1, LVNI_SELECTED);
        if (sel < 0 || static_cast<size_t>(sel) >= st->Items.size())
            return;
        if ((st->Items[sel].Flags & K7_VAULT_ENTRY_FLAG_BUILTIN) != 0)
            return;

        ::K7BasePasswordVaultRemove(st->Items[sel].Password.c_str());
        ReloadVaultList(st);
        ::SetWindowTextW(st->hStatusLabel, L"Removed password from vault.");
    }

    void RefreshBgBrush(VaultDialogState* st)
    {
        if (st->hBgBrush)
        {
            ::DeleteObject(st->hBgBrush);
            st->hBgBrush = nullptr;
        }
        const bool isDark = (::K7UserIsDarkModeEnabled() != FALSE);
        st->hBgBrush = ::CreateSolidBrush(isDark ? RGB(32, 32, 34) : RGB(246, 246, 248));
    }

    LRESULT CALLBACK VaultDialogProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam)
    {
        VaultDialogState* st = reinterpret_cast<VaultDialogState*>(::GetWindowLongPtrW(hwnd, GWLP_USERDATA));

        switch (msg)
        {
        case WM_NCCREATE:
        {
            CREATESTRUCTW* cs = reinterpret_cast<CREATESTRUCTW*>(lParam);
            ::SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(cs->lpCreateParams));
            return TRUE;
        }

        case WM_CREATE:
        {
            if (!st) return -1;
            st->hWnd = hwnd;
            st->Dpi = static_cast<int>(::GetDpiForWindow(hwnd));
            if (st->Dpi <= 0) st->Dpi = 96;
            auto S = [&](int v) { return ScaleDpi(v, st->Dpi); };

            RefreshBgBrush(st);

            LOGFONTW lf = {};
            lf.lfHeight = -S(14);
            lf.lfWeight = FW_NORMAL;
            ::wcscpy_s(lf.lfFaceName, LF_FACESIZE, L"Segoe UI");
            st->hFont = ::CreateFontIndirectW(&lf);

            const int pad = S(16);
            const int w = S(520);
            const int innerW = w - pad * 2;
            HINSTANCE hInst = ::GetModuleHandleW(nullptr);

            HWND hAddLbl = ::CreateWindowExW(0, L"STATIC", L"Add password:",
                WS_CHILD | WS_VISIBLE | SS_CENTERIMAGE,
                pad, pad, S(96), S(28), hwnd, nullptr, hInst, nullptr);

            st->hAddEdit = ::CreateWindowExW(WS_EX_CLIENTEDGE, L"EDIT", L"",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL,
                pad + S(100), pad, innerW - S(190), S(28), hwnd,
                reinterpret_cast<HMENU>(static_cast<INT_PTR>(IDC_ADD_EDIT)), hInst, nullptr);

            st->hAddBtn = ::CreateWindowExW(0, L"BUTTON", L"Add",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_DEFPUSHBUTTON,
                w - pad - S(82), pad, S(82), S(28), hwnd,
                reinterpret_cast<HMENU>(static_cast<INT_PTR>(IDB_ADD_BTN)), hInst, nullptr);

            const int listTop = pad + S(38);
            const int listH = S(268);
            st->hList = ::CreateWindowExW(WS_EX_CLIENTEDGE, WC_LISTVIEWW, L"",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS,
                pad, listTop, innerW, listH, hwnd,
                reinterpret_cast<HMENU>(static_cast<INT_PTR>(IDC_VAULT_LIST)), hInst, nullptr);

            ListView_SetExtendedListViewStyle(st->hList, LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER);

            auto addCol = [&](int idx, LPCWSTR title, int width)
            {
                LVCOLUMNW col = {};
                col.mask = LVCF_TEXT | LVCF_WIDTH | LVCF_SUBITEM;
                col.pszText = const_cast<LPWSTR>(title);
                col.cx = S(width);
                col.iSubItem = idx;
                ListView_InsertColumn(st->hList, idx, &col);
            };
            addCol(0, L"#", 40);
            addCol(1, L"Password", 268);
            addCol(2, L"Uses", 66);
            addCol(3, L"Type", 92);

            const int row2Top = listTop + listH + S(10);
            st->hShowBuiltIn = ::CreateWindowExW(0, L"BUTTON", L"Show built-in defaults (30)",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_AUTOCHECKBOX,
                pad, row2Top + S(2), S(195), S(24), hwnd,
                reinterpret_cast<HMENU>(static_cast<INT_PTR>(IDC_SHOW_BUILTIN)), hInst, nullptr);
            ::SendMessageW(st->hShowBuiltIn, BM_SETCHECK, BST_CHECKED, 0);

            st->hCopyBtn = ::CreateWindowExW(0, L"BUTTON", L"Copy",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
                w - pad - S(268), row2Top, S(76), S(28), hwnd,
                reinterpret_cast<HMENU>(static_cast<INT_PTR>(IDB_COPY_BTN)), hInst, nullptr);

            st->hRemoveBtn = ::CreateWindowExW(0, L"BUTTON", L"Remove",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
                w - pad - S(184), row2Top, S(82), S(28), hwnd,
                reinterpret_cast<HMENU>(static_cast<INT_PTR>(IDB_REMOVE_BTN)), hInst, nullptr);

            st->hClearBtn = ::CreateWindowExW(0, L"BUTTON", L"Clear Saved",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
                w - pad - S(94), row2Top, S(94), S(28), hwnd,
                reinterpret_cast<HMENU>(static_cast<INT_PTR>(IDB_CLEAR_BTN)), hInst, nullptr);

            const int row3Top = row2Top + S(40);
            HWND hTimeLbl = ::CreateWindowExW(0, L"STATIC", L"Auto-try timeout (sec):",
                WS_CHILD | WS_VISIBLE | SS_CENTERIMAGE,
                pad, row3Top, S(148), S(26), hwnd, nullptr, hInst, nullptr);

            wchar_t tStr[32] = {};
            std::swprintf(tStr, 32, L"%u", ::K7BaseGetAutoPasswordTimeoutSeconds());
            st->hTimeoutEdit = ::CreateWindowExW(WS_EX_CLIENTEDGE, L"EDIT", tStr,
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_NUMBER | ES_RIGHT,
                pad + S(152), row3Top, S(58), S(26), hwnd,
                reinterpret_cast<HMENU>(static_cast<INT_PTR>(IDC_TIMEOUT_EDIT)), hInst, nullptr);

            st->hStatusLabel = ::CreateWindowExW(0, L"STATIC", L"",
                WS_CHILD | WS_VISIBLE | SS_CENTERIMAGE | SS_ENDELLIPSIS,
                pad + S(220), row3Top, innerW - S(308), S(26), hwnd,
                reinterpret_cast<HMENU>(static_cast<INT_PTR>(IDC_STATUS_LABEL)), hInst, nullptr);

            st->hCloseBtn = ::CreateWindowExW(0, L"BUTTON", L"Close",
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_PUSHBUTTON,
                w - pad - S(80), row3Top, S(80), S(28), hwnd,
                reinterpret_cast<HMENU>(static_cast<INT_PTR>(IDB_CLOSE_BTN)), hInst, nullptr);

            HWND allCtrls[] = {
                hAddLbl, st->hAddEdit, st->hAddBtn, st->hList,
                st->hShowBuiltIn, st->hCopyBtn, st->hRemoveBtn, st->hClearBtn,
                hTimeLbl, st->hTimeoutEdit, st->hStatusLabel, st->hCloseBtn
            };
            for (HWND hc : allCtrls)
                ::SendMessageW(hc, WM_SETFONT, reinterpret_cast<WPARAM>(st->hFont), FALSE);

            ::K7UserApplyWindowTheme(hwnd);
            ReloadVaultList(st);
            ::SetFocus(st->hAddEdit);
            return 0;
        }

        case WM_THEMECHANGED:
            if (st)
            {
                RefreshBgBrush(st);
                ::RedrawWindow(hwnd, nullptr, nullptr, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN);
            }
            return 0;

        case WM_ERASEBKGND:
            if (st && st->hBgBrush)
            {
                RECT rc = {};
                ::GetClientRect(hwnd, &rc);
                ::FillRect(reinterpret_cast<HDC>(wParam), &rc, st->hBgBrush);
                return 1;
            }
            break;

        case WM_CTLCOLORSTATIC:
            if (st && st->hBgBrush)
            {
                HDC hdc = reinterpret_cast<HDC>(wParam);
                const bool isDark = (::K7UserIsDarkModeEnabled() != FALSE);
                ::SetBkMode(hdc, TRANSPARENT);
                ::SetTextColor(hdc, isDark ? RGB(235, 235, 240) : RGB(28, 28, 30));
                return reinterpret_cast<LRESULT>(st->hBgBrush);
            }
            break;

        case WM_NOTIFY:
            if (st && lParam)
            {
                NMHDR* hdr = reinterpret_cast<NMHDR*>(lParam);
                if (hdr->idFrom == IDC_VAULT_LIST)
                {
                    if (hdr->code == LVN_ITEMCHANGED)
                        UpdateActionButtons(st);
                    else if (hdr->code == NM_DBLCLK)
                        HandleCopySelected(st);
                }
            }
            break;

        case WM_COMMAND:
            if (st)
            {
                const int id = LOWORD(wParam);
                const int code = HIWORD(wParam);
                if (id == IDB_ADD_BTN && code == BN_CLICKED)
                {
                    HandleAddPassword(st);
                    return 0;
                }
                if (id == IDB_COPY_BTN && code == BN_CLICKED)
                {
                    HandleCopySelected(st);
                    return 0;
                }
                if (id == IDB_REMOVE_BTN && code == BN_CLICKED)
                {
                    HandleRemoveSelected(st);
                    return 0;
                }
                if (id == IDB_CLEAR_BTN && code == BN_CLICKED)
                {
                    if (::MessageBoxW(
                        hwnd,
                        L"Remove all your saved archive passwords?\n(Built-in default passwords remain available.)",
                        L"bzip",
                        MB_YESNO | MB_ICONQUESTION) == IDYES)
                    {
                        ::K7BasePasswordVaultClear();
                        ReloadVaultList(st);
                        ::SetWindowTextW(st->hStatusLabel, L"Cleared all saved passwords.");
                    }
                    return 0;
                }
                if (id == IDC_SHOW_BUILTIN && code == BN_CLICKED)
                {
                    st->ShowBuiltIn = (::SendMessageW(st->hShowBuiltIn, BM_GETCHECK, 0, 0) == BST_CHECKED);
                    ReloadVaultList(st);
                    return 0;
                }
                if ((id == IDB_CLOSE_BTN || id == IDCANCEL) && (code == BN_CLICKED || code == 0))
                {
                    ::PostMessageW(hwnd, WM_CLOSE, 0, 0);
                    return 0;
                }
            }
            break;

        case WM_CLOSE:
            if (st)
            {
                SaveTimeoutField(st);
                st->Running = false;
            }
            ::DestroyWindow(hwnd);
            return 0;

        case WM_DESTROY:
            if (st)
            {
                st->WipeItems();
                if (st->hFont) { ::DeleteObject(st->hFont); st->hFont = nullptr; }
                if (st->hBgBrush) { ::DeleteObject(st->hBgBrush); st->hBgBrush = nullptr; }
                st->Running = false;
            }
            return 0;
        }

        return ::DefWindowProcW(hwnd, msg, wParam, lParam);
    }
}

void Bzip::VaultDialog::Show(_In_opt_ HWND ParentWindowHandle)
{
    static bool s_ClassRegistered = false;
    HINSTANCE hInst = ::GetModuleHandleW(nullptr);
    if (!s_ClassRegistered)
    {
        WNDCLASSEXW wc = {};
        wc.cbSize = sizeof(wc);
        wc.lpfnWndProc = VaultDialogProc;
        wc.hInstance = hInst;
        wc.hCursor = ::LoadCursorW(nullptr, IDC_ARROW);
        wc.lpszClassName = kVaultWndClass;
        if (::RegisterClassExW(&wc) || ::GetLastError() == ERROR_CLASS_ALREADY_EXISTS)
            s_ClassRegistered = true;
    }

    int dpi = ParentWindowHandle ? static_cast<int>(::GetDpiForWindow(ParentWindowHandle)) : 96;
    if (dpi <= 0) dpi = 96;

    RECT rc = { 0, 0, ScaleDpi(520, dpi), ScaleDpi(416, dpi) };
    const DWORD style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
    ::AdjustWindowRectEx(&rc, style, FALSE, WS_EX_DLGMODALFRAME);
    const int winW = rc.right - rc.left;
    const int winH = rc.bottom - rc.top;

    int x = CW_USEDEFAULT;
    int y = CW_USEDEFAULT;
    if (ParentWindowHandle && ::IsWindow(ParentWindowHandle))
    {
        RECT prc = {};
        if (::GetWindowRect(ParentWindowHandle, &prc))
        {
            x = prc.left + ((prc.right - prc.left) - winW) / 2;
            y = prc.top + ((prc.bottom - prc.top) - winH) / 2;
        }
    }

    VaultDialogState state;
    HWND hwnd = ::CreateWindowExW(
        WS_EX_DLGMODALFRAME,
        kVaultWndClass,
        L"bzip — Password Vault",
        style,
        x, y, winW, winH,
        ParentWindowHandle,
        nullptr,
        hInst,
        &state);
    if (!hwnd)
        return;

    const bool disabledParent = (ParentWindowHandle && ::IsWindowEnabled(ParentWindowHandle));
    if (disabledParent)
        ::EnableWindow(ParentWindowHandle, FALSE);

    ::ShowWindow(hwnd, SW_SHOW);
    ::UpdateWindow(hwnd);

    MSG msg = {};
    while (state.Running && ::GetMessageW(&msg, nullptr, 0, 0) > 0)
    {
        if (msg.message == WM_KEYDOWN)
        {
            if (msg.wParam == VK_ESCAPE)
            {
                ::PostMessageW(hwnd, WM_CLOSE, 0, 0);
                continue;
            }
            if (msg.wParam == VK_RETURN && ::GetFocus() == state.hAddEdit)
            {
                HandleAddPassword(&state);
                continue;
            }
            if (msg.wParam == VK_DELETE && ::GetFocus() == state.hList)
            {
                HandleRemoveSelected(&state);
                continue;
            }
        }
        if (!::IsDialogMessageW(hwnd, &msg))
        {
            ::TranslateMessage(&msg);
            ::DispatchMessageW(&msg);
        }
    }

    if (disabledParent && ::IsWindow(ParentWindowHandle))
    {
        ::EnableWindow(ParentWindowHandle, TRUE);
        ::SetForegroundWindow(ParentWindowHandle);
    }
}