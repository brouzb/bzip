/*
 * PROJECT:    bzip
 * FILE:       BzipPasswordBar.h
 * PURPOSE:    Inline toolbar button showing the active archive password
 *             to the left of Passwords; clicking copies it to clipboard.
 *
 * LICENSE:    The MIT License
 */

#ifndef BZIP_PASSWORD_BAR_H
#define BZIP_PASSWORD_BAR_H

#include <Windows.h>

namespace Bzip::PasswordBar
{
    void Initialize(UINT ButtonCommandId);
    void Update(_In_opt_ HWND MainWindow, _In_opt_ HWND ToolBar, _In_opt_ LPCWSTR Password);
    void CopyActivePassword(_In_opt_ HWND MainWindow, _In_opt_ HWND ToolBar);
    void Clear(_In_opt_ HWND MainWindow, _In_opt_ HWND ToolBar);
}

#endif // !BZIP_PASSWORD_BAR_H