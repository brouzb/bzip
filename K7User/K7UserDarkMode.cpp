/*
 * PROJECT:    bzip Platform User Library (K7User)
 * FILE:       K7UserDarkMode.cpp
 * PURPOSE:    Apple-style UI Engine (Integrated Flat Vector Toolbar + Sun/Moon Toggle)
 */

#include "K7UserPrivate.h"

#include <Mile.Helpers.h>
#include <Mile.Helpers.CppBase.h>

#include <K7Base.h>

#include <Uxtheme.h>
#pragma comment(lib, "Uxtheme.lib")

EXTERN_C HTHEME WINAPI OpenNcThemeData(
    _In_opt_ HWND hwnd,
    _In_ LPCWSTR pszClassList);

EXTERN_C HRESULT WINAPI GetThemeClass(
    _In_ HTHEME hTheme,
    _Out_ LPWSTR pszClassName,
    _In_ int cchClassName);

#include <vssym32.h>
#include <Richedit.h>

#include <dwmapi.h>
#pragma comment(lib, "dwmapi.lib")

#include <CommCtrl.h>
#pragma comment(lib, "comctl32.lib")

#include <shellapi.h>
#pragma comment(lib, "shell32.lib")
#pragma comment(lib, "advapi32.lib")

#include <cmath>

#ifndef DWMWA_USE_IMMERSIVE_DARK_MODE
#define DWMWA_USE_IMMERSIVE_DARK_MODE 20
#endif
#ifndef DWMWA_WINDOW_CORNER_PREFERENCE
#define DWMWA_WINDOW_CORNER_PREFERENCE 33
#endif
#ifndef DWMWA_BORDER_COLOR
#define DWMWA_BORDER_COLOR 34
#endif
#ifndef DWMWA_CAPTION_COLOR
#define DWMWA_CAPTION_COLOR 35
#endif
#ifndef DWMWA_TEXT_COLOR
#define DWMWA_TEXT_COLOR 36
#endif

namespace
{
    constexpr UINT WM_K7_APPLY_THEME = WM_APP + 0x351;
    constexpr UINT WM_K7_ELEVATE_CHECK = WM_APP + 0x352;
    constexpr wchar_t K7_ELEVATE_CHECKED_PROP[] = L"K7ElevateChecked";
    constexpr wchar_t K7_CLAMPED_ONCE_PROP[] = L"K7WorkAreaClamped";
    constexpr wchar_t K7_OFFSCREEN_THUMB_PROP[] = L"K7OffScreenThumb";
    constexpr wchar_t K7_SHELL_DLG_CACHE_PROP[] = L"K7ShellDlgCache";
    constexpr wchar_t K7_SHELL_DLG_GUARDED_PROP[] = L"K7ShellDlgGuarded";
    static thread_local int g_BypassDarkDetours = 0;

    struct ScopedBypassDarkDetours
    {
        ScopedBypassDarkDetours() { ++g_BypassDarkDetours; }
        ~ScopedBypassDarkDetours() { --g_BypassDarkDetours; }
    };

    static bool IsSystemShellDialogWindow(_In_opt_ HWND hWnd);
    LRESULT CALLBACK WindowSubclassCallback(
        _In_ HWND hWnd,
        _In_ UINT uMsg,
        _In_ WPARAM wParam,
        _In_ LPARAM lParam,
        _In_ UINT_PTR uIdSubclass,
        _In_ DWORD_PTR dwRefData);
    static void ProtectShellDialogTree(_In_ HWND hWnd);
    constexpr UINT K7_PW_RENDERFULLCONTENT = 0x00000002;
    constexpr UINT K7_WM_DWMSENDICONICTHUMBNAIL = 0x0323;
    constexpr UINT K7_WM_DWMSENDICONICLIVEPREVIEWBITMAP = 0x0326;
    constexpr DWORD K7_DWMWA_FORCE_ICONIC_REPRESENTATION = 7;
    constexpr DWORD K7_DWMWA_HAS_ICONIC_BITMAP = 10;
    static volatile LONG g_InElevatePrompt = 0;
    constexpr wchar_t K7_THEME_REG_PATH[] = L"Software\\bzip";
    constexpr wchar_t K7_THEME_REG_VALUE[] = L"ThemeMode";
    constexpr wchar_t K7_TB_TRACK_PROP[] = L"K7TbHoverTrack";
    constexpr wchar_t K7_TB_TOGGLE_DOWN_PROP[] = L"K7TbToggleDown";
    constexpr wchar_t K7_TB_TOGGLE_HOVER_PROP[] = L"K7TbToggleHover";
    constexpr wchar_t K7_CB_TRACK_PROP[] = L"K7CbHoverTrack";

    // Apple Light Palette (Default)
    const COLORREF g_LightSurfaceColor = RGB(245, 245, 247);      // #F5F5F7
    const COLORREF g_LightContentColor = RGB(255, 255, 255);      // #FFFFFF
    const COLORREF g_LightTextColor = RGB(29, 29, 31);            // #1D1D1F
    const COLORREF g_LightMutedTextColor = RGB(134, 134, 139);    // #86868B
    const COLORREF g_LightDisabledColor = RGB(180, 180, 186);     // #B4B4BA
    const COLORREF g_LightBorderColor = RGB(226, 226, 232);       // #E2E2E8
    const COLORREF g_LightMenuHotColor = RGB(230, 230, 236);      // #E6E6EC
    const COLORREF g_LightBtnPressedColor = RGB(218, 218, 225);   // #DADAE1
    const COLORREF g_LightAccentColor = RGB(0, 122, 255);         // #007AFF
    const COLORREF g_LightGreenColor = RGB(40, 180, 75);          // #28B44B
    const COLORREF g_LightRedColor = RGB(255, 59, 48);            // #FF3B30

    // Apple Dark Palette
    const COLORREF g_DarkSurfaceColor = RGB(28, 28, 30);          // #1C1C1E
    const COLORREF g_DarkContentColor = RGB(36, 36, 38);          // #242426
    const COLORREF g_DarkTextColor = RGB(245, 245, 247);          // #F5F5F7
    const COLORREF g_DarkMutedTextColor = RGB(142, 142, 147);     // #8E8E93
    const COLORREF g_DarkDisabledColor = RGB(92, 92, 96);         // #5C5C60
    const COLORREF g_DarkBorderColor = RGB(56, 56, 58);           // #38383A
    const COLORREF g_DarkMenuHotColor = RGB(52, 52, 56);          // #343438
    const COLORREF g_DarkBtnPressedColor = RGB(68, 68, 72);       // #444448
    const COLORREF g_DarkAccentColor = RGB(10, 132, 255);         // #0A84FF
    const COLORREF g_DarkGreenColor = RGB(48, 209, 88);           // #30D158
    const COLORREF g_DarkRedColor = RGB(255, 69, 58);             // #FF453A

    static volatile LONG g_AppDarkMode = 0; // Default: 0 = Light Mode
    static volatile LONG g_ThemePrefLoaded = 0;
    static volatile bool g_GlobalInitialized = false;

    static inline float K7MinF(float a, float b) { return (a < b) ? a : b; }
    static inline float K7MaxF(float a, float b) { return (a > b) ? a : b; }
    static inline float K7ClampF(float v, float lo, float hi) { return K7MaxF(lo, K7MinF(v, hi)); }

    class K7Canvas
    {
    public:
        HDC MemDc = nullptr;
        HBITMAP Bmp = nullptr;
        HBITMAP OldBmp = nullptr;
        DWORD* Pixels = nullptr;
        int Width = 0;
        int Height = 0;

        K7Canvas(HDC refDc, int w, int h) : Width(w), Height(h)
        {
            if (w <= 0 || h <= 0)
                return;
            MemDc = ::CreateCompatibleDC(refDc);
            if (!MemDc)
                return;
            BITMAPINFO bmi = {};
            bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
            bmi.bmiHeader.biWidth = w;
            bmi.bmiHeader.biHeight = -h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            void* bits = nullptr;
            Bmp = ::CreateDIBSection(refDc, &bmi, DIB_RGB_COLORS, &bits, nullptr, 0);
            if (Bmp && bits)
            {
                Pixels = reinterpret_cast<DWORD*>(bits);
                OldBmp = reinterpret_cast<HBITMAP>(::SelectObject(MemDc, Bmp));
            }
        }

        ~K7Canvas()
        {
            if (MemDc && OldBmp)
                ::SelectObject(MemDc, OldBmp);
            if (Bmp)
                ::DeleteObject(Bmp);
            if (MemDc)
                ::DeleteDC(MemDc);
        }

        bool IsValid() const { return MemDc != nullptr && Pixels != nullptr; }

        void Clear(COLORREF color)
        {
            if (!Pixels)
                return;
            const DWORD bgra =
                (0xFFu << 24) |
                (static_cast<DWORD>(GetRValue(color)) << 16) |
                (static_cast<DWORD>(GetGValue(color)) << 8) |
                static_cast<DWORD>(GetBValue(color));
            const int total = Width * Height;
            for (int i = 0; i < total; ++i)
                Pixels[i] = bgra;
        }

        inline void BlendPixel(int x, int y, COLORREF color, float alpha)
        {
            if (x < 0 || y < 0 || x >= Width || y >= Height || alpha <= 0.002f)
                return;
            if (alpha > 1.0f)
                alpha = 1.0f;
            DWORD& dst = Pixels[y * Width + x];
            const float inv = 1.0f - alpha;
            const float sr = static_cast<float>(GetRValue(color));
            const float sg = static_cast<float>(GetGValue(color));
            const float sb = static_cast<float>(GetBValue(color));
            const float dr = static_cast<float>((dst >> 16) & 0xFF);
            const float dg = static_cast<float>((dst >> 8) & 0xFF);
            const float db = static_cast<float>(dst & 0xFF);
            const DWORD r = static_cast<DWORD>(sr * alpha + dr * inv + 0.5f);
            const DWORD g = static_cast<DWORD>(sg * alpha + dg * inv + 0.5f);
            const DWORD b = static_cast<DWORD>(sb * alpha + db * inv + 0.5f);
            dst = (0xFFu << 24) | (r << 16) | (g << 8) | b;
        }

        static inline float SdRoundRect(float px, float py, float cx, float cy, float hx, float hy, float r)
        {
            const float qx = std::fabs(px - cx) - (hx - r);
            const float qy = std::fabs(py - cy) - (hy - r);
            const float ox = K7MaxF(qx, 0.0f);
            const float oy = K7MaxF(qy, 0.0f);
            return std::sqrt(ox * ox + oy * oy) + K7MinF(K7MaxF(qx, qy), 0.0f) - r;
        }

        static inline float SdSegment(float px, float py, float ax, float ay, float bx, float by)
        {
            const float pax = px - ax;
            const float pay = py - ay;
            const float bax = bx - ax;
            const float bay = by - ay;
            const float denom = bax * bax + bay * bay;
            const float h = (denom > 1e-6f) ? K7ClampF((pax * bax + pay * bay) / denom, 0.0f, 1.0f) : 0.0f;
            const float dx = pax - bax * h;
            const float dy = pay - bay * h;
            return std::sqrt(dx * dx + dy * dy);
        }

        void FillRoundRect(float x0, float y0, float x1, float y1, float r, COLORREF color, float alpha = 1.0f)
        {
            const float cx = (x0 + x1) * 0.5f;
            const float cy = (y0 + y1) * 0.5f;
            const float hx = (x1 - x0) * 0.5f;
            const float hy = (y1 - y0) * 0.5f;
            const float rr = K7MinF(r, K7MinF(hx, hy));
            const int ix0 = (static_cast<int>(std::floor(x0 - 1.0f)) > 0) ? static_cast<int>(std::floor(x0 - 1.0f)) : 0;
            const int iy0 = (static_cast<int>(std::floor(y0 - 1.0f)) > 0) ? static_cast<int>(std::floor(y0 - 1.0f)) : 0;
            const int ix1 = (static_cast<int>(std::ceil(x1 + 1.0f)) < Width) ? static_cast<int>(std::ceil(x1 + 1.0f)) : (Width - 1);
            const int iy1 = (static_cast<int>(std::ceil(y1 + 1.0f)) < Height) ? static_cast<int>(std::ceil(y1 + 1.0f)) : (Height - 1);

            for (int y = iy0; y <= iy1; ++y)
            {
                const float py = static_cast<float>(y) + 0.5f;
                for (int x = ix0; x <= ix1; ++x)
                {
                    const float px = static_cast<float>(x) + 0.5f;
                    const float d = SdRoundRect(px, py, cx, cy, hx, hy, rr);
                    const float cov = K7ClampF(0.5f - d, 0.0f, 1.0f);
                    if (cov > 0.0f)
                        BlendPixel(x, y, color, cov * alpha);
                }
            }
        }

        void StrokeRoundRect(float x0, float y0, float x1, float y1, float r, float thickness, COLORREF color, float alpha = 1.0f)
        {
            const float cx = (x0 + x1) * 0.5f;
            const float cy = (y0 + y1) * 0.5f;
            const float hx = (x1 - x0) * 0.5f;
            const float hy = (y1 - y0) * 0.5f;
            const float rr = K7MinF(r, K7MinF(hx, hy));
            const float halfT = thickness * 0.5f;
            const int pad = static_cast<int>(std::ceil(halfT + 1.5f));
            const int ix0 = (static_cast<int>(std::floor(x0)) - pad > 0) ? (static_cast<int>(std::floor(x0)) - pad) : 0;
            const int iy0 = (static_cast<int>(std::floor(y0)) - pad > 0) ? (static_cast<int>(std::floor(y0)) - pad) : 0;
            const int ix1 = (static_cast<int>(std::ceil(x1)) + pad < Width) ? (static_cast<int>(std::ceil(x1)) + pad) : (Width - 1);
            const int iy1 = (static_cast<int>(std::ceil(y1)) + pad < Height) ? (static_cast<int>(std::ceil(y1)) + pad) : (Height - 1);

            for (int y = iy0; y <= iy1; ++y)
            {
                const float py = static_cast<float>(y) + 0.5f;
                for (int x = ix0; x <= ix1; ++x)
                {
                    const float px = static_cast<float>(x) + 0.5f;
                    const float d = std::fabs(SdRoundRect(px, py, cx, cy, hx, hy, rr)) - halfT;
                    const float cov = K7ClampF(0.5f - d, 0.0f, 1.0f);
                    if (cov > 0.0f)
                        BlendPixel(x, y, color, cov * alpha);
                }
            }
        }

        void FillCircle(float cx, float cy, float r, COLORREF color, float alpha = 1.0f)
        {
            const int ix0 = (static_cast<int>(std::floor(cx - r - 1.5f)) > 0) ? static_cast<int>(std::floor(cx - r - 1.5f)) : 0;
            const int iy0 = (static_cast<int>(std::floor(cy - r - 1.5f)) > 0) ? static_cast<int>(std::floor(cy - r - 1.5f)) : 0;
            const int ix1 = (static_cast<int>(std::ceil(cx + r + 1.5f)) < Width) ? static_cast<int>(std::ceil(cx + r + 1.5f)) : (Width - 1);
            const int iy1 = (static_cast<int>(std::ceil(cy + r + 1.5f)) < Height) ? static_cast<int>(std::ceil(cy + r + 1.5f)) : (Height - 1);

            for (int y = iy0; y <= iy1; ++y)
            {
                const float dy = (static_cast<float>(y) + 0.5f) - cy;
                for (int x = ix0; x <= ix1; ++x)
                {
                    const float dx = (static_cast<float>(x) + 0.5f) - cx;
                    const float d = std::sqrt(dx * dx + dy * dy) - r;
                    const float cov = K7ClampF(0.5f - d, 0.0f, 1.0f);
                    if (cov > 0.0f)
                        BlendPixel(x, y, color, cov * alpha);
                }
            }
        }

        void StrokeCircle(float cx, float cy, float r, float thickness, COLORREF color, float alpha = 1.0f)
        {
            const float halfT = thickness * 0.5f;
            const float ext = r + halfT + 1.5f;
            const int ix0 = (static_cast<int>(std::floor(cx - ext)) > 0) ? static_cast<int>(std::floor(cx - ext)) : 0;
            const int iy0 = (static_cast<int>(std::floor(cy - ext)) > 0) ? static_cast<int>(std::floor(cy - ext)) : 0;
            const int ix1 = (static_cast<int>(std::ceil(cx + ext)) < Width) ? static_cast<int>(std::ceil(cx + ext)) : (Width - 1);
            const int iy1 = (static_cast<int>(std::ceil(cy + ext)) < Height) ? static_cast<int>(std::ceil(cy + ext)) : (Height - 1);

            for (int y = iy0; y <= iy1; ++y)
            {
                const float dy = (static_cast<float>(y) + 0.5f) - cy;
                for (int x = ix0; x <= ix1; ++x)
                {
                    const float dx = (static_cast<float>(x) + 0.5f) - cx;
                    const float d = std::fabs(std::sqrt(dx * dx + dy * dy) - r) - halfT;
                    const float cov = K7ClampF(0.5f - d, 0.0f, 1.0f);
                    if (cov > 0.0f)
                        BlendPixel(x, y, color, cov * alpha);
                }
            }
        }

        void StrokeSegment(float ax, float ay, float bx, float by, float thickness, COLORREF color, float alpha = 1.0f)
        {
            const float halfT = thickness * 0.5f;
            const float pad = halfT + 1.5f;
            const int ix0 = (static_cast<int>(std::floor(K7MinF(ax, bx) - pad)) > 0) ? static_cast<int>(std::floor(K7MinF(ax, bx) - pad)) : 0;
            const int iy0 = (static_cast<int>(std::floor(K7MinF(ay, by) - pad)) > 0) ? static_cast<int>(std::floor(K7MinF(ay, by) - pad)) : 0;
            const int ix1 = (static_cast<int>(std::ceil(K7MaxF(ax, bx) + pad)) < Width) ? static_cast<int>(std::ceil(K7MaxF(ax, bx) + pad)) : (Width - 1);
            const int iy1 = (static_cast<int>(std::ceil(K7MaxF(ay, by) + pad)) < Height) ? static_cast<int>(std::ceil(K7MaxF(ay, by) + pad)) : (Height - 1);

            for (int y = iy0; y <= iy1; ++y)
            {
                const float py = static_cast<float>(y) + 0.5f;
                for (int x = ix0; x <= ix1; ++x)
                {
                    const float px = static_cast<float>(x) + 0.5f;
                    const float d = SdSegment(px, py, ax, ay, bx, by) - halfT;
                    const float cov = K7ClampF(0.5f - d, 0.0f, 1.0f);
                    if (cov > 0.0f)
                        BlendPixel(x, y, color, cov * alpha);
                }
            }
        }

        void DrawSunSymbol(float cx, float cy, float radius, COLORREF color)
        {
            const float coreR = radius * 0.44f;
            const float innerR = radius * 0.68f;
            const float outerR = radius * 0.96f;
            const float stroke = K7MaxF(1.25f, radius * 0.19f);
            FillCircle(cx, cy, coreR, color);
            static const float kDir[8][2] = {
                { 1.0f, 0.0f }, { -1.0f, 0.0f }, { 0.0f, 1.0f }, { 0.0f, -1.0f },
                { 0.7071f, 0.7071f }, { -0.7071f, 0.7071f }, { 0.7071f, -0.7071f }, { -0.7071f, -0.7071f }
            };
            for (int i = 0; i < 8; ++i)
            {
                StrokeSegment(
                    cx + kDir[i][0] * innerR, cy + kDir[i][1] * innerR,
                    cx + kDir[i][0] * outerR, cy + kDir[i][1] * outerR,
                    stroke, color);
            }
        }

        void DrawMoonSymbol(float cx, float cy, float radius, COLORREF color)
        {
            const float cutX = cx + radius * 0.42f;
            const float cutY = cy - radius * 0.24f;
            const float cutR = radius * 0.80f;
            const int ix0 = (static_cast<int>(std::floor(cx - radius - 1.5f)) > 0) ? static_cast<int>(std::floor(cx - radius - 1.5f)) : 0;
            const int iy0 = (static_cast<int>(std::floor(cy - radius - 1.5f)) > 0) ? static_cast<int>(std::floor(cy - radius - 1.5f)) : 0;
            const int ix1 = (static_cast<int>(std::ceil(cx + radius + 1.5f)) < Width) ? static_cast<int>(std::ceil(cx + radius + 1.5f)) : (Width - 1);
            const int iy1 = (static_cast<int>(std::ceil(cy + radius + 1.5f)) < Height) ? static_cast<int>(std::ceil(cy + radius + 1.5f)) : (Height - 1);

            for (int y = iy0; y <= iy1; ++y)
            {
                const float py = static_cast<float>(y) + 0.5f;
                for (int x = ix0; x <= ix1; ++x)
                {
                    const float px = static_cast<float>(x) + 0.5f;
                    const float dMain = std::sqrt((px - cx) * (px - cx) + (py - cy) * (py - cy)) - radius;
                    const float dCut = std::sqrt((px - cutX) * (px - cutX) + (py - cutY) * (py - cutY)) - cutR;
                    const float d = K7MaxF(dMain, -dCut);
                    const float cov = K7ClampF(0.5f - d, 0.0f, 1.0f);
                    if (cov > 0.0f)
                        BlendPixel(x, y, color, cov);
                }
            }
        }

        void DrawAppleToolbarIcon(int iconId, float cx, float cy, float size, COLORREF color)
        {
            const float r = size * 0.44f;
            const float sw = K7MaxF(1.45f, size * 0.085f);

            switch (iconId)
            {
            case 1:
                StrokeRoundRect(cx - r, cy - r, cx + r, cy + r, size * 0.16f, sw, color);
                StrokeSegment(cx - r * 0.48f, cy, cx + r * 0.48f, cy, sw, color);
                StrokeSegment(cx, cy - r * 0.48f, cx, cy + r * 0.48f, sw, color);
                break;

            case 2:
            {
                const float topY = cy - r * 0.92f;
                const float midY = cy + r * 0.20f;
                const float botY = cy + r * 0.88f;
                const float leftX = cx - r * 0.82f;
                const float rightX = cx + r * 0.82f;
                StrokeSegment(cx, midY, cx, topY, sw, color);
                StrokeSegment(cx, topY, cx - r * 0.38f, topY + r * 0.40f, sw, color);
                StrokeSegment(cx, topY, cx + r * 0.38f, topY + r * 0.40f, sw, color);
                StrokeSegment(leftX, cy + r * 0.12f, leftX, botY, sw, color);
                StrokeSegment(rightX, cy + r * 0.12f, rightX, botY, sw, color);
                StrokeSegment(leftX, botY, rightX, botY, sw, color);
                break;
            }

            case 3:
                StrokeCircle(cx, cy, r, sw, color);
                StrokeSegment(cx - r * 0.40f, cy + r * 0.02f, cx - r * 0.10f, cy + r * 0.34f, sw, color);
                StrokeSegment(cx - r * 0.10f, cy + r * 0.34f, cx + r * 0.44f, cy - r * 0.32f, sw, color);
                break;

            case 4:
            {
                const float dx = r * 0.22f;
                const float dy = r * 0.22f;
                StrokeSegment(cx - r * 0.90f, cy - r * 0.90f, cx + r * 0.34f, cy - r * 0.90f, sw, color);
                StrokeSegment(cx - r * 0.90f, cy - r * 0.90f, cx - r * 0.90f, cy + r * 0.42f, sw, color);
                StrokeRoundRect(cx - r * 0.46f + dx * 0.3f, cy - r * 0.44f + dy * 0.3f,
                                cx + r * 0.88f, cy + r * 0.92f, size * 0.12f, sw, color);
                break;
            }

            case 5:
                StrokeCircle(cx, cy, r, sw, color);
                StrokeSegment(cx - r * 0.46f, cy, cx + r * 0.44f, cy, sw, color);
                StrokeSegment(cx + r * 0.44f, cy, cx + r * 0.06f, cy - r * 0.38f, sw, color);
                StrokeSegment(cx + r * 0.44f, cy, cx + r * 0.06f, cy + r * 0.38f, sw, color);
                break;

            case 6:
            {
                const float lidY = cy - r * 0.56f;
                const float botY = cy + r * 0.88f;
                StrokeSegment(cx - r * 0.82f, lidY, cx + r * 0.82f, lidY, sw, color);
                StrokeSegment(cx - r * 0.32f, lidY, cx - r * 0.26f, cy - r * 0.90f, sw, color);
                StrokeSegment(cx + r * 0.32f, lidY, cx + r * 0.26f, cy - r * 0.90f, sw, color);
                StrokeSegment(cx - r * 0.26f, cy - r * 0.90f, cx + r * 0.26f, cy - r * 0.90f, sw, color);
                StrokeRoundRect(cx - r * 0.62f, lidY + sw * 0.4f, cx + r * 0.62f, botY, size * 0.10f, sw, color);
                StrokeSegment(cx - r * 0.22f, lidY + r * 0.42f, cx - r * 0.22f, botY - r * 0.30f, sw * 0.85f, color);
                StrokeSegment(cx + r * 0.22f, lidY + r * 0.42f, cx + r * 0.22f, botY - r * 0.30f, sw * 0.85f, color);
                break;
            }

            case 7:
                StrokeCircle(cx, cy, r, sw, color);
                FillCircle(cx, cy - r * 0.42f, K7MaxF(1.0f, sw * 0.65f), color);
                StrokeSegment(cx, cy - r * 0.06f, cx, cy + r * 0.46f, sw, color);
                break;

            case 8:
                StrokeCircle(cx - r * 0.38f, cy, r * 0.36f, sw, color);
                StrokeSegment(cx - r * 0.02f, cy, cx + r * 0.82f, cy, sw, color);
                StrokeSegment(cx + r * 0.44f, cy, cx + r * 0.44f, cy + r * 0.34f, sw, color);
                StrokeSegment(cx + r * 0.74f, cy, cx + r * 0.74f, cy + r * 0.42f, sw, color);
                break;

            case 9:
                StrokeSegment(cx - r * 0.68f, cy - r * 0.48f, cx + r * 0.68f, cy - r * 0.48f, sw, color);
                StrokeSegment(cx - r * 0.24f, cy - r * 0.48f, cx - r * 0.24f, cy - r * 0.72f, sw, color);
                StrokeSegment(cx + r * 0.24f, cy - r * 0.48f, cx + r * 0.24f, cy - r * 0.72f, sw, color);
                StrokeSegment(cx - r * 0.24f, cy - r * 0.72f, cx + r * 0.24f, cy - r * 0.72f, sw, color);
                StrokeSegment(cx - r * 0.50f, cy - r * 0.48f, cx - r * 0.42f, cy + r * 0.74f, sw, color);
                StrokeSegment(cx + r * 0.50f, cy - r * 0.48f, cx + r * 0.42f, cy + r * 0.74f, sw, color);
                StrokeSegment(cx - r * 0.42f, cy + r * 0.74f, cx + r * 0.42f, cy + r * 0.74f, sw, color);
                StrokeSegment(cx - r * 0.16f, cy - r * 0.16f, cx - r * 0.14f, cy + r * 0.44f, sw, color);
                StrokeSegment(cx + r * 0.16f, cy - r * 0.16f, cx + r * 0.14f, cy + r * 0.44f, sw, color);
                break;

            default:
                StrokeSegment(cx, cy + r * 0.78f, cx, cy - r * 0.78f, sw, color);
                StrokeSegment(cx, cy - r * 0.78f, cx - r * 0.56f, cy - r * 0.20f, sw, color);
                StrokeSegment(cx, cy - r * 0.78f, cx + r * 0.56f, cy - r * 0.20f, sw, color);
                break;
            }
        }
    };

    static HBRUSH GetCachedBrush(HBRUSH& Slot, COLORREF Color)
    {
        if (!Slot)
            Slot = ::CreateSolidBrush(Color);
        return Slot;
    }

    static HBRUSH GetSurfaceBrush(bool Dark)
    {
        static HBRUSH LightBrush = nullptr;
        static HBRUSH DarkBrush = nullptr;
        return Dark
            ? GetCachedBrush(DarkBrush, g_DarkSurfaceColor)
            : GetCachedBrush(LightBrush, g_LightSurfaceColor);
    }

    static HBRUSH GetContentBrush(bool Dark)
    {
        static HBRUSH LightBrush = nullptr;
        static HBRUSH DarkBrush = nullptr;
        return Dark
            ? GetCachedBrush(DarkBrush, g_DarkContentColor)
            : GetCachedBrush(LightBrush, g_LightContentColor);
    }

    static HBRUSH GetBorderBrush(bool Dark)
    {
        static HBRUSH LightBrush = nullptr;
        static HBRUSH DarkBrush = nullptr;
        return Dark
            ? GetCachedBrush(DarkBrush, g_DarkBorderColor)
            : GetCachedBrush(LightBrush, g_LightBorderColor);
    }

    static HBRUSH GetMenuHotBrush(bool Dark)
    {
        static HBRUSH LightBrush = nullptr;
        static HBRUSH DarkBrush = nullptr;
        return Dark
            ? GetCachedBrush(DarkBrush, g_DarkMenuHotColor)
            : GetCachedBrush(LightBrush, g_LightMenuHotColor);
    }

    static HBRUSH GetTextBrush(bool Dark)
    {
        static HBRUSH LightBrush = nullptr;
        static HBRUSH DarkBrush = nullptr;
        return Dark
            ? GetCachedBrush(DarkBrush, g_DarkTextColor)
            : GetCachedBrush(LightBrush, g_LightTextColor);
    }

    static bool LoadSavedThemeFromRegistry()
    {
        HKEY hKey = nullptr;
        bool isDark = false; // Default Light
        if (ERROR_SUCCESS == ::RegOpenKeyExW(
            HKEY_CURRENT_USER, K7_THEME_REG_PATH, 0, KEY_QUERY_VALUE, &hKey))
        {
            DWORD value = 0;
            DWORD type = REG_DWORD;
            DWORD size = sizeof(value);
            if (ERROR_SUCCESS == ::RegQueryValueExW(
                hKey, K7_THEME_REG_VALUE, nullptr, &type, reinterpret_cast<LPBYTE>(&value), &size)
                && type == REG_DWORD)
            {
                isDark = (value != 0);
            }
            ::RegCloseKey(hKey);
        }
        return isDark;
    }

    static void SaveThemeToRegistry(bool isDark)
    {
        HKEY hKey = nullptr;
        if (ERROR_SUCCESS == ::RegCreateKeyExW(
            HKEY_CURRENT_USER, K7_THEME_REG_PATH, 0, nullptr,
            REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, nullptr, &hKey, nullptr))
        {
            DWORD value = isDark ? 1 : 0;
            ::RegSetValueExW(hKey, K7_THEME_REG_VALUE, 0, REG_DWORD, reinterpret_cast<const BYTE*>(&value), sizeof(value));
            ::RegCloseKey(hKey);
        }
    }

    static void EnsureThemePreferenceLoaded()
    {
        if (::InterlockedCompareExchange(&g_ThemePrefLoaded, 1, 0) == 0)
        {
            const bool savedDark = LoadSavedThemeFromRegistry();
            ::InterlockedExchange(&g_AppDarkMode, savedDark ? 1 : 0);
        }
    }

    static inline bool IsCurrentDarkMode()
    {
        EnsureThemePreferenceLoaded();
        return ::InterlockedCompareExchange(&g_AppDarkMode, 0, 0) != 0;
    }

    static void ApplyUxThemeAppMode(bool isDark)
    {
        HMODULE hUx = ::GetModuleHandleW(L"uxtheme.dll");
        if (hUx)
        {
            using FnSetPreferredAppMode = int (WINAPI*)(int);
            using FnFlushMenuThemes = void (WINAPI*)();
            auto fnSetMode = reinterpret_cast<FnSetPreferredAppMode>(::GetProcAddress(hUx, MAKEINTRESOURCEA(135)));
            auto fnFlush = reinterpret_cast<FnFlushMenuThemes>(::GetProcAddress(hUx, MAKEINTRESOURCEA(104)));
            if (fnSetMode)
                fnSetMode(isDark ? 2 : 3);
            if (fnFlush)
                fnFlush();
        }
        ::MileRefreshImmersiveColorPolicyState();
    }

    static LRESULT CALLBACK CallWndProcCallback(_In_ int nCode, _In_ WPARAM wParam, _In_ LPARAM lParam);

    struct ThreadContext
    {
        HHOOK volatile WindowsHookHandle = nullptr;
        HTHEME TabControlThemeHandle = nullptr;
        HTHEME StatusBarThemeHandle = nullptr;

        ThreadContext()
        {
            this->WindowsHookHandle = ::SetWindowsHookExW(
                WH_CALLWNDPROC, ::CallWndProcCallback, nullptr, ::GetCurrentThreadId());
        }

        ~ThreadContext()
        {
            if (this->WindowsHookHandle)
            {
                ::UnhookWindowsHookEx(this->WindowsHookHandle);
                this->WindowsHookHandle = nullptr;
            }
        }
    };
    thread_local ThreadContext g_ThreadContext;

    static void ApplyDwmAppleChrome(_In_ HWND hWnd, bool isDark)
    {
        if (!hWnd || !::IsWindow(hWnd))
            return;
        if ((::GetWindowLongW(hWnd, GWL_STYLE) & WS_CHILD) != 0)
            return;

        ::MileAllowDarkModeForWindow(hWnd, isDark ? TRUE : FALSE);
        ::MileEnableImmersiveDarkModeForWindow(hWnd, isDark);

        BOOL darkVal = isDark ? TRUE : FALSE;
        if (!IsSystemShellDialogWindow(hWnd))
        {
            ::DwmSetWindowAttribute(hWnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &darkVal, sizeof(darkVal));
            ::DwmSetWindowAttribute(hWnd, 19, &darkVal, sizeof(darkVal));
        }

        DWORD cornerPref = 2; // DWMWCP_ROUND
        ::DwmSetWindowAttribute(hWnd, DWMWA_WINDOW_CORNER_PREFERENCE, &cornerPref, sizeof(cornerPref));

        COLORREF captionColor = isDark ? g_DarkSurfaceColor : g_LightSurfaceColor;
        COLORREF textColor = isDark ? g_DarkTextColor : g_LightTextColor;
        COLORREF borderColor = isDark ? g_DarkBorderColor : g_LightBorderColor;

        ::DwmSetWindowAttribute(hWnd, DWMWA_CAPTION_COLOR, &captionColor, sizeof(captionColor));
        ::DwmSetWindowAttribute(hWnd, DWMWA_TEXT_COLOR, &textColor, sizeof(textColor));
        ::DwmSetWindowAttribute(hWnd, DWMWA_BORDER_COLOR, &borderColor, sizeof(borderColor));

        MARGINS zeroMargins = { 0, 0, 0, 0 };
        ::DwmExtendFrameIntoClientArea(hWnd, &zeroMargins);
    }

    static bool IsFileManagerWindowClassName(_In_ LPCWSTR ClassName)
    {
        return (0 == std::wcscmp(ClassName, L"NanaZip.Modern.FileManager")) ||
               (0 == std::wcscmp(ClassName, L"NanaZip::FM")) ||
               (0 == std::wcscmp(ClassName, L"bzip::FM")) ||
               (0 == std::wcscmp(ClassName, L"FM")) ||
               (0 == std::wcscmp(ClassName, L"7-Zip::FM"));
    }

    static bool IsFileManagerPanelWindowClassName(_In_ LPCWSTR ClassName)
    {
        return (0 == std::wcscmp(ClassName, L"NanaZip::Panel")) ||
               (0 == std::wcscmp(ClassName, L"7-Zip::Panel"));
    }

    static bool K7ContainsTextI(_In_opt_ LPCWSTR haystack, _In_opt_ LPCWSTR needle)
    {
        if (!haystack || !needle || !*needle)
            return false;
        const size_t nLen = std::wcslen(needle);
        for (LPCWSTR p = haystack; *p; ++p)
        {
            size_t i = 0;
            while (i < nLen && p[i])
            {
                wchar_t a = p[i];
                wchar_t b = needle[i];
                if (a >= L'A' && a <= L'Z') a = static_cast<wchar_t>(a - L'A' + L'a');
                if (b >= L'A' && b <= L'Z') b = static_cast<wchar_t>(b - L'A' + L'a');
                if (a != b) break;
                ++i;
            }
            if (i == nLen)
                return true;
        }
        return false;
    }

    static bool IsCurrentProcessElevated()
    {
        HANDLE hToken = nullptr;
        if (!::OpenProcessToken(::GetCurrentProcess(), TOKEN_QUERY, &hToken))
            return false;
        TOKEN_ELEVATION elevation = {};
        DWORD cbSize = sizeof(elevation);
        bool elevated = false;
        if (::GetTokenInformation(hToken, TokenElevation, &elevation, sizeof(elevation), &cbSize))
            elevated = (elevation.TokenIsElevated != 0);
        ::CloseHandle(hToken);
        return elevated;
    }

    static HWND FindMainFileManagerWindow()
    {
        struct FindCtx { DWORD Pid; HWND Found; };
        FindCtx ctx = { ::GetCurrentProcessId(), nullptr };

        ::EnumWindows(
            [](_In_ HWND hWnd, _In_ LPARAM lParam) -> BOOL
            {
                FindCtx* c = reinterpret_cast<FindCtx*>(lParam);
                DWORD pid = 0;
                ::GetWindowThreadProcessId(hWnd, &pid);
                if (pid != c->Pid || !::IsWindowVisible(hWnd))
                    return TRUE;
                wchar_t cls[128] = {};
                if (0 != ::GetClassNameW(hWnd, cls, MO_ARRAY_SIZE(cls)) &&
                    IsFileManagerWindowClassName(cls))
                {
                    c->Found = hWnd;
                    return FALSE;
                }
                return TRUE;
            },
            reinterpret_cast<LPARAM>(&ctx));

        return ctx.Found;
    }

    static void KeepSameProcessDialogsAboveMain(_In_ HWND hMain)
    {
        static thread_local bool s_InZOrderFix = false;
        if (s_InZOrderFix || !hMain || !::IsWindow(hMain) || !::IsWindowVisible(hMain) || ::IsIconic(hMain))
            return;

        const DWORD myPid = ::GetCurrentProcessId();
        HWND lowestDlgBelow = nullptr;

        for (HWND cur = ::GetWindow(hMain, GW_HWNDNEXT); cur != nullptr; cur = ::GetWindow(cur, GW_HWNDNEXT))
        {
            DWORD pid = 0;
            ::GetWindowThreadProcessId(cur, &pid);
            if (pid != myPid)
                continue;
            if (!::IsWindowVisible(cur) || ::IsIconic(cur))
                continue;
            if ((::GetWindowLongW(cur, GWL_STYLE) & WS_CHILD) != 0)
                continue;

            wchar_t cls[64] = {};
            if (0 != ::GetClassNameW(cur, cls, MO_ARRAY_SIZE(cls)) &&
                0 == std::wcscmp(cls, L"#32770"))
            {
                RECT rc = {};
                if (::GetWindowRect(cur, &rc) && (rc.right - rc.left) > 20 && (rc.bottom - rc.top) > 20)
                {
                    lowestDlgBelow = cur;
                }
            }
        }

        if (lowestDlgBelow)
        {
            s_InZOrderFix = true;
            UINT flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOSENDCHANGING;
            if (::GetWindowThreadProcessId(hMain, nullptr) != ::GetCurrentThreadId())
                flags |= SWP_ASYNCWINDOWPOS;
            ::SetWindowPos(hMain, lowestDlgBelow, 0, 0, 0, 0, flags);
            s_InZOrderFix = false;
        }
    }

    static void EnsureDialogAboveMain(_In_ HWND hDlg)
    {
        if (!hDlg || !::IsWindow(hDlg))
            return;
        if ((::GetWindowLongW(hDlg, GWL_STYLE) & WS_CHILD) != 0)
            return;

        HWND hMain = FindMainFileManagerWindow();
        if (hMain && hMain != hDlg && ::IsWindowVisible(hMain) && !::IsIconic(hMain))
        {
            if (::GetWindow(hDlg, GW_OWNER) == nullptr &&
                ::GetWindowThreadProcessId(hMain, nullptr) == ::GetCurrentThreadId())
            {
                ::SetWindowLongPtrW(hDlg, GWLP_HWNDPARENT, reinterpret_cast<LONG_PTR>(hMain));
            }
            KeepSameProcessDialogsAboveMain(hMain);
        }

        ::SetWindowPos(hDlg, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        ::BringWindowToTop(hDlg);
        HWND fg = ::GetForegroundWindow();
        if (fg == hMain || fg == nullptr)
        {
            ::SetForegroundWindow(hDlg);
        }
    }

    static std::wstring ExtractTargetDirFromErrorText(_In_ const std::wstring& text)
    {
        size_t pathStart = std::wstring::npos;
        for (size_t i = 0; i + 2 < text.size(); ++i)
        {
            const wchar_t ch = text[i];
            const bool isAlpha = (ch >= L'A' && ch <= L'Z') || (ch >= L'a' && ch <= L'z');
            if (isAlpha && text[i + 1] == L':' && (text[i + 2] == L'\\' || text[i + 2] == L'/'))
            {
                pathStart = i;
            }
        }
        if (pathStart == std::wstring::npos)
            return L"";

        const size_t pathEnd = text.find_first_of(L"\r\n", pathStart);
        std::wstring path = (pathEnd == std::wstring::npos)
            ? text.substr(pathStart)
            : text.substr(pathStart, pathEnd - pathStart);

        while (!path.empty() && (path.back() == L' ' || path.back() == L'\t' || path.back() == L'"'))
            path.pop_back();

        if (K7ContainsTextI(text.c_str(), L"Cannot open output file"))
        {
            const size_t sep = path.find_last_of(L"\\/");
            if (sep != std::wstring::npos && sep > 2)
                path.resize(sep);
        }

        while (path.size() > 3 && (path.back() == L'\\' || path.back() == L'/'))
            path.pop_back();

        return path;
    }

    static std::wstring ResolveArchivePathFromTitle(_In_ HWND hMain)
    {
        if (!hMain || !::IsWindow(hMain))
            return L"";
        wchar_t titleBuf[1024] = {};
        const int len = ::GetWindowTextW(hMain, titleBuf, MO_ARRAY_SIZE(titleBuf));
        if (len <= 3)
            return L"";

        std::wstring candidate(titleBuf, static_cast<size_t>(len));
        const size_t dashPos = candidate.find(L" - bzip");
        if (dashPos != std::wstring::npos)
            candidate.resize(dashPos);

        while (!candidate.empty() && (candidate.back() == L' ' || candidate.back() == L'\\' || candidate.back() == L'/'))
            candidate.pop_back();

        while (candidate.size() > 3)
        {
            const DWORD attr = ::GetFileAttributesW(candidate.c_str());
            if (attr != INVALID_FILE_ATTRIBUTES && (attr & FILE_ATTRIBUTE_DIRECTORY) == 0)
                return candidate;
            const size_t sep = candidate.find_last_of(L"\\/");
            if (sep == std::wstring::npos || sep <= 2)
                break;
            candidate.resize(sep);
        }
        return L"";
    }

    static std::wstring GetCommandLineArgsOnly()
    {
        LPCWSTR cmd = ::GetCommandLineW();
        if (!cmd || !*cmd)
            return L"";
        LPCWSTR p = cmd;
        if (*p == L'"')
        {
            ++p;
            while (*p && *p != L'"') ++p;
            if (*p == L'"') ++p;
        }
        else
        {
            while (*p && *p != L' ' && *p != L'\t') ++p;
        }
        while (*p == L' ' || *p == L'\t') ++p;
        return std::wstring(p);
    }

    static bool IsShellDialogModuleHandle(_In_opt_ HMODULE hMod)
    {
        if (!hMod)
            return false;
        static const LPCWSTR kShellMods[] = {
            L"comdlg32.dll",
            L"ExplorerFrame.dll",
            L"shell32.dll"
        };
        for (size_t i = 0; i < MO_ARRAY_SIZE(kShellMods); ++i)
        {
            HMODULE m = ::GetModuleHandleW(kShellMods[i]);
            if (m && m == hMod)
                return true;
        }
        return false;
    }

    static bool IsAddressInShellDialogModule(_In_opt_ const void* addr)
    {
        if (!addr)
            return false;
        HMODULE hMod = nullptr;
        if (!::GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                reinterpret_cast<LPCWSTR>(addr),
                &hMod))
        {
            return false;
        }
        return IsShellDialogModuleHandle(hMod);
    }

    // Strict Explorer/Common File Dialog classes only (NEVER DirectUIHWND/CtrlNotifySink, which TaskDialog uses)
    static bool IsSystemShellDialogClassName(_In_ LPCWSTR cls)
    {
        return (0 == std::wcscmp(cls, L"DUIViewWndClassName")) ||
               (0 == std::wcscmp(cls, L"SHELLDLL_DefView")) ||
               (0 == std::wcscmp(cls, L"TravelBand")) ||
               (0 == std::wcscmp(cls, L"Address Band Root")) ||
               (0 == std::wcscmp(cls, L"Breadcrumb Parent")) ||
               (0 == std::wcscmp(cls, L"UniversalSearchBand")) ||
               (0 == std::wcscmp(cls, L"NamespaceTreeControl")) ||
               (0 == std::wcscmp(cls, L"SHBrowseForFolder ShellNameSpace Control")) ||
               (0 == std::wcscmp(cls, L"ShellTabWindowClass")) ||
               (0 == std::wcscmp(cls, L"FloatNotifySink"));
    }

    static bool IsSystemShellDialogWindow(_In_opt_ HWND hWnd)
    {
        if (!hWnd || !::IsWindow(hWnd))
            return false;

        HWND root = ::GetAncestor(hWnd, GA_ROOT);
        if (!root)
            root = hWnd;

        const ULONG_PTR cached = reinterpret_cast<ULONG_PTR>(::GetPropW(root, K7_SHELL_DLG_CACHE_PROP));
        if (cached == 2)
            return true;

        wchar_t rootCls[64] = {};
        if (0 != ::GetClassNameW(root, rootCls, MO_ARRAY_SIZE(rootCls)))
        {
            if (IsFileManagerWindowClassName(rootCls))
            {
                ::SetPropW(root, K7_SHELL_DLG_CACHE_PROP, reinterpret_cast<HANDLE>(1));
                return false;
            }
            if (IsSystemShellDialogClassName(rootCls))
            {
                ::SetPropW(root, K7_SHELL_DLG_CACHE_PROP, reinterpret_cast<HANDLE>(2));
                return true;
            }
        }

        if (hWnd != root)
        {
            wchar_t selfCls[64] = {};
            if (0 != ::GetClassNameW(hWnd, selfCls, MO_ARRAY_SIZE(selfCls)) &&
                IsSystemShellDialogClassName(selfCls))
            {
                ::SetPropW(root, K7_SHELL_DLG_CACHE_PROP, reinterpret_cast<HANDLE>(2));
                return true;
            }

            HMODULE selfInst = reinterpret_cast<HMODULE>(::GetWindowLongPtrW(hWnd, GWLP_HINSTANCE));
            if (IsShellDialogModuleHandle(selfInst))
            {
                ::SetPropW(root, K7_SHELL_DLG_CACHE_PROP, reinterpret_cast<HANDLE>(2));
                return true;
            }
        }

        if (cached == 1)
            return false;

        HMODULE rootInst = reinterpret_cast<HMODULE>(::GetWindowLongPtrW(root, GWLP_HINSTANCE));
        if (IsShellDialogModuleHandle(rootInst))
        {
            ::SetPropW(root, K7_SHELL_DLG_CACHE_PROP, reinterpret_cast<HANDLE>(2));
            return true;
        }

        if (0 == std::wcscmp(rootCls, L"#32770"))
        {
            const void* dlgProc = reinterpret_cast<const void*>(::GetWindowLongPtrW(root, DWLP_DLGPROC));
            if (IsAddressInShellDialogModule(dlgProc))
            {
                ::SetPropW(root, K7_SHELL_DLG_CACHE_PROP, reinterpret_cast<HANDLE>(2));
                return true;
            }

            if (::FindWindowExW(root, nullptr, L"DUIViewWndClassName", nullptr) != nullptr ||
                ::FindWindowExW(root, nullptr, L"SHELLDLL_DefView", nullptr) != nullptr ||
                ::FindWindowExW(root, nullptr, L"SHBrowseForFolder ShellNameSpace Control", nullptr) != nullptr)
            {
                ::SetPropW(root, K7_SHELL_DLG_CACHE_PROP, reinterpret_cast<HANDLE>(2));
                return true;
            }
        }

        if (::IsWindowVisible(root))
        {
            ::SetPropW(root, K7_SHELL_DLG_CACHE_PROP, reinterpret_cast<HANDLE>(1));
        }
        return false;
    }

    LRESULT CALLBACK ShellDialogLightGuardCallback(
        _In_ HWND hWnd,
        _In_ UINT uMsg,
        _In_ WPARAM wParam,
        _In_ LPARAM lParam,
        _In_ UINT_PTR uIdSubclass,
        _In_ DWORD_PTR dwRefData)
    {
        UNREFERENCED_PARAMETER(dwRefData);
        if (uMsg == WM_NCDESTROY)
        {
            ::RemoveWindowSubclass(hWnd, ::ShellDialogLightGuardCallback, uIdSubclass);
            ::RemovePropW(hWnd, K7_SHELL_DLG_CACHE_PROP);
            ::RemovePropW(hWnd, K7_SHELL_DLG_GUARDED_PROP);
        }
        ScopedBypassDarkDetours guard;
        return ::DefSubclassProc(hWnd, uMsg, wParam, lParam);
    }

    static void AttachShellDialogLightGuard(_In_ HWND hWnd)
    {
        if (!hWnd || !::IsWindow(hWnd))
            return;
        DWORD_PTR refData = 0;
        if (::GetWindowSubclass(hWnd, WindowSubclassCallback, 0, &refData))
            ::RemoveWindowSubclass(hWnd, WindowSubclassCallback, 0);
        if (!::GetWindowSubclass(hWnd, ::ShellDialogLightGuardCallback, 1, &refData))
            ::SetWindowSubclass(hWnd, ::ShellDialogLightGuardCallback, 1, 0);
    }

    static void ProtectShellDialogTree(_In_ HWND hWnd)
    {
        if (!hWnd || !::IsWindow(hWnd))
            return;
        HWND root = ::GetAncestor(hWnd, GA_ROOT);
        if (!root)
            root = hWnd;

        ::SetPropW(root, K7_SHELL_DLG_CACHE_PROP, reinterpret_cast<HANDLE>(2));
        AttachShellDialogLightGuard(root);
        AttachShellDialogLightGuard(hWnd);

        const bool firstProtect = (::GetPropW(root, K7_SHELL_DLG_GUARDED_PROP) == nullptr);
        if (firstProtect)
            ::SetPropW(root, K7_SHELL_DLG_GUARDED_PROP, reinterpret_cast<HANDLE>(1));

        ::EnumChildWindows(
            root,
            [](_In_ HWND child, _In_ LPARAM) -> BOOL
            {
                AttachShellDialogLightGuard(child);
                return TRUE;
            },
            0);

        if (firstProtect)
        {
            ScopedBypassDarkDetours guard;
            BOOL darkVal = FALSE;
            ::DwmSetWindowAttribute(root, DWMWA_USE_IMMERSIVE_DARK_MODE, &darkVal, sizeof(darkVal));
            ::DwmSetWindowAttribute(root, 19, &darkVal, sizeof(darkVal));
            ::SendMessageW(root, WM_THEMECHANGED, 0, 0);
            ::EnumChildWindows(
                root,
                [](_In_ HWND child, _In_ LPARAM) -> BOOL
                {
                    ::SendMessageW(child, WM_THEMECHANGED, 0, 0);
                    return TRUE;
                },
                0);
            ::RedrawWindow(root, nullptr, nullptr, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN);
        }
    }

    static void SyncWindowClassBackgroundBrush(_In_ HWND hWnd)
    {
        if (!hWnd || !::IsWindow(hWnd))
            return;
        HBRUSH br = GetSurfaceBrush(IsCurrentDarkMode());
        if (br)
            ::SetClassLongPtrW(hWnd, GCLP_HBRBACKGROUND, reinterpret_cast<LONG_PTR>(br));
    }

    static void ClampFileManagerWindowToWorkArea(_In_ HWND hWnd)
    {
        if (!hWnd || !::IsWindow(hWnd) || !::IsWindowVisible(hWnd) || ::IsIconic(hWnd) || ::IsZoomed(hWnd))
            return;
        if (::GetPropW(hWnd, K7_CLAMPED_ONCE_PROP) != nullptr)
            return;
        ::SetPropW(hWnd, K7_CLAMPED_ONCE_PROP, reinterpret_cast<HANDLE>(1));

        RECT rc = {};
        if (!::GetWindowRect(hWnd, &rc))
            return;

        HMONITOR hMon = ::MonitorFromWindow(hWnd, MONITOR_DEFAULTTONEAREST);
        if (!hMon)
            return;
        MONITORINFO mi = {};
        mi.cbSize = sizeof(mi);
        if (!::GetMonitorInfoW(hMon, &mi))
            return;

        const RECT work = mi.rcWork;
        const int workW = work.right - work.left;
        const int workH = work.bottom - work.top;
        if (workW <= 100 || workH <= 100)
            return;

        int w = rc.right - rc.left;
        int h = rc.bottom - rc.top;
        int x = rc.left;
        int y = rc.top;

        if (w > workW) w = workW;
        if (h > workH) h = workH;
        if (x + w > work.right) x = work.right - w;
        if (y + h > work.bottom) y = work.bottom - h;
        if (x < work.left) x = work.left;
        if (y < work.top) y = work.top;

        if (x != rc.left || y != rc.top || w != (rc.right - rc.left) || h != (rc.bottom - rc.top))
        {
            ::SetWindowPos(hWnd, nullptr, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }

    static bool IsWindowPartiallyOffScreen(_In_ HWND hWnd)
    {
        if (!hWnd || !::IsWindow(hWnd) || !::IsWindowVisible(hWnd) || ::IsIconic(hWnd) || ::IsZoomed(hWnd))
            return false;

        RECT frameRc = {};
        if (FAILED(::DwmGetWindowAttribute(hWnd, DWMWA_EXTENDED_FRAME_BOUNDS, &frameRc, sizeof(frameRc))))
        {
            if (!::GetWindowRect(hWnd, &frameRc))
                return false;
        }
        if ((frameRc.right - frameRc.left) <= 8 || (frameRc.bottom - frameRc.top) <= 8)
            return false;

        const POINT corners[4] = {
            { frameRc.left + 2,  frameRc.top + 2 },
            { frameRc.right - 3, frameRc.top + 2 },
            { frameRc.left + 2,  frameRc.bottom - 3 },
            { frameRc.right - 3, frameRc.bottom - 3 }
        };
        for (int i = 0; i < 4; ++i)
        {
            if (::MonitorFromPoint(corners[i], MONITOR_DEFAULTTONULL) == nullptr)
                return true;
        }
        return false;
    }

    static void UpdateOffScreenThumbnailMode(_In_ HWND hWnd, bool forceInvalidate)
    {
        if (!hWnd || !::IsWindow(hWnd) || ::IsIconic(hWnd))
            return;

        const bool offScreen = IsWindowPartiallyOffScreen(hWnd);
        const bool wasOffScreen = (::GetPropW(hWnd, K7_OFFSCREEN_THUMB_PROP) != nullptr);

        if (offScreen != wasOffScreen)
        {
            BOOL enable = offScreen ? TRUE : FALSE;
            ::DwmSetWindowAttribute(hWnd, K7_DWMWA_FORCE_ICONIC_REPRESENTATION, &enable, sizeof(enable));
            ::DwmSetWindowAttribute(hWnd, K7_DWMWA_HAS_ICONIC_BITMAP, &enable, sizeof(enable));
            if (offScreen)
                ::SetPropW(hWnd, K7_OFFSCREEN_THUMB_PROP, reinterpret_cast<HANDLE>(1));
            else
                ::RemovePropW(hWnd, K7_OFFSCREEN_THUMB_PROP);
            ::RemovePropW(hWnd, K7_SHELL_DLG_CACHE_PROP);
            ::RemovePropW(hWnd, K7_SHELL_DLG_GUARDED_PROP);
            if (offScreen)
                ::DwmInvalidateIconicBitmaps(hWnd);
        }
        else if (offScreen && forceInvalidate)
        {
            ::DwmInvalidateIconicBitmaps(hWnd);
        }
    }

    static HBITMAP CaptureCleanWindowDib(
        _In_ HWND hWnd,
        _Out_ RECT& outWinRc,
        _Out_ RECT& outVisLocal,
        _Out_ DWORD*& outBits)
    {
        outBits = nullptr;
        ::SetRectEmpty(&outWinRc);
        ::SetRectEmpty(&outVisLocal);

        if (!::GetWindowRect(hWnd, &outWinRc))
            return nullptr;
        const int winW = outWinRc.right - outWinRc.left;
        const int winH = outWinRc.bottom - outWinRc.top;
        if (winW <= 0 || winH <= 0)
            return nullptr;

        BITMAPINFO bmi = {};
        bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
        bmi.bmiHeader.biWidth = winW;
        bmi.bmiHeader.biHeight = -winH;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        HDC screenDc = ::GetDC(nullptr);
        if (!screenDc)
            return nullptr;
        HDC memDc = ::CreateCompatibleDC(screenDc);
        void* rawBits = nullptr;
        HBITMAP hBmp = memDc ? ::CreateDIBSection(screenDc, &bmi, DIB_RGB_COLORS, &rawBits, nullptr, 0) : nullptr;
        ::ReleaseDC(nullptr, screenDc);

        if (!hBmp || !rawBits)
        {
            if (hBmp) ::DeleteObject(hBmp);
            if (memDc) ::DeleteDC(memDc);
            return nullptr;
        }

        const bool isDark = IsCurrentDarkMode();
        const COLORREF bgRef = isDark ? g_DarkSurfaceColor : g_LightSurfaceColor;
        const DWORD bgPixel = 0xFF000000u |
            (static_cast<DWORD>(GetRValue(bgRef)) << 16) |
            (static_cast<DWORD>(GetGValue(bgRef)) << 8) |
            static_cast<DWORD>(GetBValue(bgRef));

        DWORD* pixels = reinterpret_cast<DWORD*>(rawBits);
        const int total = winW * winH;
        for (int i = 0; i < total; ++i)
            pixels[i] = bgPixel;

        HGDIOBJ oldBmp = ::SelectObject(memDc, hBmp);
        if (!::PrintWindow(hWnd, memDc, K7_PW_RENDERFULLCONTENT))
            ::PrintWindow(hWnd, memDc, 0);
        ::GdiFlush();
        ::SelectObject(memDc, oldBmp);
        ::DeleteDC(memDc);

        RECT monRc = {};
        HMONITOR hMon = ::MonitorFromWindow(hWnd, MONITOR_DEFAULTTONEAREST);
        MONITORINFO mi = {};
        mi.cbSize = sizeof(mi);
        if (hMon && ::GetMonitorInfoW(hMon, &mi))
            monRc = mi.rcMonitor;
        else
            monRc = outWinRc;

        RECT inter = {};
        if (::IntersectRect(&inter, &outWinRc, &monRc))
        {
            outVisLocal.left   = inter.left - outWinRc.left;
            outVisLocal.top    = inter.top - outWinRc.top;
            outVisLocal.right  = inter.right - outWinRc.left;
            outVisLocal.bottom = inter.bottom - outWinRc.top;
        }
        else
        {
            outVisLocal = { 0, 0, winW, winH };
        }

        for (int y = 0; y < winH; ++y)
        {
            DWORD* row = pixels + (y * winW);
            const bool yInside = (y >= outVisLocal.top && y < outVisLocal.bottom);
            for (int x = 0; x < winW; ++x)
            {
                DWORD px = row[x];
                if (isDark && !(yInside && x >= outVisLocal.left && x < outVisLocal.right))
                {
                    const BYTE r = static_cast<BYTE>((px >> 16) & 0xFF);
                    const BYTE g = static_cast<BYTE>((px >> 8) & 0xFF);
                    const BYTE b = static_cast<BYTE>(px & 0xFF);
                    if (r >= 245 && g >= 245 && b >= 245)
                        px = bgPixel;
                }
                row[x] = px | 0xFF000000u;
            }
        }

        outBits = pixels;
        return hBmp;
    }

    static void HandleDwmIconicThumbnail(_In_ HWND hWnd, _In_ LPARAM lParam)
    {
        const int maxW = static_cast<int>(HIWORD(lParam));
        const int maxH = static_cast<int>(LOWORD(lParam));
        if (maxW <= 0 || maxH <= 0)
            return;

        RECT winRc = {};
        RECT visLocal = {};
        DWORD* srcBits = nullptr;
        HBITMAP srcBmp = CaptureCleanWindowDib(hWnd, winRc, visLocal, srcBits);
        if (!srcBmp)
            return;

        const int winW = winRc.right - winRc.left;
        const int winH = winRc.bottom - winRc.top;
        const int visW = visLocal.right - visLocal.left;
        const int visH = visLocal.bottom - visLocal.top;

        int srcX = 0, srcY = 0, srcW = winW, srcH = winH;
        if (visW >= 120 && visH >= 80 && (visW < winW || visH < winH))
        {
            srcX = visLocal.left;
            srcY = visLocal.top;
            srcW = visW;
            srcH = visH;
        }

        const double scaleW = static_cast<double>(maxW) / static_cast<double>(srcW);
        const double scaleH = static_cast<double>(maxH) / static_cast<double>(srcH);
        double scale = (scaleW < scaleH) ? scaleW : scaleH;
        if (scale > 1.0) scale = 1.0;

        int dstW = static_cast<int>(srcW * scale);
        int dstH = static_cast<int>(srcH * scale);
        if (dstW < 1) dstW = 1;
        if (dstH < 1) dstH = 1;
        if (dstW > maxW) dstW = maxW;
        if (dstH > maxH) dstH = maxH;

        BITMAPINFO bmi = {};
        bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
        bmi.bmiHeader.biWidth = dstW;
        bmi.bmiHeader.biHeight = -dstH;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        HDC screenDc = ::GetDC(nullptr);
        HDC srcDc = screenDc ? ::CreateCompatibleDC(screenDc) : nullptr;
        HDC dstDc = screenDc ? ::CreateCompatibleDC(screenDc) : nullptr;
        void* dstRaw = nullptr;
        HBITMAP dstBmp = (screenDc && dstDc) ? ::CreateDIBSection(screenDc, &bmi, DIB_RGB_COLORS, &dstRaw, nullptr, 0) : nullptr;
        if (screenDc) ::ReleaseDC(nullptr, screenDc);

        if (srcDc && dstDc && dstBmp && dstRaw)
        {
            HGDIOBJ oldSrc = ::SelectObject(srcDc, srcBmp);
            HGDIOBJ oldDst = ::SelectObject(dstDc, dstBmp);
            ::SetStretchBltMode(dstDc, HALFTONE);
            ::SetBrushOrgEx(dstDc, 0, 0, nullptr);
            ::StretchBlt(dstDc, 0, 0, dstW, dstH, srcDc, srcX, srcY, srcW, srcH, SRCCOPY);
            ::GdiFlush();

            DWORD* dstPixels = reinterpret_cast<DWORD*>(dstRaw);
            const int count = dstW * dstH;
            for (int i = 0; i < count; ++i)
                dstPixels[i] |= 0xFF000000u;

            ::SelectObject(dstDc, oldDst);
            ::SelectObject(srcDc, oldSrc);
            ::DwmSetIconicThumbnail(hWnd, dstBmp, 0);
        }

        if (dstBmp) ::DeleteObject(dstBmp);
        if (dstDc) ::DeleteDC(dstDc);
        if (srcDc) ::DeleteDC(srcDc);
        ::DeleteObject(srcBmp);
    }

    static void HandleDwmLivePreviewBitmap(_In_ HWND hWnd)
    {
        RECT clientRc = {};
        if (!::GetClientRect(hWnd, &clientRc))
            return;
        const int cliW = clientRc.right - clientRc.left;
        const int cliH = clientRc.bottom - clientRc.top;
        if (cliW <= 0 || cliH <= 0)
            return;

        RECT winRc = {};
        RECT visLocal = {};
        DWORD* srcBits = nullptr;
        HBITMAP srcBmp = CaptureCleanWindowDib(hWnd, winRc, visLocal, srcBits);
        if (!srcBmp)
            return;

        POINT cliOrigin = { 0, 0 };
        ::ClientToScreen(hWnd, &cliOrigin);
        const int ox = cliOrigin.x - winRc.left;
        const int oy = cliOrigin.y - winRc.top;

        BITMAPINFO bmi = {};
        bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
        bmi.bmiHeader.biWidth = cliW;
        bmi.bmiHeader.biHeight = -cliH;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        HDC screenDc = ::GetDC(nullptr);
        HDC srcDc = screenDc ? ::CreateCompatibleDC(screenDc) : nullptr;
        HDC dstDc = screenDc ? ::CreateCompatibleDC(screenDc) : nullptr;
        void* dstRaw = nullptr;
        HBITMAP dstBmp = (screenDc && dstDc) ? ::CreateDIBSection(screenDc, &bmi, DIB_RGB_COLORS, &dstRaw, nullptr, 0) : nullptr;
        if (screenDc) ::ReleaseDC(nullptr, screenDc);

        if (srcDc && dstDc && dstBmp && dstRaw)
        {
            HGDIOBJ oldSrc = ::SelectObject(srcDc, srcBmp);
            HGDIOBJ oldDst = ::SelectObject(dstDc, dstBmp);
            ::BitBlt(dstDc, 0, 0, cliW, cliH, srcDc, ox, oy, SRCCOPY);
            ::GdiFlush();

            DWORD* dstPixels = reinterpret_cast<DWORD*>(dstRaw);
            const int count = cliW * cliH;
            for (int i = 0; i < count; ++i)
                dstPixels[i] |= 0xFF000000u;

            ::SelectObject(dstDc, oldDst);
            ::SelectObject(srcDc, oldSrc);
            ::DwmSetIconicLivePreviewBitmap(hWnd, dstBmp, nullptr, 0);
        }

        if (dstBmp) ::DeleteObject(dstBmp);
        if (dstDc) ::DeleteDC(dstDc);
        if (srcDc) ::DeleteDC(srcDc);
        ::DeleteObject(srcBmp);
    }

    static void TryOfferElevatedExtraction(_In_ HWND hMsgBox)
    {
        if (!hMsgBox || !::IsWindow(hMsgBox))
            return;
        if (::GetPropW(hMsgBox, K7_ELEVATE_CHECKED_PROP))
            return;
        ::SetPropW(hMsgBox, K7_ELEVATE_CHECKED_PROP, reinterpret_cast<HANDLE>(1));

        if (IsCurrentProcessElevated())
            return;
        if (::InterlockedCompareExchange(&g_InElevatePrompt, 1, 0) != 0)
            return;

        struct TextCtx { std::wstring Combined; };
        TextCtx ctx;
        ::EnumChildWindows(
            hMsgBox,
            [](_In_ HWND child, _In_ LPARAM lParam) -> BOOL
            {
                wchar_t cls[32] = {};
                if (0 != ::GetClassNameW(child, cls, MO_ARRAY_SIZE(cls)) &&
                    0 == ::_wcsicmp(cls, L"Static"))
                {
                    const int len = ::GetWindowTextLengthW(child);
                    if (len > 0 && len < 8192)
                    {
                        std::wstring buf(static_cast<size_t>(len) + 1, L'\0');
                        ::GetWindowTextW(child, &buf[0], len + 1);
                        buf.resize(static_cast<size_t>(len));
                        TextCtx* t = reinterpret_cast<TextCtx*>(lParam);
                        if (!t->Combined.empty())
                            t->Combined += L"\n";
                        t->Combined += buf;
                    }
                }
                return TRUE;
            },
            reinterpret_cast<LPARAM>(&ctx));

        const bool isAccessDenied =
            K7ContainsTextI(ctx.Combined.c_str(), L"Access is denied") &&
            (K7ContainsTextI(ctx.Combined.c_str(), L"Cannot create output directory") ||
             K7ContainsTextI(ctx.Combined.c_str(), L"Cannot open output file") ||
             K7ContainsTextI(ctx.Combined.c_str(), L"Program Files") ||
             K7ContainsTextI(ctx.Combined.c_str(), L"\\Windows\\"));

        if (!isAccessDenied)
        {
            ::InterlockedExchange(&g_InElevatePrompt, 0);
            return;
        }

        EnsureDialogAboveMain(hMsgBox);

        wchar_t exePathBuf[MAX_PATH] = {};
        ::GetModuleFileNameW(nullptr, exePathBuf, MO_ARRAY_SIZE(exePathBuf));
        std::wstring currentExe(exePathBuf);
        const size_t slashPos = currentExe.find_last_of(L"\\/");
        const std::wstring exeDir = (slashPos != std::wstring::npos) ? currentExe.substr(0, slashPos) : L"";
        const std::wstring guiExe = exeDir + L"\\NanaZip.Universal.Windows.exe";
        const bool isUniversalGui = K7ContainsTextI(currentExe.c_str(), L"NanaZip.Universal.Windows.exe");

        const std::wstring destDir = ExtractTargetDirFromErrorText(ctx.Combined);
        HWND hMain = FindMainFileManagerWindow();
        const std::wstring archivePath = ResolveArchivePathFromTitle(hMain);

        std::wstring launchExe;
        std::wstring launchArgs;
        std::wstring promptText;

        if (isUniversalGui)
        {
            launchExe = currentExe;
            launchArgs = GetCommandLineArgsOnly();
            promptText = L"Windows requires Administrator permission to write to this folder:\n\n" +
                (destDir.empty() ? L"(Protected system folder)" : destDir) +
                L"\n\nRetry this operation as Administrator (UAC)?";
        }
        else if (!archivePath.empty() && !destDir.empty() && ::GetFileAttributesW(guiExe.c_str()) != INVALID_FILE_ATTRIBUTES)
        {
            std::wstring safeDest = destDir;
            if (safeDest.size() == 3 && safeDest[1] == L':' && safeDest[2] == L'\\')
                safeDest += L".";
            launchExe = guiExe;
            launchArgs = L"x \"" + archivePath + L"\" -o\"" + safeDest + L"\"";
            promptText = L"Windows requires Administrator permission to extract into this protected folder:\n\n" +
                destDir +
                L"\n\nRetry extracting as Administrator (UAC)?";
        }
        else
        {
            launchExe = currentExe;
            launchArgs = archivePath.empty() ? L"" : (L"\"" + archivePath + L"\"");
            promptText = L"Windows requires Administrator permission to write to this protected folder:\n\n" +
                (destDir.empty() ? L"(Protected system folder)" : destDir) +
                L"\n\nReopen bzip as Administrator (UAC)?";
        }

        const int choice = ::MessageBoxW(
            hMsgBox,
            promptText.c_str(),
            L"bzip - Administrator Required",
            MB_YESNO | MB_ICONWARNING | MB_SETFOREGROUND);

        if (choice == IDYES)
        {
            SHELLEXECUTEINFOW sei = {};
            sei.cbSize = sizeof(sei);
            sei.hwnd = hMsgBox;
            sei.lpVerb = L"runas";
            sei.lpFile = launchExe.c_str();
            sei.lpParameters = launchArgs.empty() ? nullptr : launchArgs.c_str();
            sei.nShow = SW_SHOWNORMAL;

            if (::ShellExecuteExW(&sei))
            {
                HWND hOwner = ::GetWindow(hMsgBox, GW_OWNER);
                ::PostMessageW(hMsgBox, WM_COMMAND, MAKEWPARAM(IDOK, BN_CLICKED), 0);
                if (hOwner && hOwner != hMain && ::IsWindow(hOwner))
                {
                    wchar_t oCls[64] = {};
                    if (0 != ::GetClassNameW(hOwner, oCls, MO_ARRAY_SIZE(oCls)) &&
                        0 == std::wcscmp(oCls, L"#32770"))
                    {
                        ::PostMessageW(hOwner, WM_CLOSE, 0, 0);
                    }
                }
            }
        }

        ::InterlockedExchange(&g_InElevatePrompt, 0);
    }

    // ------------------------------------------------------------
    // Integrated Sun & Moon Pill Geometry inside Toolbar
    // ------------------------------------------------------------
    static bool GetToolbarToggleRect(_In_ HWND hWnd, _Out_ RECT& outRc)
    {
        RECT rc = {};
        if (!::GetClientRect(hWnd, &rc))
            return false;
        const int w = rc.right - rc.left;
        const int h = rc.bottom - rc.top;
        UINT dpi = ::GetDpiForWindow(hWnd);
        if (dpi == 0) dpi = USER_DEFAULT_SCREEN_DPI;
        auto S = [dpi](int px) -> int { return ::MulDiv(px, static_cast<int>(dpi), USER_DEFAULT_SCREEN_DPI); };

        const int pillW = S(68);
        const int pillH = S(28);
        const int rightMargin = S(12);
        if (w < pillW + rightMargin * 2 || h < pillH)
            return false;

        outRc.right = w - rightMargin;
        outRc.left = outRc.right - pillW;
        outRc.top = (h - pillH) / 2;
        if (outRc.top < S(3)) outRc.top = S(3);
        outRc.bottom = outRc.top + pillH;
        return true;
    }

    static void PaintAppleToolbar(_In_ HWND hWnd)
    {
        PAINTSTRUCT ps = {};
        HDC hdc = ::BeginPaint(hWnd, &ps);
        RECT clientRc = {};
        ::GetClientRect(hWnd, &clientRc);
        const int w = clientRc.right - clientRc.left;
        const int h = clientRc.bottom - clientRc.top;

        if (w > 0 && h > 0)
        {
            K7Canvas canvas(hdc, w, h);
            if (canvas.IsValid())
            {
                const bool isDark = IsCurrentDarkMode();
                UINT dpi = ::GetDpiForWindow(hWnd);
                if (dpi == 0) dpi = USER_DEFAULT_SCREEN_DPI;
                auto S = [dpi](int px) -> int { return ::MulDiv(px, static_cast<int>(dpi), USER_DEFAULT_SCREEN_DPI); };

                const COLORREF surfCol = isDark ? g_DarkSurfaceColor : g_LightSurfaceColor;
                const COLORREF textCol = isDark ? g_DarkTextColor : g_LightTextColor;
                const COLORREF mutedCol = isDark ? g_DarkMutedTextColor : g_LightMutedTextColor;
                const COLORREF disCol = isDark ? g_DarkDisabledColor : g_LightDisabledColor;
                const COLORREF borderCol = isDark ? g_DarkBorderColor : g_LightBorderColor;
                const COLORREF hotCol = isDark ? g_DarkMenuHotColor : g_LightMenuHotColor;
                const COLORREF pressCol = isDark ? g_DarkBtnPressedColor : g_LightBtnPressedColor;
                const COLORREF accentCol = isDark ? g_DarkAccentColor : g_LightAccentColor;
                const COLORREF greenCol = isDark ? g_DarkGreenColor : g_LightGreenColor;
                const COLORREF redCol = isDark ? g_DarkRedColor : g_LightRedColor;

                canvas.Clear(surfCol);
                canvas.FillRoundRect(0.0f, static_cast<float>(h - 1), static_cast<float>(w), static_cast<float>(h), 0.0f, borderCol);

                RECT toggleRc = {};
                const bool hasToggle = GetToolbarToggleRect(hWnd, toggleRc);

                POINT cursorPt = { -9999, -9999 };
                if (::GetCursorPos(&cursorPt))
                    ::ScreenToClient(hWnd, &cursorPt);

                const bool cursorOnToggle = hasToggle && ::PtInRect(&toggleRc, cursorPt);
                const int hotIndex = cursorOnToggle ? -1 : static_cast<int>(::SendMessageW(hWnd, TB_GETHOTITEM, 0, 0));
                const int btnCount = static_cast<int>(::SendMessageW(hWnd, TB_BUTTONCOUNT, 0, 0));

                HFONT font = ::CreateFontW(
                    -S(12), 0, 0, 0, FW_SEMIBOLD, FALSE, FALSE, FALSE,
                    DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
                    CLEARTYPE_QUALITY, DEFAULT_PITCH | FF_SWISS, L"Segoe UI");
                HFONT oldFont = reinterpret_cast<HFONT>(::SelectObject(canvas.MemDc, font));
                ::SetBkMode(canvas.MemDc, TRANSPARENT);

                const float iconSize = static_cast<float>(S(16));
                const float gap = static_cast<float>(S(5));
                const int padSide = S(11);
                const UINT sizedDpi = static_cast<UINT>(reinterpret_cast<ULONG_PTR>(::GetPropW(hWnd, L"K7TbSizedDpi")));

                for (int i = 0; i < btnCount; ++i)
                {
                    TBBUTTON tbb = {};
                    if (!::SendMessageW(hWnd, TB_GETBUTTON, static_cast<WPARAM>(i), reinterpret_cast<LPARAM>(&tbb)))
                        continue;
                    if (tbb.fsState & TBSTATE_HIDDEN)
                        continue;

                    wchar_t labelBuf[128] = {};
                    const LRESULT textLen = ::SendMessageW(hWnd, TB_GETBUTTONTEXTW, static_cast<WPARAM>(tbb.idCommand), 0);
                    if (textLen > 0 && textLen < 120 &&
                        ::SendMessageW(hWnd, TB_GETBUTTONTEXTW, static_cast<WPARAM>(tbb.idCommand), reinterpret_cast<LPARAM>(labelBuf)) > 0 &&
                        labelBuf[0] != L'\0')
                    {
                        SIZE txtSz = {};
                        ::GetTextExtentPoint32W(canvas.MemDc, labelBuf, static_cast<int>(std::wcslen(labelBuf)), &txtSz);
                        const int neededW = padSide + static_cast<int>(iconSize + 0.5f) + static_cast<int>(gap + 0.5f) + txtSz.cx + padSide;
                        RECT curRc = {};
                        const bool hasRc = (::SendMessageW(hWnd, TB_GETITEMRECT, static_cast<WPARAM>(i), reinterpret_cast<LPARAM>(&curRc)) != FALSE);
                        const int curW = hasRc ? (curRc.right - curRc.left) : 0;

                        if (sizedDpi != dpi || (tbb.fsStyle & BTNS_AUTOSIZE) != 0 || curW < neededW)
                        {
                            TBBUTTONINFOW tbbi = {};
                            tbbi.cbSize = sizeof(tbbi);
                            tbbi.dwMask = TBIF_BYINDEX | TBIF_SIZE | TBIF_STYLE;
                            tbbi.fsStyle = static_cast<BYTE>(tbb.fsStyle & ~BTNS_AUTOSIZE);
                            tbbi.cx = static_cast<WORD>(neededW);
                            ::SendMessageW(hWnd, TB_SETBUTTONINFOW, static_cast<WPARAM>(i), reinterpret_cast<LPARAM>(&tbbi));
                        }
                    }
                }
                if (sizedDpi != dpi)
                    ::SetPropW(hWnd, L"K7TbSizedDpi", reinterpret_cast<HANDLE>(static_cast<ULONG_PTR>(dpi)));

                int prevGroup = 0;
                int prevRight = 0;

                for (int i = 0; i < btnCount; ++i)
                {
                    TBBUTTON tbb = {};
                    if (!::SendMessageW(hWnd, TB_GETBUTTON, static_cast<WPARAM>(i), reinterpret_cast<LPARAM>(&tbb)))
                        continue;
                    if (tbb.fsState & TBSTATE_HIDDEN)
                        continue;

                    RECT brc = {};
                    if (!::SendMessageW(hWnd, TB_GETITEMRECT, static_cast<WPARAM>(i), reinterpret_cast<LPARAM>(&brc)))
                        continue;

                    // Keep space on the right reserved for the Sun/Moon toggle pill
                    if (hasToggle && brc.left >= toggleRc.left - S(8))
                        continue;

                    const int iconId = static_cast<int>(tbb.dwData);
                    const int curGroup = (iconId >= 1 && iconId <= 3) ? 1 : ((iconId >= 8) ? 3 : 2);
                    if (prevGroup > 0 && curGroup != prevGroup && brc.left >= prevRight)
                    {
                        const float divX = static_cast<float>(prevRight + brc.left) * 0.5f;
                        canvas.FillRoundRect(divX - 0.5f, static_cast<float>(brc.top + S(9)), divX + 0.5f, static_cast<float>(brc.bottom - S(9)), 0.0f, borderCol);
                    }
                    prevGroup = curGroup;
                    prevRight = brc.right;

                    const bool enabled = (tbb.fsState & TBSTATE_ENABLED) != 0;
                    const bool pressed = enabled && !cursorOnToggle && ((tbb.fsState & TBSTATE_PRESSED) != 0);
                    const bool hovered = enabled && !cursorOnToggle && ((i == hotIndex) || ::PtInRect(&brc, cursorPt));

                    const float bx0 = static_cast<float>(brc.left + S(2));
                    const float by0 = static_cast<float>(brc.top + S(4));
                    const float bx1 = static_cast<float>(brc.right - S(2));
                    const float by1 = static_cast<float>(brc.bottom - S(4));
                    const float pillR = static_cast<float>(S(8));

                    if (pressed)
                        canvas.FillRoundRect(bx0, by0, bx1, by1, pillR, pressCol);
                    else if (hovered)
                        canvas.FillRoundRect(bx0, by0, bx1, by1, pillR, hotCol);

                    COLORREF iconCol = textCol;
                    if (!enabled)
                        iconCol = disCol;
                    else if (iconId == 1 || iconId == 2)
                        iconCol = accentCol;
                    else if (iconId == 3)
                        iconCol = greenCol;
                    else if (iconId == 6)
                        iconCol = hovered ? redCol : (isDark ? RGB(235, 110, 102) : RGB(215, 65, 58));
                    else if (iconId == 7)
                        iconCol = hovered ? textCol : mutedCol;

                    wchar_t labelBuf[128] = {};
                    const LRESULT textLen = ::SendMessageW(hWnd, TB_GETBUTTONTEXTW, static_cast<WPARAM>(tbb.idCommand), 0);
                    bool hasText = false;
                    if (textLen > 0 && textLen < 120)
                    {
                        if (::SendMessageW(hWnd, TB_GETBUTTONTEXTW, static_cast<WPARAM>(tbb.idCommand), reinterpret_cast<LPARAM>(labelBuf)) > 0)
                            hasText = (labelBuf[0] != L'\0');
                    }

                    const float cy = (by0 + by1) * 0.5f;

                    if (hasText)
                    {
                        SIZE txtSz = {};
                        ::GetTextExtentPoint32W(canvas.MemDc, labelBuf, static_cast<int>(std::wcslen(labelBuf)), &txtSz);
                        const float contentW = iconSize + gap + static_cast<float>(txtSz.cx);
                        const float startX = K7MaxF(bx0 + static_cast<float>(S(4)), (bx0 + bx1 - contentW) * 0.5f);
                        const float iconCx = startX + iconSize * 0.5f;

                        canvas.DrawAppleToolbarIcon(iconId, iconCx, cy, iconSize, iconCol);

                        ::GdiFlush();
                        RECT trc = {
                            static_cast<LONG>(startX + iconSize + gap),
                            static_cast<LONG>(by0),
                            static_cast<LONG>(bx1 - S(2)),
                            static_cast<LONG>(by1)
                        };
                        ::SetTextColor(canvas.MemDc, enabled ? textCol : disCol);
                        ::DrawTextW(canvas.MemDc, labelBuf, -1, &trc, DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
                    }
                    else
                    {
                        const float iconCx = (bx0 + bx1) * 0.5f;
                        canvas.DrawAppleToolbarIcon(iconId, iconCx, cy, iconSize, iconCol);
                    }
                }

                // Draw Integrated Apple Sun/Moon Theme Toggle directly on the right side
                if (hasToggle)
                {
                    // Clean backdrop strip behind toggle so no button edge ever bleeds through
                    canvas.FillRoundRect(
                        static_cast<float>(toggleRc.left - S(8)), 0.0f,
                        static_cast<float>(w), static_cast<float>(h - 1),
                        0.0f, surfCol);

                    const bool hovered = (::GetPropW(hWnd, K7_TB_TOGGLE_HOVER_PROP) != nullptr) || cursorOnToggle;
                    const COLORREF trackFill = isDark
                        ? (hovered ? RGB(54, 54, 60) : RGB(44, 44, 48))
                        : (hovered ? RGB(222, 222, 230) : RGB(231, 231, 237));
                    const COLORREF trackBorder = isDark ? RGB(70, 70, 76) : RGB(212, 212, 220);

                    const float tx0 = static_cast<float>(toggleRc.left) + 0.5f;
                    const float ty0 = static_cast<float>(toggleRc.top) + 0.5f;
                    const float tx1 = static_cast<float>(toggleRc.right) - 0.5f;
                    const float ty1 = static_cast<float>(toggleRc.bottom) - 0.5f;
                    const float fh = ty1 - ty0;

                    canvas.FillRoundRect(tx0, ty0, tx1, ty1, fh * 0.5f, trackFill);
                    canvas.StrokeRoundRect(tx0, ty0, tx1, ty1, fh * 0.5f, 1.0f, trackBorder);

                    const float pad = static_cast<float>(S(3));
                    const float thumbR = (fh * 0.5f) - pad;
                    const float sunCx = tx0 + pad + thumbR + static_cast<float>(S(1));
                    const float moonCx = tx1 - pad - thumbR - static_cast<float>(S(1));
                    const float tcy = (ty0 + ty1) * 0.5f;

                    const float activeCx = isDark ? moonCx : sunCx;
                    const COLORREF thumbFill = isDark ? RGB(74, 74, 80) : RGB(255, 255, 255);
                    const COLORREF thumbBorder = isDark ? RGB(98, 98, 106) : RGB(214, 214, 222);
                    canvas.FillCircle(activeCx, tcy, thumbR, thumbFill);
                    canvas.StrokeCircle(activeCx, tcy, thumbR, 1.0f, thumbBorder);

                    const float iconR = thumbR * 0.58f;
                    const COLORREF sunCol = !isDark ? RGB(245, 158, 11) : RGB(142, 142, 147);
                    const COLORREF moonCol = isDark ? RGB(10, 132, 255) : RGB(120, 120, 128);
                    canvas.DrawSunSymbol(sunCx, tcy, iconR, sunCol);
                    canvas.DrawMoonSymbol(moonCx, tcy, iconR * 0.92f, moonCol);
                }

                ::SelectObject(canvas.MemDc, oldFont);
                ::DeleteObject(font);
                ::GdiFlush();
                ::BitBlt(hdc, 0, 0, w, h, canvas.MemDc, 0, 0, SRCCOPY);
            }
        }

        ::EndPaint(hWnd, &ps);
    }

    static bool IsModernizedWindow(_In_ HWND WindowHandle);
    LRESULT CALLBACK WindowSubclassCallback(
        _In_ HWND hWnd,
        _In_ UINT uMsg,
        _In_ WPARAM wParam,
        _In_ LPARAM lParam,
        _In_ UINT_PTR uIdSubclass,
        _In_ DWORD_PTR dwRefData);

    // Idempotent subclassing: never remove/re-add over 7-Zip's raw GWLP_WNDPROC subclasses
    static void EnsureWindowSubclassed(_In_ HWND hWnd)
    {
        if (!hWnd || !::IsWindow(hWnd))
            return;
        if (IsSystemShellDialogWindow(hWnd))
        {
            ProtectShellDialogTree(hWnd);
            return;
        }
        if (::IsModernizedWindow(hWnd))
            return;
        DWORD_PTR refData = 0;
        if (::GetWindowSubclass(hWnd, ::WindowSubclassCallback, 0, &refData) == FALSE)
        {
            ::SetWindowSubclass(hWnd, ::WindowSubclassCallback, 0, 0);
        }
    }

    static void EnsureAncestorChainSubclassed(_In_ HWND hWnd)
    {
        for (HWND p = ::GetParent(hWnd); p && (::GetWindowLongW(p, GWL_STYLE) & WS_CHILD); p = ::GetParent(p))
            EnsureWindowSubclassed(p);
    }

    static HWND FindComboChildEdit(_In_ HWND hCombo)
    {
        HWND hEdit = ::FindWindowExW(hCombo, nullptr, WC_EDITW, nullptr);
        if (hEdit)
            return hEdit;
        COMBOBOXINFO cbi = {};
        cbi.cbSize = sizeof(cbi);
        if (::GetComboBoxInfo(hCombo, &cbi) && cbi.hwndItem && cbi.hwndItem != hCombo)
            return cbi.hwndItem;
        return nullptr;
    }

    static void PaintDarkComboBox(_In_ HWND hWnd)
    {
        PAINTSTRUCT ps = {};
        HDC hdc = ::BeginPaint(hWnd, &ps);
        RECT clientRc = {};
        if (!::GetClientRect(hWnd, &clientRc))
        {
            ::EndPaint(hWnd, &ps);
            return;
        }

        const int w = clientRc.right - clientRc.left;
        const int h = clientRc.bottom - clientRc.top;
        if (w <= 0 || h <= 0)
        {
            ::EndPaint(hWnd, &ps);
            return;
        }

        UINT dpi = ::GetDpiForWindow(hWnd);
        if (dpi == 0) dpi = USER_DEFAULT_SCREEN_DPI;
        auto S = [dpi](int px) -> int { return ::MulDiv(px, static_cast<int>(dpi), USER_DEFAULT_SCREEN_DPI); };

        COMBOBOXINFO cbi = {};
        cbi.cbSize = sizeof(cbi);
        const bool hasCbi = (::GetComboBoxInfo(hWnd, &cbi) != FALSE);

        HWND hEdit = FindComboChildEdit(hWnd);
        if (hEdit && ::IsWindowVisible(hEdit))
        {
            RECT editRc = {};
            if (::GetWindowRect(hEdit, &editRc))
            {
                ::MapWindowPoints(nullptr, hWnd, reinterpret_cast<LPPOINT>(&editRc), 2);
                ::ExcludeClipRect(hdc, editRc.left, editRc.top, editRc.right, editRc.bottom);
            }
        }

        const bool enabled = (::IsWindowEnabled(hWnd) != FALSE);
        const HWND focusWnd = ::GetFocus();
        const bool focused = (focusWnd == hWnd) || (hEdit && focusWnd == hEdit);

        POINT cursorPt = { -9999, -9999 };
        bool hovered = false;
        if (::GetCursorPos(&cursorPt) && ::ScreenToClient(hWnd, &cursorPt))
            hovered = (::PtInRect(&clientRc, cursorPt) != FALSE);

        const bool isDropDownList = (hEdit == nullptr);
        const COLORREF bgCol = (isDropDownList && hovered && enabled) ? g_DarkMenuHotColor : g_DarkContentColor;
        HBRUSH bgBr = ::CreateSolidBrush(bgCol);
        ::FillRect(hdc, &clientRc, bgBr);
        ::DeleteObject(bgBr);

        RECT btnRc = {};
        bool hasBtn = false;
        if (hasCbi && cbi.rcButton.right > cbi.rcButton.left && cbi.rcButton.bottom > cbi.rcButton.top)
        {
            btnRc = cbi.rcButton;
            if (btnRc.top < 1) btnRc.top = 1;
            if (btnRc.bottom > h - 1) btnRc.bottom = h - 1;
            if (btnRc.right > w - 1) btnRc.right = w - 1;
            hasBtn = (btnRc.right > btnRc.left && btnRc.bottom > btnRc.top);
        }

        if (isDropDownList)
        {
            const LONG_PTR style = ::GetWindowLongPtrW(hWnd, GWL_STYLE);
            const bool hasStrings = ((style & (CBS_OWNERDRAWFIXED | CBS_OWNERDRAWVARIABLE)) == 0) || ((style & CBS_HASSTRINGS) != 0);
            if (hasStrings)
            {
                const LRESULT sel = ::SendMessageW(hWnd, CB_GETCURSEL, 0, 0);
                if (sel != CB_ERR)
                {
                    const LRESULT txtLen = ::SendMessageW(hWnd, CB_GETLBTEXTLEN, static_cast<WPARAM>(sel), 0);
                    if (txtLen > 0 && txtLen < 4096)
                    {
                        std::wstring txt(static_cast<size_t>(txtLen) + 1, L'\0');
                        if (::SendMessageW(hWnd, CB_GETLBTEXT, static_cast<WPARAM>(sel), reinterpret_cast<LPARAM>(&txt[0])) != CB_ERR)
                        {
                            txt.resize(static_cast<size_t>(txtLen));
                            HFONT hFont = reinterpret_cast<HFONT>(::SendMessageW(hWnd, WM_GETFONT, 0, 0));
                            HFONT oldFont = hFont ? reinterpret_cast<HFONT>(::SelectObject(hdc, hFont)) : nullptr;
                            ::SetBkMode(hdc, TRANSPARENT);
                            ::SetTextColor(hdc, enabled ? g_DarkTextColor : g_DarkDisabledColor);
                            RECT txtRc = { S(7), 0, (hasBtn ? btnRc.left : w) - S(4), h };
                            ::DrawTextW(hdc, txt.c_str(), static_cast<int>(txt.size()), &txtRc,
                                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX);
                            if (oldFont)
                                ::SelectObject(hdc, oldFont);
                        }
                    }
                }
            }
        }

        if (hasBtn)
        {
            const bool btnPressed = (cbi.stateButton & 0x00000008) != 0;
            const bool btnHovered = hovered && (::PtInRect(&btnRc, cursorPt) != FALSE);
            COLORREF btnBg = bgCol;
            if (enabled)
            {
                if (btnPressed) btnBg = g_DarkBtnPressedColor;
                else if (btnHovered) btnBg = g_DarkMenuHotColor;
            }
            HBRUSH btnBr = ::CreateSolidBrush(btnBg);
            ::FillRect(hdc, &btnRc, btnBr);
            ::DeleteObject(btnBr);

            const int cx = (btnRc.left + btnRc.right) / 2;
            const int cy = (btnRc.top + btnRc.bottom) / 2;
            const int half = S(3);
            const int penW = (dpi >= 144) ? 2 : 1;
            HPEN pen = ::CreatePen(PS_SOLID, penW, enabled ? g_DarkTextColor : g_DarkDisabledColor);
            HPEN oldPen = reinterpret_cast<HPEN>(::SelectObject(hdc, pen));
            ::MoveToEx(hdc, cx - half, cy - (half / 2), nullptr);
            ::LineTo(hdc, cx, cy + (half - half / 2));
            ::LineTo(hdc, cx + half + 1, cy - (half / 2) - 1);
            ::SelectObject(hdc, oldPen);
            ::DeleteObject(pen);
        }

        COLORREF borderCol = g_DarkBorderColor;
        if (!enabled) borderCol = RGB(46, 46, 50);
        else if (focused) borderCol = g_DarkAccentColor;
        else if (hovered) borderCol = RGB(96, 96, 104);

        HBRUSH bdBr = ::CreateSolidBrush(borderCol);
        ::FrameRect(hdc, &clientRc, bdBr);
        ::DeleteObject(bdBr);

        ::EndPaint(hWnd, &ps);
    }

    static void PaintDarkEditBorder(_In_ HWND hWnd)
    {
        const LONG_PTR style = ::GetWindowLongPtrW(hWnd, GWL_STYLE);
        const LONG_PTR exStyle = ::GetWindowLongPtrW(hWnd, GWL_EXSTYLE);
        if ((style & WS_BORDER) == 0 && (exStyle & WS_EX_CLIENTEDGE) == 0)
            return;

        RECT wrc = {};
        if (!::GetWindowRect(hWnd, &wrc))
            return;
        const int w = wrc.right - wrc.left;
        const int h = wrc.bottom - wrc.top;
        if (w <= 2 || h <= 2)
            return;

        HDC hdc = ::GetWindowDC(hWnd);
        if (!hdc)
            return;

        RECT outer = { 0, 0, w, h };
        const bool focused = (::GetFocus() == hWnd);
        HBRUSH borderBr = ::CreateSolidBrush(focused ? g_DarkAccentColor : g_DarkBorderColor);
        ::FrameRect(hdc, &outer, borderBr);
        ::DeleteObject(borderBr);

        if ((exStyle & WS_EX_CLIENTEDGE) != 0 && w > 4 && h > 4)
        {
            RECT inner = { 1, 1, w - 1, h - 1 };
            ::FrameRect(hdc, &inner, GetContentBrush(true));
        }

        ::ReleaseDC(hWnd, hdc);
    }

    static void RefreshWindowTheme(_In_ HWND WindowHandle)
    {
        if (IsSystemShellDialogWindow(WindowHandle))
        {
            ProtectShellDialogTree(WindowHandle);
            return;
        }
        EnsureWindowSubclassed(WindowHandle);
        const bool isDark = IsCurrentDarkMode();
        wchar_t ClassName[256] = {};
        if (0 != ::GetClassNameW(WindowHandle, ClassName, MO_ARRAY_SIZE(ClassName)))
        {
            if (0 == std::wcscmp(ClassName, WC_BUTTONW))
            {
                ::MileAllowDarkModeForWindow(WindowHandle, isDark ? TRUE : FALSE);
                ::SetWindowTheme(WindowHandle, L"Explorer", nullptr);
                ::SendMessageW(WindowHandle, WM_THEMECHANGED, 0, 0);
            }
            else if ((0 == std::wcscmp(ClassName, WC_COMBOBOXEXW)) ||
                     (0 == std::wcscmp(ClassName, WC_COMBOBOXW)) ||
                     (0 == std::wcscmp(ClassName, WC_EDITW)))
            {
                const bool isComboEx = (0 == std::wcscmp(ClassName, WC_COMBOBOXEXW));
                const bool isCombo = (0 == std::wcscmp(ClassName, WC_COMBOBOXW));

                EnsureAncestorChainSubclassed(WindowHandle);

                if (isCombo || isComboEx)
                {
                    const LONG_PTR st = ::GetWindowLongPtrW(WindowHandle, GWL_STYLE);
                    if ((st & WS_CLIPCHILDREN) == 0)
                        ::SetWindowLongPtrW(WindowHandle, GWL_STYLE, st | WS_CLIPCHILDREN);
                }

                ::MileAllowDarkModeForWindow(WindowHandle, isDark ? TRUE : FALSE);
                if (isDark)
                    ::SetWindowTheme(WindowHandle, L"", L"");
                else
                    ::SetWindowTheme(WindowHandle, isComboEx ? nullptr : L"CFD", nullptr);

                if (isComboEx)
                {
                    HWND hChildCombo = ::FindWindowExW(WindowHandle, nullptr, WC_COMBOBOXW, nullptr);
                    if (hChildCombo)
                    {
                        EnsureWindowSubclassed(hChildCombo);
                        EnsureAncestorChainSubclassed(hChildCombo);
                        HWND hChildEdit = FindComboChildEdit(hChildCombo);
                        if (hChildEdit)
                        {
                            EnsureWindowSubclassed(hChildEdit);
                            EnsureAncestorChainSubclassed(hChildEdit);
                            if (isDark)
                                ::SetWindowTheme(hChildEdit, L"", L"");
                        }
                    }
                }
                else if (isCombo)
                {
                    COMBOBOXINFO cbi = {};
                    cbi.cbSize = sizeof(cbi);
                    if (::GetComboBoxInfo(WindowHandle, &cbi) && cbi.hwndList)
                    {
                        // Skipped MileAllowDarkModeForWindow on ComboLBox (fixes invisible selection on newer Windows 11 builds)
                        ::SetWindowTheme(cbi.hwndList, isDark ? L"DarkMode_Explorer" : L"Explorer", nullptr);
                    }
                }

                ::SendMessageW(WindowHandle, WM_THEMECHANGED, 0, 0);
                ::RedrawWindow(WindowHandle, nullptr, nullptr, RDW_INVALIDATE | RDW_ERASE | RDW_FRAME | RDW_ALLCHILDREN | RDW_UPDATENOW);
            }
            else if (0 == std::wcscmp(ClassName, WC_HEADERW))
            {
                ::MileAllowDarkModeForWindow(WindowHandle, isDark ? TRUE : FALSE);
                ::SetWindowTheme(WindowHandle, L"ItemsView", nullptr);
                ::SendMessageW(WindowHandle, WM_THEMECHANGED, 0, 0);
            }
            else if (0 == std::wcscmp(ClassName, WC_LISTVIEWW))
            {
                const LONG_PTR exStyle = ::GetWindowLongPtrW(WindowHandle, GWL_EXSTYLE);
                if (exStyle & WS_EX_CLIENTEDGE)
                {
                    ::SetWindowLongPtrW(WindowHandle, GWL_EXSTYLE, exStyle & ~WS_EX_CLIENTEDGE);
                    ::SetWindowPos(WindowHandle, nullptr, 0, 0, 0, 0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
                }

                ListView_SetExtendedListViewStyleEx(
                    WindowHandle,
                    LVS_EX_DOUBLEBUFFER | LVS_EX_FULLROWSELECT,
                    LVS_EX_DOUBLEBUFFER | LVS_EX_FULLROWSELECT);

                ::MileAllowDarkModeForWindow(WindowHandle, isDark ? TRUE : FALSE);
                ::SetWindowTheme(WindowHandle, isDark ? L"ItemsView" : L"Explorer", nullptr);

                const COLORREF bg = isDark ? g_DarkContentColor : g_LightContentColor;
                const COLORREF fg = isDark ? g_DarkTextColor : g_LightTextColor;
                ListView_SetTextBkColor(WindowHandle, bg);
                ListView_SetBkColor(WindowHandle, bg);
                ListView_SetTextColor(WindowHandle, fg);

                HWND hHeader = ListView_GetHeader(WindowHandle);
                if (hHeader)
                {
                    ::MileAllowDarkModeForWindow(hHeader, isDark ? TRUE : FALSE);
                    ::SetWindowTheme(hHeader, L"ItemsView", nullptr);
                }
                ::SendMessageW(WindowHandle, WM_THEMECHANGED, 0, 0);
            }
            else if (0 == std::wcscmp(ClassName, STATUSCLASSNAMEW) || 0 == std::wcscmp(ClassName, WC_TABCONTROLW))
            {
                ::SetWindowLongW(WindowHandle, GWL_EXSTYLE, ::GetWindowLongW(WindowHandle, GWL_EXSTYLE) | WS_EX_COMPOSITED);
                ::SendMessageW(WindowHandle, WM_THEMECHANGED, 0, 0);
            }
            else
            {
                if (0 == std::wcscmp(ClassName, TOOLBARCLASSNAMEW))
                {
                    ::SetWindowLongW(WindowHandle, GWL_STYLE, ::GetWindowLongW(WindowHandle, GWL_STYLE) | CCS_NODIVIDER | TBSTYLE_FLAT);
                    ::SetWindowLongW(WindowHandle, GWL_EXSTYLE, ::GetWindowLongW(WindowHandle, GWL_EXSTYLE) | WS_EX_COMPOSITED);
                }
                ::MileAllowDarkModeForWindow(WindowHandle, isDark ? TRUE : FALSE);
                ::SendMessageW(WindowHandle, WM_THEMECHANGED, 0, 0);
            }

            ::InvalidateRect(WindowHandle, nullptr, TRUE);
        }
    }

    static void ApplyThemeToTopLevelTree(_In_ HWND hWnd)
    {
        if (IsSystemShellDialogWindow(hWnd))
        {
            ProtectShellDialogTree(hWnd);
            return;
        }
        const bool isDark = IsCurrentDarkMode();
        ApplyDwmAppleChrome(hWnd, isDark);
        RefreshWindowTheme(hWnd);

        ::EnumChildWindows(
            hWnd,
            [](_In_ HWND childWnd, _In_ LPARAM) -> BOOL
            {
                RefreshWindowTheme(childWnd);
                return TRUE;
            },
            0);

        ::SetWindowPos(
            hWnd, nullptr, 0, 0, 0, 0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
        ::RedrawWindow(
            hWnd, nullptr, nullptr,
            RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME | RDW_UPDATENOW);
    }

    LRESULT CALLBACK WindowSubclassCallback(
        _In_ HWND hWnd,
        _In_ UINT uMsg,
        _In_ WPARAM wParam,
        _In_ LPARAM lParam,
        _In_ UINT_PTR uIdSubclass,
        _In_ DWORD_PTR dwRefData)
    {
        if (IsSystemShellDialogWindow(hWnd))
        {
            if (uMsg != WM_NCDESTROY)
                ProtectShellDialogTree(hWnd);
            ScopedBypassDarkDetours guard;
            return ::DefSubclassProc(hWnd, uMsg, wParam, lParam);
        }
        UNREFERENCED_PARAMETER(uIdSubclass);
        UNREFERENCED_PARAMETER(dwRefData);

        const bool isDark = IsCurrentDarkMode();

        // Intercept Dark Mode ComboBox / ComboBoxEx32 / Edit
        if (isDark &&
            (uMsg == WM_PAINT || uMsg == WM_ERASEBKGND || uMsg == WM_NCPAINT ||
             uMsg == WM_MOUSEMOVE || uMsg == WM_MOUSELEAVE ||
             uMsg == WM_SETFOCUS || uMsg == WM_KILLFOCUS || uMsg == WM_NCDESTROY ||
             uMsg == CBEM_SETITEMW || uMsg == CBEM_SETITEMA || uMsg == WM_SETTEXT))
        {
            wchar_t cls[64] = {};
            if (0 != ::GetClassNameW(hWnd, cls, MO_ARRAY_SIZE(cls)))
            {
                if (0 == std::wcscmp(cls, WC_COMBOBOXW))
                {
                    if (uMsg == WM_ERASEBKGND)
                        return TRUE;
                    if (uMsg == WM_PAINT)
                    {
                        PaintDarkComboBox(hWnd);
                        return 0;
                    }
                    if (uMsg == WM_MOUSEMOVE)
                    {
                        if (!::GetPropW(hWnd, K7_CB_TRACK_PROP))
                        {
                            TRACKMOUSEEVENT tme = { sizeof(tme), TME_LEAVE, hWnd, 0 };
                            ::TrackMouseEvent(&tme);
                            ::SetPropW(hWnd, K7_CB_TRACK_PROP, reinterpret_cast<HANDLE>(1));
                        }
                        LRESULT r = ::DefSubclassProc(hWnd, uMsg, wParam, lParam);
                        ::InvalidateRect(hWnd, nullptr, FALSE);
                        return r;
                    }
                    if (uMsg == WM_MOUSELEAVE)
                    {
                        ::RemovePropW(hWnd, K7_CB_TRACK_PROP);
                        LRESULT r = ::DefSubclassProc(hWnd, uMsg, wParam, lParam);
                        ::InvalidateRect(hWnd, nullptr, FALSE);
                        return r;
                    }
                    if (uMsg == WM_SETFOCUS || uMsg == WM_KILLFOCUS)
                    {
                        LRESULT r = ::DefSubclassProc(hWnd, uMsg, wParam, lParam);
                        ::InvalidateRect(hWnd, nullptr, FALSE);
                        return r;
                    }
                    if (uMsg == WM_NCDESTROY)
                    {
                        ::RemovePropW(hWnd, K7_CB_TRACK_PROP);
                    }
                }
                else if (0 == std::wcscmp(cls, WC_COMBOBOXEXW))
                {
                    if (uMsg == WM_ERASEBKGND)
                    {
                        RECT rc = {};
                        if (::GetClientRect(hWnd, &rc))
                            ::FillRect(reinterpret_cast<HDC>(wParam), &rc, GetContentBrush(true));
                        return TRUE;
                    }
                    if (uMsg == CBEM_SETITEMW || uMsg == CBEM_SETITEMA || uMsg == WM_SETTEXT)
                    {
                        LRESULT r = ::DefSubclassProc(hWnd, uMsg, wParam, lParam);
                        HWND hChildCombo = ::FindWindowExW(hWnd, nullptr, WC_COMBOBOXW, nullptr);
                        if (hChildCombo)
                        {
                            HWND hChildEdit = FindComboChildEdit(hChildCombo);
                            if (hChildEdit)
                                ::RedrawWindow(hChildEdit, nullptr, nullptr, RDW_INVALIDATE | RDW_ERASE | RDW_UPDATENOW);
                        }
                        return r;
                    }
                }
                else if (0 == std::wcscmp(cls, WC_EDITW))
                {
                    if (uMsg == WM_ERASEBKGND)
                    {
                        RECT rc = {};
                        if (::GetClientRect(hWnd, &rc))
                            ::FillRect(reinterpret_cast<HDC>(wParam), &rc, GetContentBrush(true));
                        return TRUE;
                    }
                    if (uMsg == WM_NCPAINT)
                    {
                        LRESULT r = ::DefSubclassProc(hWnd, uMsg, wParam, lParam);
                        PaintDarkEditBorder(hWnd);
                        return r;
                    }
                    if (uMsg == WM_SETFOCUS || uMsg == WM_KILLFOCUS)
                    {
                        LRESULT r = ::DefSubclassProc(hWnd, uMsg, wParam, lParam);
                        PaintDarkEditBorder(hWnd);
                        ::InvalidateRect(hWnd, nullptr, TRUE);
                        HWND parent = ::GetParent(hWnd);
                        if (parent)
                        {
                            wchar_t pCls[64] = {};
                            if (0 != ::GetClassNameW(parent, pCls, MO_ARRAY_SIZE(pCls)) &&
                                0 == std::wcscmp(pCls, WC_COMBOBOXW))
                            {
                                ::InvalidateRect(parent, nullptr, FALSE);
                            }
                        }
                        return r;
                    }
                }
            }
        }

        // Intercept Apple Vector Toolbar + Integrated Sun/Moon Toggle
        if (uMsg == WM_PAINT || uMsg == WM_ERASEBKGND || uMsg == WM_MOUSEMOVE ||
            uMsg == WM_MOUSELEAVE || uMsg == WM_LBUTTONDOWN || uMsg == WM_LBUTTONDBLCLK ||
            uMsg == WM_LBUTTONUP || uMsg == WM_SETCURSOR || uMsg == WM_SIZE || uMsg == WM_NCDESTROY)
        {
            wchar_t cls[64] = {};
            if (0 != ::GetClassNameW(hWnd, cls, MO_ARRAY_SIZE(cls)) && 0 == std::wcscmp(cls, TOOLBARCLASSNAMEW))
            {
                if (uMsg == WM_ERASEBKGND)
                    return TRUE;
                if (uMsg == WM_PAINT)
                {
                    PaintAppleToolbar(hWnd);
                    return 0;
                }
                if (uMsg == WM_LBUTTONDOWN || uMsg == WM_LBUTTONDBLCLK)
                {
                    POINT pt = { static_cast<short>(LOWORD(lParam)), static_cast<short>(HIWORD(lParam)) };
                    RECT toggleRc = {};
                    if (GetToolbarToggleRect(hWnd, toggleRc) && ::PtInRect(&toggleRc, pt))
                    {
                        ::SetPropW(hWnd, K7_TB_TOGGLE_DOWN_PROP, reinterpret_cast<HANDLE>(1));
                        ::SetCapture(hWnd);
                        ::InvalidateRect(hWnd, nullptr, FALSE);
                        return 0;
                    }
                }
                if (uMsg == WM_LBUTTONUP)
                {
                    if (::GetPropW(hWnd, K7_TB_TOGGLE_DOWN_PROP))
                    {
                        ::RemovePropW(hWnd, K7_TB_TOGGLE_DOWN_PROP);
                        if (::GetCapture() == hWnd)
                            ::ReleaseCapture();
                        POINT pt = { static_cast<short>(LOWORD(lParam)), static_cast<short>(HIWORD(lParam)) };
                        RECT toggleRc = {};
                        if (GetToolbarToggleRect(hWnd, toggleRc) && ::PtInRect(&toggleRc, pt))
                        {
                            const bool currentlyDark = IsCurrentDarkMode();
                            const bool clickedRight = (pt.x >= (toggleRc.left + toggleRc.right) / 2);
                            const bool nextDark = (clickedRight == currentlyDark) ? !currentlyDark : clickedRight;
                            ::K7UserSetDarkModeEnabled(nextDark ? TRUE : FALSE);
                        }
                        else
                        {
                            ::InvalidateRect(hWnd, nullptr, FALSE);
                        }
                        return 0;
                    }
                }
                if (uMsg == WM_SETCURSOR)
                {
                    POINT pt = {};
                    RECT toggleRc = {};
                    if (::GetCursorPos(&pt) && ::ScreenToClient(hWnd, &pt) &&
                        GetToolbarToggleRect(hWnd, toggleRc) && ::PtInRect(&toggleRc, pt))
                    {
                        ::SetCursor(::LoadCursorW(nullptr, IDC_HAND));
                        return TRUE;
                    }
                }
                if (uMsg == WM_MOUSEMOVE)
                {
                    if (!::GetPropW(hWnd, K7_TB_TRACK_PROP))
                    {
                        TRACKMOUSEEVENT tme = { sizeof(tme), TME_LEAVE, hWnd, 0 };
                        ::TrackMouseEvent(&tme);
                        ::SetPropW(hWnd, K7_TB_TRACK_PROP, reinterpret_cast<HANDLE>(1));
                    }
                    POINT pt = { static_cast<short>(LOWORD(lParam)), static_cast<short>(HIWORD(lParam)) };
                    RECT toggleRc = {};
                    const bool overToggle = GetToolbarToggleRect(hWnd, toggleRc) && ::PtInRect(&toggleRc, pt);
                    if (overToggle)
                    {
                        ::SetPropW(hWnd, K7_TB_TOGGLE_HOVER_PROP, reinterpret_cast<HANDLE>(1));
                        ::InvalidateRect(hWnd, nullptr, FALSE);
                        return 0;
                    }
                    ::RemovePropW(hWnd, K7_TB_TOGGLE_HOVER_PROP);
                    LRESULT r = ::DefSubclassProc(hWnd, uMsg, wParam, lParam);
                    ::InvalidateRect(hWnd, nullptr, FALSE);
                    return r;
                }
                if (uMsg == WM_MOUSELEAVE)
                {
                    ::RemovePropW(hWnd, K7_TB_TRACK_PROP);
                    ::RemovePropW(hWnd, K7_TB_TOGGLE_HOVER_PROP);
                    LRESULT r = ::DefSubclassProc(hWnd, uMsg, wParam, lParam);
                    ::InvalidateRect(hWnd, nullptr, FALSE);
                    return r;
                }
                if (uMsg == WM_SIZE)
                {
                    LRESULT r = ::DefSubclassProc(hWnd, uMsg, wParam, lParam);
                    ::InvalidateRect(hWnd, nullptr, FALSE);
                    return r;
                }
                if (uMsg == WM_NCDESTROY)
                {
                    ::RemovePropW(hWnd, K7_TB_TRACK_PROP);
                    ::RemovePropW(hWnd, K7_TB_TOGGLE_DOWN_PROP);
                    ::RemovePropW(hWnd, K7_TB_TOGGLE_HOVER_PROP);
                }
            }
        }

        switch (uMsg)
        {
        case WM_SETTEXT:
        {
            if ((::GetWindowLongW(hWnd, GWL_STYLE) & WS_CHILD) == 0 && lParam != 0)
            {
                const wchar_t* src = reinterpret_cast<const wchar_t*>(lParam);
                if (std::wcsstr(src, L"NanaZip") != nullptr)
                {
                    std::wstring replaced(src);
                    size_t idx = 0;
                    while ((idx = replaced.find(L"NanaZip", idx)) != std::wstring::npos)
                    {
                        replaced.replace(idx, 7, L"bzip");
                        idx += 4;
                    }
                    return ::DefSubclassProc(hWnd, uMsg, wParam, reinterpret_cast<LPARAM>(replaced.c_str()));
                }
            }
            break;
        }

        case WM_K7_APPLY_THEME:
        {
            ApplyThemeToTopLevelTree(hWnd);
            if ((::GetWindowLongW(hWnd, GWL_STYLE) & WS_CHILD) == 0)
            {
                wchar_t cls[64] = {};
                if (0 != ::GetClassNameW(hWnd, cls, MO_ARRAY_SIZE(cls)) &&
                    IsFileManagerWindowClassName(cls))
                {
                    SyncWindowClassBackgroundBrush(hWnd);
                    ClampFileManagerWindowToWorkArea(hWnd);
                    UpdateOffScreenThumbnailMode(hWnd, true);
                }
            }
            return 0;
        }

        case WM_K7_ELEVATE_CHECK:
            TryOfferElevatedExtraction(hWnd);
            return 0;

        case K7_WM_DWMSENDICONICTHUMBNAIL:
        {
            if ((::GetWindowLongW(hWnd, GWL_STYLE) & WS_CHILD) == 0 && !::IsIconic(hWnd))
            {
                wchar_t cls[64] = {};
                if (0 != ::GetClassNameW(hWnd, cls, MO_ARRAY_SIZE(cls)) &&
                    IsFileManagerWindowClassName(cls))
                {
                    HandleDwmIconicThumbnail(hWnd, lParam);
                    return 0;
                }
            }
            break;
        }

        case K7_WM_DWMSENDICONICLIVEPREVIEWBITMAP:
        {
            if ((::GetWindowLongW(hWnd, GWL_STYLE) & WS_CHILD) == 0 && !::IsIconic(hWnd))
            {
                wchar_t cls[64] = {};
                if (0 != ::GetClassNameW(hWnd, cls, MO_ARRAY_SIZE(cls)) &&
                    IsFileManagerWindowClassName(cls))
                {
                    HandleDwmLivePreviewBitmap(hWnd);
                    return 0;
                }
            }
            break;
        }

        case WM_EXITSIZEMOVE:
        {
            if ((::GetWindowLongW(hWnd, GWL_STYLE) & WS_CHILD) == 0)
            {
                wchar_t cls[64] = {};
                if (0 != ::GetClassNameW(hWnd, cls, MO_ARRAY_SIZE(cls)) &&
                    IsFileManagerWindowClassName(cls))
                {
                    UpdateOffScreenThumbnailMode(hWnd, true);
                }
            }
            break;
        }

        case WM_CTLCOLOREDIT:
        case WM_CTLCOLORLISTBOX:
        case WM_CTLCOLORSTATIC:
        {
            HDC hdc = reinterpret_cast<HDC>(wParam);
            wchar_t cls[32] = {};
            ::GetClassNameW(hWnd, cls, MO_ARRAY_SIZE(cls));

            const bool comboFamily =
                (0 == std::wcscmp(cls, WC_COMBOBOXW)) ||
                (0 == std::wcscmp(cls, WC_COMBOBOXEXW));

            bool content = (uMsg != WM_CTLCOLORSTATIC) || comboFamily;
            if (!content && lParam != 0)
            {
                wchar_t c2[32] = {};
                content = (0 != ::GetClassNameW(reinterpret_cast<HWND>(lParam), c2, MO_ARRAY_SIZE(c2))) &&
                          (0 == std::wcscmp(c2, WC_EDITW));
            }

            if (hdc)
            {
                ::SetTextColor(hdc, isDark ? g_DarkTextColor : g_LightTextColor);
                ::SetBkColor(hdc, content
                    ? (isDark ? g_DarkContentColor : g_LightContentColor)
                    : (isDark ? g_DarkSurfaceColor : g_LightSurfaceColor));
                ::SetBkMode(hdc, OPAQUE);
            }
            return reinterpret_cast<INT_PTR>(content ? GetContentBrush(isDark) : GetSurfaceBrush(isDark));
        }

        case WM_CTLCOLORDLG:
        case WM_CTLCOLORBTN:
        {
            HDC hdc = reinterpret_cast<HDC>(wParam);
            if (hdc)
            {
                ::SetTextColor(hdc, isDark ? g_DarkTextColor : g_LightTextColor);
                ::SetBkColor(hdc, isDark ? g_DarkSurfaceColor : g_LightSurfaceColor);
            }
            return reinterpret_cast<INT_PTR>(GetSurfaceBrush(isDark));
        }

        case WM_ERASEBKGND:
        {
            wchar_t ClassName[256] = {};
            if (0 != ::GetClassNameW(hWnd, ClassName, MO_ARRAY_SIZE(ClassName)))
            {
                const bool isSurfaceWnd =
                    IsFileManagerWindowClassName(ClassName) ||
                    IsFileManagerPanelWindowClassName(ClassName) ||
                    (0 == std::wcscmp(ClassName, STATUSCLASSNAMEW));

                if (isSurfaceWnd)
                {
                    RECT rc = {};
                    if (::GetClientRect(hWnd, &rc))
                    {
                        HDC hdc = reinterpret_cast<HDC>(wParam);
                        ::FillRect(hdc, &rc, GetSurfaceBrush(isDark));
                        if (0 == std::wcscmp(ClassName, STATUSCLASSNAMEW))
                        {
                            RECT line = { rc.left, rc.top, rc.right, rc.top + 1 };
                            ::FillRect(hdc, &line, GetBorderBrush(isDark));
                        }
                        return TRUE;
                    }
                }
            }
            break;
        }
        default:
            break;
        }

        LRESULT Result = ::DefSubclassProc(hWnd, uMsg, wParam, lParam);

        switch (uMsg)
        {
        case WM_INITDIALOG:
        case WM_CREATE:
        {
            ApplyDwmAppleChrome(hWnd, isDark);
            RefreshWindowTheme(hWnd);

            wchar_t ClassName[256] = {};
            if (0 != ::GetClassNameW(hWnd, ClassName, MO_ARRAY_SIZE(ClassName)))
            {
                if (0 == std::wcscmp(ClassName, WC_TABCONTROLW))
                {
                    ::SetWindowLongPtrW(hWnd, GWL_STYLE, (::GetWindowLongPtrW(hWnd, GWL_STYLE) & ~TCS_BUTTONS) | TCS_TABS);
                    ::SetWindowTheme(hWnd, nullptr, nullptr);
                    g_ThreadContext.TabControlThemeHandle = ::GetWindowTheme(hWnd);
                }
                else if (0 == std::wcscmp(ClassName, STATUSCLASSNAMEW))
                {
                    g_ThreadContext.StatusBarThemeHandle = ::GetWindowTheme(hWnd);
                }
                else if (IsFileManagerPanelWindowClassName(ClassName))
                {
                    // Queue full post-OnCreate theme & erase repaint once ReBar/ComboBoxEx/Edit chain is complete
                    ::PostMessageW(hWnd, WM_K7_APPLY_THEME, 0, 0);
                }
            }

            if ((::GetWindowLongW(hWnd, GWL_STYLE) & WS_CHILD) == 0)
            {
                wchar_t titleBuf[512] = {};
                if (::GetWindowTextW(hWnd, titleBuf, MO_ARRAY_SIZE(titleBuf)) > 0 &&
                    std::wcsstr(titleBuf, L"NanaZip") != nullptr)
                {
                    ::SetWindowTextW(hWnd, titleBuf);
                }

                if (0 == std::wcscmp(ClassName, L"#32770"))
                {
                    EnsureDialogAboveMain(hWnd);
                    if (!IsCurrentProcessElevated() && !::GetPropW(hWnd, K7_ELEVATE_CHECKED_PROP))
                    {
                        ::PostMessageW(hWnd, WM_K7_ELEVATE_CHECK, 0, 0);
                    }
                }
            }
            break;
        }

        case WM_SHOWWINDOW:
        {
            if (wParam != FALSE && (::GetWindowLongW(hWnd, GWL_STYLE) & WS_CHILD) == 0)
            {
                wchar_t cls[64] = {};
                if (0 != ::GetClassNameW(hWnd, cls, MO_ARRAY_SIZE(cls)))
                {
                    if (0 == std::wcscmp(cls, L"#32770"))
                    {
                        EnsureDialogAboveMain(hWnd);
                        if (!IsCurrentProcessElevated() && !::GetPropW(hWnd, K7_ELEVATE_CHECKED_PROP))
                        {
                            ::PostMessageW(hWnd, WM_K7_ELEVATE_CHECK, 0, 0);
                        }
                    }
                    else if (IsFileManagerWindowClassName(cls))
                    {
                        SyncWindowClassBackgroundBrush(hWnd);
                        ClampFileManagerWindowToWorkArea(hWnd);
                        UpdateOffScreenThumbnailMode(hWnd, true);
                    }
                }
            }
            break;
        }

        case WM_ACTIVATE:
        {
            if (LOWORD(wParam) != WA_INACTIVE && (::GetWindowLongW(hWnd, GWL_STYLE) & WS_CHILD) == 0)
            {
                wchar_t cls[64] = {};
                if (0 != ::GetClassNameW(hWnd, cls, MO_ARRAY_SIZE(cls)) &&
                    IsFileManagerWindowClassName(cls))
                {
                    KeepSameProcessDialogsAboveMain(hWnd);
                }
            }
            break;
        }

        case WM_WINDOWPOSCHANGED:
        {
            if ((::GetWindowLongW(hWnd, GWL_STYLE) & WS_CHILD) == 0)
            {
                wchar_t cls[64] = {};
                if (0 != ::GetClassNameW(hWnd, cls, MO_ARRAY_SIZE(cls)) &&
                    IsFileManagerWindowClassName(cls))
                {
                    KeepSameProcessDialogsAboveMain(hWnd);
                    const WINDOWPOS* wp = reinterpret_cast<const WINDOWPOS*>(lParam);
                    if (!wp || (wp->flags & (SWP_NOMOVE | SWP_NOSIZE)) != (SWP_NOMOVE | SWP_NOSIZE))
                    {
                        UpdateOffScreenThumbnailMode(hWnd, false);
                    }
                }
            }
            break;
        }

        case WM_NCDESTROY:
        {
            ::RemovePropW(hWnd, K7_ELEVATE_CHECKED_PROP);
            ::RemovePropW(hWnd, K7_CLAMPED_ONCE_PROP);
            ::RemovePropW(hWnd, K7_OFFSCREEN_THUMB_PROP);
            ::RemovePropW(hWnd, K7_SHELL_DLG_CACHE_PROP);
            ::RemovePropW(hWnd, K7_SHELL_DLG_GUARDED_PROP);
            break;
        }

        default:
            break;
        }

        // Apple-clean menu bar rendering in Light & Dark modes
        if (::GetMenu(hWnd))
        {
            if (WM_UAHDRAWMENU == uMsg)
            {
                PUAHMENU UahMenu = reinterpret_cast<PUAHMENU>(lParam);
                if (UahMenu)
                {
                    MENUBARINFO MenuBarInfo = {};
                    MenuBarInfo.cbSize = sizeof(MENUBARINFO);
                    if (::GetMenuBarInfo(hWnd, OBJID_MENU, 0, &MenuBarInfo))
                    {
                        RECT WindowRect = {};
                        ::GetWindowRect(hWnd, &WindowRect);
                        RECT MenuRect = MenuBarInfo.rcBar;
                        ::OffsetRect(&MenuRect, -WindowRect.left, -WindowRect.top);
                        ::FillRect(UahMenu->hdc, &MenuRect, GetSurfaceBrush(isDark));
                    }
                }
                return TRUE;
            }
            else if (WM_UAHDRAWMENUITEM == uMsg)
            {
                PUAHDRAWMENUITEM UahDrawMenuItem = reinterpret_cast<PUAHDRAWMENUITEM>(lParam);
                if (UahDrawMenuItem)
                {
                    PDRAWITEMSTRUCT DrawItemStruct = &UahDrawMenuItem->dis;
                    if (ODT_MENU == DrawItemStruct->CtlType)
                    {
                        wchar_t Buffer[256] = {};
                        MENUITEMINFOW MenuItemInfo = {};
                        MenuItemInfo.cbSize = sizeof(MENUITEMINFOW);
                        MenuItemInfo.fMask = MIIM_STRING;
                        MenuItemInfo.dwTypeData = Buffer;
                        MenuItemInfo.cch = MO_ARRAY_SIZE(Buffer) - 1;
                        if (::GetMenuItemInfoW(
                            UahDrawMenuItem->um.hmenu, UahDrawMenuItem->umi.iPosition, TRUE, &MenuItemInfo))
                        {
                            int StateId = MBI_NORMAL;
                            COLORREF TextColor = isDark ? g_DarkTextColor : g_LightTextColor;
                            HBRUSH BackgroundBrush = GetSurfaceBrush(isDark);
                            if (DrawItemStruct->itemState & (ODS_INACTIVE | ODS_GRAYED))
                            {
                                StateId = MBI_DISABLED;
                                TextColor = isDark ? g_DarkMutedTextColor : g_LightMutedTextColor;
                            }
                            else if (DrawItemStruct->itemState & (ODS_HOTLIGHT | ODS_SELECTED))
                            {
                                StateId = MBI_HOT;
                                BackgroundBrush = GetMenuHotBrush(isDark);
                            }

                            ::FillRect(DrawItemStruct->hDC, &DrawItemStruct->rcItem, BackgroundBrush);

                            DTTOPTS TextOptions = {};
                            TextOptions.dwSize = sizeof(DTTOPTS);
                            TextOptions.dwFlags = DTT_TEXTCOLOR;
                            TextOptions.crText = TextColor;

                            DWORD TextFlags = DT_CENTER | DT_VCENTER | DT_SINGLELINE;
                            if (DrawItemStruct->itemState & ODS_NOACCEL)
                                TextFlags |= DT_HIDEPREFIX;

                            HTHEME ThemeHandle = ::OpenThemeData(hWnd, L"Menu");
                            if (ThemeHandle)
                            {
                                ::DrawThemeTextEx(
                                    ThemeHandle, UahDrawMenuItem->um.hdc, MENU_BARITEM, StateId,
                                    Buffer, static_cast<int>(std::wcslen(Buffer)),
                                    TextFlags, &DrawItemStruct->rcItem, &TextOptions);
                                ::CloseThemeData(ThemeHandle);
                            }
                        }
                    }
                }
                return TRUE;
            }
            else if (WM_NCPAINT == uMsg || WM_NCACTIVATE == uMsg)
            {
                MENUBARINFO MenuBarInfo = {};
                MenuBarInfo.cbSize = sizeof(MENUBARINFO);
                if (::GetMenuBarInfo(hWnd, OBJID_MENU, 0, &MenuBarInfo))
                {
                    RECT ClientRect = {};
                    ::GetClientRect(hWnd, &ClientRect);
                    ::MapWindowPoints(hWnd, nullptr, reinterpret_cast<PPOINT>(&ClientRect), 2);
                    RECT WindowRect = {};
                    ::GetWindowRect(hWnd, &WindowRect);
                    ::OffsetRect(&ClientRect, -WindowRect.left, -WindowRect.top);

                    RECT LineRect = ClientRect;
                    LineRect.bottom = LineRect.top;
                    --LineRect.top;

                    HDC hdc = ::GetWindowDC(hWnd);
                    if (hdc)
                    {
                        ::FillRect(hdc, &LineRect, GetBorderBrush(isDark));
                        ::ReleaseDC(hWnd, hdc);
                    }
                }
            }
        }

        return Result;
    }

    static std::wstring GetAssociatedModuleNameFromWindowHandle(_In_ HWND WindowHandle)
    {
        std::wstring Path(32767, L'\0');
        Path.resize(::GetWindowModuleFileNameW(WindowHandle, &Path[0], static_cast<UINT>(Path.size())));
        wchar_t* LastBackslash = std::wcsrchr(Path.data(), L'\\');
        return LastBackslash ? std::wstring(LastBackslash + 1) : Path;
    }

    static bool IsModernizedWindow(_In_ HWND WindowHandle)
    {
        if (IsSystemShellDialogWindow(WindowHandle))
            return true;
        std::wstring ModuleName = ::GetAssociatedModuleNameFromWindowHandle(WindowHandle);
        if (!::_wcsicmp(ModuleName.c_str(), L"combase.dll") ||
            !::_wcsicmp(ModuleName.c_str(), L"CoreMessaging.dll") ||
            !::_wcsicmp(ModuleName.c_str(), L"InputHost.dll") ||
            !::_wcsicmp(ModuleName.c_str(), L"Windows.UI.dll") ||
            !::_wcsicmp(ModuleName.c_str(), L"Windows.UI.Xaml.dll"))
        {
            return true;
        }

        wchar_t ClassName[256] = {};
        if (0 != ::GetClassNameW(WindowHandle, ClassName, MO_ARRAY_SIZE(ClassName)))
        {
            if (std::wcsstr(ClassName, L"Windows.UI.") ||
                std::wcsstr(ClassName, L"Mile.Xaml.") ||
                std::wcsstr(ClassName, L"Xaml_WindowedPopupClass") ||
                0 == std::wcscmp(ClassName, L"NanaZipK7ConfirmPassDlg"))
            {
                return true;
            }
        }

        return false;
    }

    static LRESULT CALLBACK CallWndProcCallback(_In_ int nCode, _In_ WPARAM wParam, _In_ LPARAM lParam)
    {
        if (g_GlobalInitialized && nCode == HC_ACTION)
        {
            PCWPSTRUCT WndProcStruct = reinterpret_cast<PCWPSTRUCT>(lParam);
            switch (WndProcStruct->message)
            {
            case WM_CREATE:
            case WM_INITDIALOG:
                if (IsSystemShellDialogWindow(WndProcStruct->hwnd))
                    ProtectShellDialogTree(WndProcStruct->hwnd);
                else if (!::IsModernizedWindow(WndProcStruct->hwnd))
                    ::SetWindowSubclass(WndProcStruct->hwnd, ::WindowSubclassCallback, 0, 0);
                break;
            default:
                break;
            }
        }

        return ::CallNextHookEx(nullptr, nCode, wParam, lParam);
    }

    namespace FunctionTypes
    {
        enum
        {
            GetSysColor,
            GetSysColorBrush,
            GetThemeColor,
            DrawThemeText,
            DrawThemeBackground,
            DrawThemeBackgroundEx,
            OpenNcThemeData,
            GetThemeClass,

            MaximumFunction
        };
    }

    struct FunctionItem
    {
        PVOID Original;
        PVOID Detoured;
    };

    FunctionItem g_FunctionTable[FunctionTypes::MaximumFunction];

    static DWORD WINAPI OriginalGetSysColor(_In_ int nIndex)
    {
        using FunctionType = decltype(::GetSysColor)*;
        auto fn = reinterpret_cast<FunctionType>(g_FunctionTable[FunctionTypes::GetSysColor].Original);
        return fn ? fn(nIndex) : 0;
    }

    static HBRUSH WINAPI OriginalGetSysColorBrush(_In_ int nIndex)
    {
        using FunctionType = decltype(::GetSysColorBrush)*;
        auto fn = reinterpret_cast<FunctionType>(g_FunctionTable[FunctionTypes::GetSysColorBrush].Original);
        return fn ? fn(nIndex) : nullptr;
    }

    static HRESULT WINAPI OriginalGetThemeColor(
        _In_ HTHEME hTheme, _In_ int iPartId, _In_ int iStateId, _In_ int iPropId, _Out_ COLORREF* pColor)
    {
        using FunctionType = decltype(::GetThemeColor)*;
        auto fn = reinterpret_cast<FunctionType>(g_FunctionTable[FunctionTypes::GetThemeColor].Original);
        return fn ? fn(hTheme, iPartId, iStateId, iPropId, pColor) : E_NOINTERFACE;
    }

    static HRESULT WINAPI OriginalDrawThemeText(
        _In_ HTHEME hTheme, _In_ HDC hdc, _In_ int iPartId, _In_ int iStateId,
        _In_ LPCWSTR pszText, _In_ int cchText, _In_ DWORD dwTextFlags, _In_ DWORD dwTextFlags2, _In_ LPCRECT pRect)
    {
        using FunctionType = decltype(::DrawThemeText)*;
        auto fn = reinterpret_cast<FunctionType>(g_FunctionTable[FunctionTypes::DrawThemeText].Original);
        return fn ? fn(hTheme, hdc, iPartId, iStateId, pszText, cchText, dwTextFlags, dwTextFlags2, pRect) : E_NOINTERFACE;
    }

    static HRESULT WINAPI OriginalDrawThemeBackground(
        _In_ HTHEME hTheme, _In_ HDC hdc, _In_ int iPartId, _In_ int iStateId,
        _In_ LPCRECT pRect, _In_opt_ LPCRECT pClipRect)
    {
        using FunctionType = decltype(::DrawThemeBackground)*;
        auto fn = reinterpret_cast<FunctionType>(g_FunctionTable[FunctionTypes::DrawThemeBackground].Original);
        return fn ? fn(hTheme, hdc, iPartId, iStateId, pRect, pClipRect) : E_NOINTERFACE;
    }

    static HRESULT WINAPI OriginalDrawThemeBackgroundEx(
        _In_ HTHEME hTheme, _In_ HDC hdc, _In_ int iPartId, _In_ int iStateId,
        _In_ LPCRECT pRect, _In_opt_ const DTBGOPTS* pOptions)
    {
        using FunctionType = decltype(::DrawThemeBackgroundEx)*;
        auto fn = reinterpret_cast<FunctionType>(g_FunctionTable[FunctionTypes::DrawThemeBackgroundEx].Original);
        return fn ? fn(hTheme, hdc, iPartId, iStateId, pRect, pOptions) : E_NOINTERFACE;
    }

    static HTHEME WINAPI OriginalOpenNcThemeData(_In_opt_ HWND hwnd, _In_ LPCWSTR pszClassList)
    {
        using FunctionType = decltype(::OpenNcThemeData)*;
        auto fn = reinterpret_cast<FunctionType>(g_FunctionTable[FunctionTypes::OpenNcThemeData].Original);
        return fn ? fn(hwnd, pszClassList) : nullptr;
    }

    static HRESULT WINAPI OriginalGetThemeClass(_In_ HTHEME hTheme, _Out_ LPWSTR pszClassName, _In_ int cchClassName)
    {
        using FunctionType = decltype(::GetThemeClass)*;
        auto fn = reinterpret_cast<FunctionType>(g_FunctionTable[FunctionTypes::GetThemeClass].Original);
        return fn ? fn(hTheme, pszClassName, cchClassName) : E_NOINTERFACE;
    }

    static DWORD WINAPI DetouredGetSysColor(_In_ int nIndex)
    {
        if (!g_GlobalInitialized || g_BypassDarkDetours > 0)
            return ::OriginalGetSysColor(nIndex);

        const bool isDark = IsCurrentDarkMode();
        switch (nIndex)
        {
        case COLOR_WINDOW:
            return isDark ? g_DarkContentColor : g_LightContentColor;
        case COLOR_BTNFACE:
        case COLOR_MENU:
        case COLOR_MENUBAR:
            return isDark ? g_DarkSurfaceColor : g_LightSurfaceColor;
        case COLOR_WINDOWTEXT:
        case COLOR_BTNTEXT:
        case COLOR_MENUTEXT:
            return isDark ? g_DarkTextColor : g_LightTextColor;
        case COLOR_HIGHLIGHT:
            return isDark ? g_DarkAccentColor : g_LightAccentColor;
        default:
            return ::OriginalGetSysColor(nIndex);
        }
    }

    static HBRUSH WINAPI DetouredGetSysColorBrush(_In_ int nIndex)
    {
        if (!g_GlobalInitialized || g_BypassDarkDetours > 0)
            return ::OriginalGetSysColorBrush(nIndex);

        const bool isDark = IsCurrentDarkMode();
        switch (nIndex)
        {
        case COLOR_WINDOW:
            return GetContentBrush(isDark);
        case COLOR_BTNFACE:
        case COLOR_MENU:
        case COLOR_MENUBAR:
            return GetSurfaceBrush(isDark);
        case COLOR_BTNTEXT:
        case COLOR_WINDOWTEXT:
            return GetTextBrush(isDark);
        default:
            return ::OriginalGetSysColorBrush(nIndex);
        }
    }

    static HRESULT WINAPI DetouredGetThemeColor(
        _In_ HTHEME hTheme, _In_ int iPartId, _In_ int iStateId, _In_ int iPropId, _Out_ COLORREF* pColor)
    {
        HRESULT hr = ::OriginalGetThemeColor(hTheme, iPartId, iStateId, iPropId, pColor);
        if (!g_GlobalInitialized || g_BypassDarkDetours > 0 || !IsCurrentDarkMode() || S_OK != hr)
            return hr;

        wchar_t ClassName[256] = {};
        if (S_OK == ::OriginalGetThemeClass(hTheme, ClassName, MO_ARRAY_SIZE(ClassName)))
        {
            if (0 == ::_wcsicmp(ClassName, VSCLASS_TASKDIALOGSTYLE) && TMT_TEXTCOLOR == iPropId)
                *pColor = g_DarkTextColor;
        }
        return S_OK;
    }

    static HRESULT WINAPI DetouredDrawThemeText(
        _In_ HTHEME hTheme, _In_ HDC hdc, _In_ int iPartId, _In_ int iStateId,
        _In_ LPCWSTR pszText, _In_ int cchText, _In_ DWORD dwTextFlags, _In_ DWORD dwTextFlags2, _In_ LPCRECT pRect)
    {
        if (!g_GlobalInitialized || g_BypassDarkDetours > 0 || !IsCurrentDarkMode())
            return ::OriginalDrawThemeText(hTheme, hdc, iPartId, iStateId, pszText, cchText, dwTextFlags, dwTextFlags2, pRect);

        DTTOPTS TextOptions = {};
        TextOptions.dwSize = sizeof(DTTOPTS);
        TextOptions.dwFlags = DTT_TEXTCOLOR;
        TextOptions.crText = g_DarkTextColor;

        bool NeedDisabledMenuItemWorkaround = (
            MENU_POPUPITEM == iPartId ||
            MENU_POPUPITEMFOCUSABLE == iPartId ||
            MENU_BARITEM == iPartId);
        if (NeedDisabledMenuItemWorkaround)
        {
            NeedDisabledMenuItemWorkaround = false;
            wchar_t ClassName[256] = {};
            if (S_OK == ::OriginalGetThemeClass(hTheme, ClassName, MO_ARRAY_SIZE(ClassName)))
                NeedDisabledMenuItemWorkaround = (0 == ::_wcsicmp(ClassName, VSCLASS_MENU));
        }
        if (NeedDisabledMenuItemWorkaround)
        {
            if ((MENU_BARITEM == iPartId && (MBI_DISABLED == iStateId || MBI_DISABLEDHOT == iStateId || MBI_DISABLEDPUSHED == iStateId)) ||
                (MPI_DISABLED == iStateId || MPI_DISABLEDHOT == iStateId))
            {
                TextOptions.crText = g_DarkMutedTextColor;
            }
        }

        return ::DrawThemeTextEx(
            hTheme, hdc, iPartId, iStateId, pszText, cchText, dwTextFlags,
            const_cast<LPRECT>(pRect), &TextOptions);
    }

    static HRESULT WINAPI DetouredDrawThemeBackground(
        _In_ HTHEME hTheme, _In_ HDC hdc, _In_ int iPartId, _In_ int iStateId,
        _In_ LPCRECT pRect, _In_opt_ LPCRECT pClipRect)
    {
        if (!g_GlobalInitialized || g_BypassDarkDetours > 0)
            return ::OriginalDrawThemeBackground(hTheme, hdc, iPartId, iStateId, pRect, pClipRect);

        const bool isDark = IsCurrentDarkMode();

        if (isDark && hTheme == g_ThreadContext.TabControlThemeHandle)
        {
            const int HoveredCheckStateId[] = { -1, TIS_HOT, TILES_HOT, TIRES_HOT, TIBES_HOT, TTIS_HOT, TTILES_HOT, TTIRES_HOT, TTIBES_HOT, -1, -1, -1 };
            const int SelectedCheckStateId[] = { -1, TIS_SELECTED, TILES_SELECTED, TIRES_SELECTED, TIBES_SELECTED, TTIS_SELECTED, TTILES_SELECTED, TTIRES_SELECTED, TTIBES_SELECTED, -1, -1, -1 };
            switch (iPartId)
            {
            case TABP_TABITEM:
            case TABP_TABITEMLEFTEDGE:
            case TABP_TABITEMRIGHTEDGE:
            case TABP_TABITEMBOTHEDGE:
            case TABP_TOPTABITEM:
            case TABP_TOPTABITEMLEFTEDGE:
            case TABP_TOPTABITEMRIGHTEDGE:
            case TABP_TOPTABITEMBOTHEDGE:
            {
                RECT paddedRect = *pRect;
                RECT insideRect = { pRect->left + 1, pRect->top + 1, pRect->right - 1, pRect->bottom - 1 };
                if (iStateId == SelectedCheckStateId[iPartId])
                {
                    paddedRect.top += 1;
                    paddedRect.bottom -= 2;
                    insideRect.top += 1;
                    insideRect.bottom += 1;
                }
                ::FrameRect(hdc, &paddedRect, GetBorderBrush(true));
                ::FillRect(hdc, &insideRect, iStateId == HoveredCheckStateId[iPartId] ? GetMenuHotBrush(true) : GetSurfaceBrush(true));
                return S_OK;
            }
            case TABP_PANE:
                return S_OK;
            default:
                break;
            }
        }
        else if (hTheme == g_ThreadContext.StatusBarThemeHandle)
        {
            switch (iPartId)
            {
            case 0:
                ::FillRect(hdc, pRect, GetBorderBrush(isDark));
                return S_OK;
            case SP_PANE:
            case SP_GRIPPERPANE:
            case SP_GRIPPER:
                ::FillRect(hdc, pRect, GetSurfaceBrush(isDark));
                return S_OK;
            default:
                break;
            }
        }

        return ::OriginalDrawThemeBackground(hTheme, hdc, iPartId, iStateId, pRect, pClipRect);
    }

    static HRESULT WINAPI DetouredDrawThemeBackgroundEx(
        _In_ HTHEME hTheme, _In_ HDC hdc, _In_ int iPartId, _In_ int iStateId,
        _In_ LPCRECT pRect, _In_opt_ const DTBGOPTS* pOptions)
    {
        if (!g_GlobalInitialized || g_BypassDarkDetours > 0 || !IsCurrentDarkMode())
            return ::OriginalDrawThemeBackgroundEx(hTheme, hdc, iPartId, iStateId, pRect, pOptions);

        bool NeedTaskDialogWorkaround = (
            TDLG_PRIMARYPANEL == iPartId ||
            TDLG_SECONDARYPANEL == iPartId ||
            TDLG_FOOTNOTEPANE == iPartId ||
            TDLG_FOOTNOTESEPARATOR == iPartId);
        if (NeedTaskDialogWorkaround)
        {
            NeedTaskDialogWorkaround = false;
            wchar_t ClassName[256] = {};
            if (S_OK == ::OriginalGetThemeClass(hTheme, ClassName, MO_ARRAY_SIZE(ClassName)))
                NeedTaskDialogWorkaround = (0 == ::_wcsicmp(ClassName, VSCLASS_TASKDIALOG));
        }

        if (NeedTaskDialogWorkaround)
        {
            if (TDLG_PRIMARYPANEL == iPartId)
            {
                ::FillRect(hdc, pRect, GetSurfaceBrush(true));
                return S_OK;
            }
            else
            {
                ::FillRect(hdc, pRect, GetBorderBrush(true));
                RECT ContentRect = *pRect;
                ContentRect.top += 1;
                ::FillRect(hdc, &ContentRect, GetSurfaceBrush(true));
                return S_OK;
            }
        }

        return ::OriginalDrawThemeBackgroundEx(hTheme, hdc, iPartId, iStateId, pRect, pOptions);
    }

    static HTHEME WINAPI DetouredOpenNcThemeData(_In_opt_ HWND hwnd, _In_ LPCWSTR pszClassList)
    {
        if (g_GlobalInitialized && g_BypassDarkDetours == 0 && IsCurrentDarkMode() && 0 == std::wcscmp(pszClassList, L"ScrollBar"))
            return ::OriginalOpenNcThemeData(nullptr, L"Explorer::ScrollBar");
        return ::OriginalOpenNcThemeData(hwnd, pszClassList);
    }

    static bool InitializeFunctionTable()
    {
        g_FunctionTable[FunctionTypes::GetSysColor] = { ::GetSysColor, ::DetouredGetSysColor };
        g_FunctionTable[FunctionTypes::GetSysColorBrush] = { ::GetSysColorBrush, ::DetouredGetSysColorBrush };
        g_FunctionTable[FunctionTypes::GetThemeColor] = { ::GetThemeColor, ::DetouredGetThemeColor };
        g_FunctionTable[FunctionTypes::DrawThemeText] = { ::DrawThemeText, ::DetouredDrawThemeText };
        g_FunctionTable[FunctionTypes::DrawThemeBackground] = { ::DrawThemeBackground, ::DetouredDrawThemeBackground };
        g_FunctionTable[FunctionTypes::DrawThemeBackgroundEx] = { ::DrawThemeBackgroundEx, ::DetouredDrawThemeBackgroundEx };

        HMODULE ModuleHandle = ::GetModuleHandleW(L"uxtheme.dll");
        if (ModuleHandle)
        {
            if (PVOID p49 = ::GetProcAddress(ModuleHandle, MAKEINTRESOURCEA(49)))
                g_FunctionTable[FunctionTypes::OpenNcThemeData] = { p49, ::DetouredOpenNcThemeData };
            if (PVOID p74 = ::GetProcAddress(ModuleHandle, MAKEINTRESOURCEA(74)))
                g_FunctionTable[FunctionTypes::GetThemeClass] = { p74, nullptr };
        }
        return true;
    }

    static void UninitializeFunctionTable()
    {
        for (size_t i = 0; i < FunctionTypes::MaximumFunction; ++i)
        {
            g_FunctionTable[i].Original = nullptr;
            g_FunctionTable[i].Detoured = nullptr;
        }
    }
}

EXTERN_C BOOL WINAPI K7UserIsDarkModeEnabled()
{
    return IsCurrentDarkMode() ? TRUE : FALSE;
}

EXTERN_C VOID WINAPI K7UserApplyWindowTheme(_In_ HWND WindowHandle)
{
    if (!WindowHandle || !::IsWindow(WindowHandle))
        return;
    ApplyDwmAppleChrome(WindowHandle, IsCurrentDarkMode());
}

EXTERN_C MO_RESULT MOAPI K7UserSetDarkModeEnabled(_In_ BOOL Enabled)
{
    const bool isDark = (Enabled != FALSE);
    EnsureThemePreferenceLoaded();
    ::InterlockedExchange(&g_AppDarkMode, isDark ? 1 : 0);
    SaveThemeToRegistry(isDark);
    ApplyUxThemeAppMode(isDark);

    const DWORD currentPid = ::GetCurrentProcessId();
    const DWORD currentTid = ::GetCurrentThreadId();
    struct EnumCtx { DWORD Pid; DWORD Tid; };
    EnumCtx ctx = { currentPid, currentTid };

    ::EnumWindows(
        [](_In_ HWND hWnd, _In_ LPARAM lParam) -> BOOL
        {
            const EnumCtx* c = reinterpret_cast<const EnumCtx*>(lParam);
            DWORD pid = 0;
            const DWORD tid = ::GetWindowThreadProcessId(hWnd, &pid);
            if (pid == c->Pid && ::IsWindowVisible(hWnd))
            {
                if (tid == c->Tid)
                    ApplyThemeToTopLevelTree(hWnd);
                else
                    ::PostMessageW(hWnd, WM_K7_APPLY_THEME, 0, 0);
            }
            return TRUE;
        },
        reinterpret_cast<LPARAM>(&ctx));

    return MO_RESULT_SUCCESS_OK;
}

EXTERN_C BOOL WINAPI K7UserToggleDarkMode()
{
    const bool nextDark = !IsCurrentDarkMode();
    ::K7UserSetDarkModeEnabled(nextDark ? TRUE : FALSE);
    return nextDark ? TRUE : FALSE;
}

EXTERN_C MO_RESULT MOAPI K7UserInitializeDarkModeSupport()
{
    if (g_GlobalInitialized)
        return MO_RESULT_SUCCESS_OK;

    if (!::MileIsWindowsVersionAtLeast(10, 0, 0))
        return MO_RESULT_SUCCESS_OK;

    EnsureThemePreferenceLoaded();
    const bool isDark = IsCurrentDarkMode();

    if (!::InitializeFunctionTable())
        return MO_RESULT_ERROR_FAIL;

    ::MileAllowDarkModeForApp(TRUE);
    ApplyUxThemeAppMode(isDark);

    ::K7BaseDetourTransactionBegin();
    ::K7BaseDetourUpdateThread(::GetCurrentThread());
    for (size_t i = 0; i < FunctionTypes::MaximumFunction; ++i)
    {
        if (g_FunctionTable[i].Original && g_FunctionTable[i].Detoured)
        {
            if (NO_ERROR != ::K7BaseDetourAttach(
                &g_FunctionTable[i].Original,
                g_FunctionTable[i].Detoured))
            {
                ::K7BaseDetourTransactionAbort();
                ::UninitializeFunctionTable();
                return MO_RESULT_ERROR_FAIL;
            }
        }
    }
    ::K7BaseDetourTransactionCommit();

    (void)g_ThreadContext.WindowsHookHandle;
    g_GlobalInitialized = true;
    return MO_RESULT_SUCCESS_OK;
}

EXTERN_C MO_RESULT MOAPI K7UserUninitializeDarkModeSupport()
{
    if (!g_GlobalInitialized)
        return MO_RESULT_SUCCESS_OK;
    g_GlobalInitialized = false;

    ::MileAllowDarkModeForApp(FALSE);
    ::MileRefreshImmersiveColorPolicyState();

    ::K7BaseDetourTransactionBegin();
    ::K7BaseDetourUpdateThread(::GetCurrentThread());
    for (size_t i = 0; i < FunctionTypes::MaximumFunction; ++i)
    {
        if (g_FunctionTable[i].Original && g_FunctionTable[i].Detoured)
        {
            if (NO_ERROR != ::K7BaseDetourDetach(
                &g_FunctionTable[i].Original,
                g_FunctionTable[i].Detoured))
            {
                ::K7BaseDetourTransactionAbort();
                return MO_RESULT_ERROR_FAIL;
            }
        }
    }
    ::K7BaseDetourTransactionCommit();

    ::UninitializeFunctionTable();
    return MO_RESULT_SUCCESS_OK;
}