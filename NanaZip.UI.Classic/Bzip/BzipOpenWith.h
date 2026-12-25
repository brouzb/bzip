/*
 * PROJECT:    bzip
 * FILE:       BzipOpenWith.h
 * PURPOSE:    Launch native Windows "Open With..." picker for extracted archive files
 *
 * LICENSE:    The MIT License
 */

#ifndef BZIP_OPEN_WITH_H
#define BZIP_OPEN_WITH_H

#include <Windows.h>

namespace Bzip::OpenWith
{
    bool Launch(_In_opt_ HWND ParentWindow, _In_ LPCWSTR ExtractedFilePath);
}

#endif // !BZIP_OPEN_WITH_H