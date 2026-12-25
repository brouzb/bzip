/*
 * PROJECT:    bzip
 * FILE:       BzipVaultDialog.h
 * PURPOSE:    Modal Smart Password Vault manager window (view, add, remove, copy, timeout)
 *
 * LICENSE:    The MIT License
 */

#ifndef BZIP_VAULT_DIALOG_H
#define BZIP_VAULT_DIALOG_H

#include <Windows.h>

namespace Bzip::VaultDialog
{
    void Show(_In_opt_ HWND ParentWindowHandle);
}

#endif // !BZIP_VAULT_DIALOG_H