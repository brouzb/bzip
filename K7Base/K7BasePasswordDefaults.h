/*
 * PROJECT:    bzip / K7Base
 * FILE:       K7BasePasswordDefaults.h
 * PURPOSE:    Built-in common archive password fallback dictionary
 *
 * LICENSE:    The MIT License
 */

#ifndef K7_BASE_PASSWORD_DEFAULTS
#define K7_BASE_PASSWORD_DEFAULTS

#include <Windows.h>

namespace K7Base::PasswordDefaults
{
    // 30 widely used archive passwords tested AFTER the user's own vault entries.
    // Duplicates already present in the user's vault are automatically skipped.
    inline constexpr LPCWSTR kBuiltInCommonPasswords[] =
    {
        L"123",
        L"1234",
        L"12345",
        L"123456",
        L"12345678",
        L"123456789",
        L"1234567890",
        L"0000",
        L"1111",
        L"password",
        L"pass",
        L"admin",
        L"qwerty",
        L"abc123",
        L"infected",
        L"soft98.ir",
        L"www.soft98.ir",
        L"www.p30download.com",
        L"p30download.com",
        L"www.downloadha.com",
        L"downloadha.com",
        L"www.yasdl.com",
        L"yasdl.com",
        L"www.sarzamindownload.com",
        L"www.patoghu.com",
        L"www.download.ir",
        L"www.mihandownload.com",
        L"www.softgozar.com",
        L"www.par30games.net",
        L"www.vgdl.ir"
    };
}

#endif // !K7_BASE_PASSWORD_DEFAULTS