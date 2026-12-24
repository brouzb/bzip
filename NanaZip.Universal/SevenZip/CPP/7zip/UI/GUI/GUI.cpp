// GUI.cpp

#include "StdAfx.h"

#ifdef _WIN32
#include "../../../../C/DllSecur.h"
#endif

#include "../../../Common/MyWindows.h"
#if defined(__MINGW32__) || defined(__MINGW64__)
#include <shlwapi.h>
#else
#include <Shlwapi.h>
#endif

#include "../../../Common/MyInitGuid.h"

#include "../../../Common/CommandLineParser.h"
#include "../../../Common/MyException.h"
#include "../../../Common/StringConvert.h"

#include "../../../Windows/FileDir.h"
#include "../../../Windows/NtCheck.h"

#include "../Common/ArchiveCommandLine.h"
#include "../Common/ExitCode.h"

#include "../FileManager/StringUtils.h"
#include "../FileManager/LangUtils.h"

#include "BenchmarkDialog.h"
#include "ExtractGUI.h"
#include "HashGUI.h"
#include "UpdateGUI.h"

#include "ExtractRes.h"

// **************** NanaZip Apple-Style Password-Archive Helpers Start ****************
#include <K7User.h>
#include <string>

static void K7WipeUString(UString &s)
{
  if (!s.IsEmpty())
  {
    const unsigned len = s.Len();
    wchar_t *buf = s.GetBuf(len);
    if (buf)
      ::SecureZeroMemory(buf, static_cast<size_t>(len) * sizeof(wchar_t));
    s.Empty();
  }
}

static UString K7MakeUniqueArchivePath(const UString &basePath, const wchar_t *ext)
{
  UString candidate = basePath;
  candidate += ext;
  if (::GetFileAttributesW(candidate) == INVALID_FILE_ATTRIBUTES)
    return candidate;
  for (unsigned i = 2; i < 10000; ++i)
  {
    wchar_t suffix[32];
    ::wsprintfW(suffix, L" (%u)", i);
    candidate = basePath;
    candidate += suffix;
    candidate += ext;
    if (::GetFileAttributesW(candidate) == INVALID_FILE_ATTRIBUTES)
      return candidate;
  }
  candidate = basePath;
  candidate += ext;
  return candidate;
}

static bool K7CreateTempWorkDir(UString &outDir)
{
  wchar_t tempRoot[MAX_PATH + 2];
  const DWORD len = ::GetTempPathW(MAX_PATH, tempRoot);
  if (len == 0 || len >= MAX_PATH)
    return false;
  const DWORD pid = ::GetCurrentProcessId();
  const DWORD tick = ::GetTickCount();
  for (unsigned attempt = 0; attempt < 100; ++attempt)
  {
    wchar_t subName[96];
    ::wsprintfW(subName, L"NanaZipPass_%lu_%lu_%u", pid, tick, attempt);
    UString candidate = tempRoot;
    candidate += subName;
    if (::CreateDirectoryW(candidate, NULL))
    {
      outDir = candidate;
      return true;
    }
  }
  return false;
}

struct CK7AppleColors
{
  COLORREF Surface;
  COLORREF Card;
  COLORREF TextPrimary;
  COLORREF TextSecondary;
  COLORREF Border;
  COLORREF Accent;
  COLORREF AccentHover;
  COLORREF SecondaryBtn;
  COLORREF SecondaryHover;
  COLORREF ErrorRed;
  COLORREF SuccessGreen;
};

static CK7AppleColors K7GetApplePalette(bool dark)
{
  if (dark)
  {
    return {
      RGB(28, 28, 30),    // Surface
      RGB(44, 44, 46),    // Card / Input
      RGB(245, 245, 247), // TextPrimary
      RGB(152, 152, 157), // TextSecondary
      RGB(68, 68, 72),    // Border
      RGB(10, 132, 255),  // Accent
      RGB(48, 154, 255),  // AccentHover
      RGB(58, 58, 60),    // SecondaryBtn
      RGB(74, 74, 78),    // SecondaryHover
      RGB(255, 69, 58),   // ErrorRed
      RGB(48, 209, 88)    // SuccessGreen
    };
  }
  return {
    RGB(245, 245, 247), // Surface
    RGB(255, 255, 255), // Card / Input
    RGB(29, 29, 31),    // TextPrimary
    RGB(110, 110, 115), // TextSecondary
    RGB(214, 214, 220), // Border
    RGB(0, 122, 255),   // Accent
    RGB(0, 102, 214),   // AccentHover
    RGB(229, 229, 234), // SecondaryBtn
    RGB(216, 216, 222), // SecondaryHover
    RGB(255, 59, 48),   // ErrorRed
    RGB(52, 199, 89)    // SuccessGreen
  };
}

struct CK7ConfirmPassDlgState
{
  HWND hEdit1;
  HWND hEdit2;
  HWND hShowBtn;
  HWND hThemeBtn;
  HWND hOkBtn;
  HWND hCancelBtn;
  HFONT hTitleFont;
  HFONT hSubFont;
  HFONT hLabelFont;
  HFONT hInputFont;
  HFONT hBtnFont;
  HBRUSH hInputBrush;
  RECT rcCard1;
  RECT rcCard2;
  RECT rcStatus;
  std::wstring TitleText;
  std::wstring HintText;
  std::wstring StatusText;
  int StatusKind; // 0 = neutral, 1 = match green, 2 = error red
  int FocusedEdit; // 0 = none, 1 = edit1, 2 = edit2
  int Dpi;
  bool ShowPassword;
  bool IsDark;
  bool Accepted;
  bool Running;
  UString *OutPassword;
};

static void K7UpdateEditBrush(CK7ConfirmPassDlgState *st)
{
  if (st->hInputBrush)
  {
    ::DeleteObject(st->hInputBrush);
    st->hInputBrush = NULL;
  }
  const CK7AppleColors pal = K7GetApplePalette(st->IsDark);
  st->hInputBrush = ::CreateSolidBrush(pal.Card);
}

static void K7UpdateLiveMatchStatus(HWND hwnd, CK7ConfirmPassDlgState *st)
{
  const int len1 = ::GetWindowTextLengthW(st->hEdit1);
  const int len2 = ::GetWindowTextLengthW(st->hEdit2);
  if (len1 == 0 && len2 == 0)
  {
    st->StatusText.clear();
    st->StatusKind = 0;
  }
  else if (len2 == 0)
  {
    st->StatusText = L"Re-enter your password to confirm";
    st->StatusKind = 0;
  }
  else
  {
    std::wstring p1(static_cast<size_t>(len1) + 1, L'\0');
    std::wstring p2(static_cast<size_t>(len2) + 1, L'\0');
    if (len1 > 0) ::GetWindowTextW(st->hEdit1, &p1[0], len1 + 1);
    if (len2 > 0) ::GetWindowTextW(st->hEdit2, &p2[0], len2 + 1);
    p1.resize(static_cast<size_t>(len1));
    p2.resize(static_cast<size_t>(len2));

    if (p1 == p2)
    {
      st->StatusText = L"Passwords match";
      st->StatusKind = 1;
    }
    else
    {
      st->StatusText = L"Passwords do not match";
      st->StatusKind = 2;
    }

    if (!p1.empty()) ::SecureZeroMemory(&p1[0], p1.size() * sizeof(wchar_t));
    if (!p2.empty()) ::SecureZeroMemory(&p2[0], p2.size() * sizeof(wchar_t));
  }
  ::InvalidateRect(hwnd, &st->rcStatus, FALSE);
}

static void K7DrawDialogSun(HDC hdc, int cx, int cy, int r, COLORREF color)
{
  HPEN pen = ::CreatePen(PS_SOLID, 1, color);
  HBRUSH br = ::CreateSolidBrush(color);
  HPEN op = reinterpret_cast<HPEN>(::SelectObject(hdc, pen));
  HBRUSH ob = reinterpret_cast<HBRUSH>(::SelectObject(hdc, br));
  const int cr = (r > 3) ? (r / 2) : 2;
  ::Ellipse(hdc, cx - cr, cy - cr, cx + cr + 1, cy + cr + 1);
  const int inR = cr + 2;
  const int outR = r + 1;
  ::MoveToEx(hdc, cx, cy - inR, NULL); ::LineTo(hdc, cx, cy - outR - 1);
  ::MoveToEx(hdc, cx, cy + inR, NULL); ::LineTo(hdc, cx, cy + outR + 1);
  ::MoveToEx(hdc, cx - inR, cy, NULL); ::LineTo(hdc, cx - outR - 1, cy);
  ::MoveToEx(hdc, cx + inR, cy, NULL); ::LineTo(hdc, cx + outR + 1, cy);
  ::SelectObject(hdc, ob);
  ::SelectObject(hdc, op);
  ::DeleteObject(br);
  ::DeleteObject(pen);
}

static void K7DrawDialogMoon(HDC hdc, int cx, int cy, int r, COLORREF fg, COLORREF bg)
{
  HPEN p1 = ::CreatePen(PS_SOLID, 1, fg);
  HBRUSH b1 = ::CreateSolidBrush(fg);
  HPEN op = reinterpret_cast<HPEN>(::SelectObject(hdc, p1));
  HBRUSH ob = reinterpret_cast<HBRUSH>(::SelectObject(hdc, b1));
  ::Ellipse(hdc, cx - r, cy - r, cx + r + 1, cy + r + 1);
  HPEN p2 = ::CreatePen(PS_SOLID, 1, bg);
  HBRUSH b2 = ::CreateSolidBrush(bg);
  ::SelectObject(hdc, p2);
  ::SelectObject(hdc, b2);
  const int cut = (r * 4) / 5;
  ::Ellipse(hdc, cx + (r * 3) / 5 - cut, cy - (r / 4) - cut, cx + (r * 3) / 5 + cut + 1, cy - (r / 4) + cut + 1);
  ::SelectObject(hdc, ob);
  ::SelectObject(hdc, op);
  ::DeleteObject(b2);
  ::DeleteObject(p2);
  ::DeleteObject(b1);
  ::DeleteObject(p1);
}

static LRESULT CALLBACK K7ConfirmPassWndProc(HWND hwnd, UINT msg, WPARAM wParam, LPARAM lParam)
{
  if (msg == WM_NCCREATE)
  {
    const CREATESTRUCTW *cs = reinterpret_cast<const CREATESTRUCTW *>(lParam);
    ::SetWindowLongPtrW(hwnd, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(cs->lpCreateParams));
    return ::DefWindowProcW(hwnd, msg, wParam, lParam);
  }

  CK7ConfirmPassDlgState *st = reinterpret_cast<CK7ConfirmPassDlgState *>(::GetWindowLongPtrW(hwnd, GWLP_USERDATA));

  switch (msg)
  {
    case DM_GETDEFID:
      return MAKELRESULT(IDOK, DC_HASDEFID);

    case WM_ERASEBKGND:
      return 1;

    case WM_CTLCOLOREDIT:
      if (st)
      {
        const CK7AppleColors pal = K7GetApplePalette(st->IsDark);
        HDC hdc = reinterpret_cast<HDC>(wParam);
        ::SetTextColor(hdc, pal.TextPrimary);
        ::SetBkColor(hdc, pal.Card);
        return reinterpret_cast<LRESULT>(st->hInputBrush);
      }
      break;

    case WM_DRAWITEM:
      if (st)
      {
        const DRAWITEMSTRUCT *dis = reinterpret_cast<const DRAWITEMSTRUCT *>(lParam);
        const CK7AppleColors pal = K7GetApplePalette(st->IsDark);
        auto S = [st](int px) -> int { return ::MulDiv(px, st->Dpi, 96); };
        HDC hdc = dis->hDC;
        RECT rc = dis->rcItem;
        const int w = rc.right - rc.left;
        const int h = rc.bottom - rc.top;

        HBRUSH surfBr = ::CreateSolidBrush(pal.Surface);
        ::FillRect(hdc, &rc, surfBr);
        ::DeleteObject(surfBr);

        const bool pressed = (dis->itemState & ODS_SELECTED) != 0;
        const bool focused = (dis->itemState & ODS_FOCUS) != 0;

        if (dis->CtlID == 1005)
        {
          // Apple Light | Dark pill toggle
          const COLORREF trackFill = st->IsDark ? RGB(44, 44, 46) : RGB(230, 230, 236);
          HPEN tp = ::CreatePen(PS_SOLID, 1, pal.Border);
          HBRUSH tb = ::CreateSolidBrush(trackFill);
          HPEN op = reinterpret_cast<HPEN>(::SelectObject(hdc, tp));
          HBRUSH ob = reinterpret_cast<HBRUSH>(::SelectObject(hdc, tb));
          ::RoundRect(hdc, 0, 0, w, h, h, h);

          const int pad = S(3);
          const int half = w / 2;
          RECT th = st->IsDark ? RECT{ half + 1, pad, w - pad, h - pad } : RECT{ pad, pad, half - 1, h - pad };
          const int thH = th.bottom - th.top;
          const COLORREF thFill = st->IsDark ? RGB(72, 72, 76) : RGB(255, 255, 255);
          HPEN thp = ::CreatePen(PS_SOLID, 1, pal.Border);
          HBRUSH thb = ::CreateSolidBrush(thFill);
          ::SelectObject(hdc, thp);
          ::SelectObject(hdc, thb);
          ::RoundRect(hdc, th.left, th.top, th.right, th.bottom, thH, thH);

          HFONT oldF = reinterpret_cast<HFONT>(::SelectObject(hdc, st->hLabelFont));
          ::SetBkMode(hdc, TRANSPARENT);
          const int cy = h / 2;
          K7DrawDialogSun(hdc, S(14), cy, S(4), !st->IsDark ? RGB(230, 149, 0) : pal.TextSecondary);
          RECT lrc = { S(22), 0, half - S(2), h };
          ::SetTextColor(hdc, !st->IsDark ? pal.TextPrimary : pal.TextSecondary);
          ::DrawTextW(hdc, L"Light", -1, &lrc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

          K7DrawDialogMoon(hdc, half + S(13), cy, S(4), st->IsDark ? pal.Accent : pal.TextSecondary, st->IsDark ? thFill : trackFill);
          RECT rrc = { half + S(21), 0, w - S(3), h };
          ::SetTextColor(hdc, st->IsDark ? pal.TextPrimary : pal.TextSecondary);
          ::DrawTextW(hdc, L"Dark", -1, &rrc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

          ::SelectObject(hdc, oldF);
          ::SelectObject(hdc, ob);
          ::SelectObject(hdc, op);
          ::DeleteObject(thb); ::DeleteObject(thp);
          ::DeleteObject(tb); ::DeleteObject(tp);
          return TRUE;
        }
        else if (dis->CtlID == 1003)
        {
          // Clean Apple checkbox toggle ("Show password")
          const int box = S(16);
          const int bx = 0;
          const int by = (h - box) / 2;
          const COLORREF boxFill = st->ShowPassword ? pal.Accent : pal.Card;
          const COLORREF boxBorder = st->ShowPassword ? pal.Accent : pal.Border;
          HPEN bp = ::CreatePen(PS_SOLID, 1, boxBorder);
          HBRUSH bb = ::CreateSolidBrush(boxFill);
          HPEN op = reinterpret_cast<HPEN>(::SelectObject(hdc, bp));
          HBRUSH ob = reinterpret_cast<HBRUSH>(::SelectObject(hdc, bb));
          ::RoundRect(hdc, bx, by, bx + box, by + box, S(5), S(5));

          if (st->ShowPassword)
          {
            HPEN cp = ::CreatePen(PS_SOLID, S(2), RGB(255, 255, 255));
            ::SelectObject(hdc, cp);
            ::MoveToEx(hdc, bx + S(4), by + S(8), NULL);
            ::LineTo(hdc, bx + S(7), by + S(11));
            ::LineTo(hdc, bx + S(12), by + S(5));
            ::SelectObject(hdc, op);
            ::DeleteObject(cp);
          }

          HFONT oldF = reinterpret_cast<HFONT>(::SelectObject(hdc, st->hLabelFont));
          ::SetBkMode(hdc, TRANSPARENT);
          ::SetTextColor(hdc, pal.TextPrimary);
          RECT trc = { bx + box + S(8), 0, w, h };
          ::DrawTextW(hdc, L"Show password", -1, &trc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

          ::SelectObject(hdc, oldF);
          ::SelectObject(hdc, ob);
          ::SelectObject(hdc, op);
          ::DeleteObject(bb);
          ::DeleteObject(bp);
          return TRUE;
        }
        else if (dis->CtlID == IDOK || dis->CtlID == IDCANCEL)
        {
          const bool isPrimary = (dis->CtlID == IDOK);
          const COLORREF bg = isPrimary
            ? (pressed ? pal.AccentHover : pal.Accent)
            : (pressed ? pal.SecondaryHover : pal.SecondaryBtn);
          const COLORREF fg = isPrimary ? RGB(255, 255, 255) : pal.TextPrimary;
          const COLORREF bd = isPrimary ? bg : (focused ? pal.Accent : pal.Border);

          HPEN bp = ::CreatePen(PS_SOLID, focused ? S(2) : 1, bd);
          HBRUSH bb = ::CreateSolidBrush(bg);
          HPEN op = reinterpret_cast<HPEN>(::SelectObject(hdc, bp));
          HBRUSH ob = reinterpret_cast<HBRUSH>(::SelectObject(hdc, bb));
          const int rad = S(8);
          ::RoundRect(hdc, 1, 1, w - 1, h - 1, rad, rad);

          HFONT oldF = reinterpret_cast<HFONT>(::SelectObject(hdc, st->hBtnFont));
          ::SetBkMode(hdc, TRANSPARENT);
          ::SetTextColor(hdc, fg);
          ::DrawTextW(hdc, isPrimary ? L"Encrypt" : L"Cancel", -1, &rc, DT_CENTER | DT_VCENTER | DT_SINGLELINE);

          ::SelectObject(hdc, oldF);
          ::SelectObject(hdc, ob);
          ::SelectObject(hdc, op);
          ::DeleteObject(bb);
          ::DeleteObject(bp);
          return TRUE;
        }
      }
      break;

    case WM_PAINT:
      if (st)
      {
        PAINTSTRUCT ps;
        HDC hdc = ::BeginPaint(hwnd, &ps);
        RECT cr;
        ::GetClientRect(hwnd, &cr);
        const int w = cr.right - cr.left;
        const int h = cr.bottom - cr.top;
        const CK7AppleColors pal = K7GetApplePalette(st->IsDark);
        auto S = [st](int px) -> int { return ::MulDiv(px, st->Dpi, 96); };

        HDC mem = ::CreateCompatibleDC(hdc);
        HBITMAP bmp = ::CreateCompatibleBitmap(hdc, w, h);
        HBITMAP oldBmp = reinterpret_cast<HBITMAP>(::SelectObject(mem, bmp));

        HBRUSH bgBr = ::CreateSolidBrush(pal.Surface);
        ::FillRect(mem, &cr, bgBr);
        ::DeleteObject(bgBr);

        ::SetBkMode(mem, TRANSPARENT);
        const int m = S(24);
        const int rad = S(9);

        // Header title & subtitle
        HFONT oldF = reinterpret_cast<HFONT>(::SelectObject(mem, st->hTitleFont));
        ::SetTextColor(mem, pal.TextPrimary);
        RECT rcTitle = { m, S(18), w - m - S(130), S(46) };
        ::DrawTextW(mem, st->TitleText.c_str(), -1, &rcTitle, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

        ::SelectObject(mem, st->hSubFont);
        ::SetTextColor(mem, pal.TextSecondary);
        RECT rcHint = { m, S(48), w - m, S(82) };
        ::DrawTextW(mem, st->HintText.c_str(), -1, &rcHint, DT_LEFT | DT_WORDBREAK);

        // Labels
        ::SelectObject(mem, st->hLabelFont);
        ::SetTextColor(mem, pal.TextPrimary);
        RECT rcL1 = { m, st->rcCard1.top - S(22), w - m, st->rcCard1.top - S(4) };
        ::DrawTextW(mem, L"Password", -1, &rcL1, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

        RECT rcL2 = { m, st->rcCard2.top - S(22), w - m, st->rcCard2.top - S(4) };
        ::DrawTextW(mem, L"Confirm password", -1, &rcL2, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

        // Rounded input cards with Apple Blue focus ring
        auto drawInputCard = [&](const RECT &rc, bool isFocused) {
          HPEN pen = ::CreatePen(PS_SOLID, isFocused ? S(2) : 1, isFocused ? pal.Accent : pal.Border);
          HBRUSH br = ::CreateSolidBrush(pal.Card);
          HPEN op = reinterpret_cast<HPEN>(::SelectObject(mem, pen));
          HBRUSH ob = reinterpret_cast<HBRUSH>(::SelectObject(mem, br));
          ::RoundRect(mem, rc.left, rc.top, rc.right, rc.bottom, rad, rad);
          ::SelectObject(mem, ob);
          ::SelectObject(mem, op);
          ::DeleteObject(br);
          ::DeleteObject(pen);
        };
        drawInputCard(st->rcCard1, st->FocusedEdit == 1);
        drawInputCard(st->rcCard2, st->FocusedEdit == 2);

        // Live match status
        if (!st->StatusText.empty())
        {
          ::SelectObject(mem, st->hSubFont);
          COLORREF sc = pal.TextSecondary;
          if (st->StatusKind == 1) sc = pal.SuccessGreen;
          else if (st->StatusKind == 2) sc = pal.ErrorRed;
          ::SetTextColor(mem, sc);
          ::DrawTextW(mem, st->StatusText.c_str(), -1, &st->rcStatus, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
        }

        // Subtle footer hairline
        RECT div = { m, h - S(64), w - m, h - S(63) };
        HBRUSH divBr = ::CreateSolidBrush(pal.Border);
        ::FillRect(mem, &div, divBr);
        ::DeleteObject(divBr);

        ::SelectObject(mem, oldF);
        ::BitBlt(hdc, 0, 0, w, h, mem, 0, 0, SRCCOPY);
        ::SelectObject(mem, oldBmp);
        ::DeleteObject(bmp);
        ::DeleteDC(mem);
        ::EndPaint(hwnd, &ps);
        return 0;
      }
      break;

    case WM_COMMAND:
      if (st)
      {
        const WORD id = LOWORD(wParam);
        const WORD code = HIWORD(wParam);
        if ((id == 1001 || id == 1002) && code == EN_CHANGE)
        {
          K7UpdateLiveMatchStatus(hwnd, st);
          return 0;
        }
        if ((id == 1001 || id == 1002) && (code == EN_SETFOCUS || code == EN_KILLFOCUS))
        {
          if (code == EN_SETFOCUS)
            st->FocusedEdit = (id == 1001) ? 1 : 2;
          else if (st->FocusedEdit == ((id == 1001) ? 1 : 2))
            st->FocusedEdit = 0;
          ::InvalidateRect(hwnd, &st->rcCard1, FALSE);
          ::InvalidateRect(hwnd, &st->rcCard2, FALSE);
          return 0;
        }
        if (id == 1003 && code == BN_CLICKED)
        {
          st->ShowPassword = !st->ShowPassword;
          const WPARAM maskChar = st->ShowPassword ? 0 : static_cast<WPARAM>(0x25CF);
          ::SendMessageW(st->hEdit1, EM_SETPASSWORDCHAR, maskChar, 0);
          ::SendMessageW(st->hEdit2, EM_SETPASSWORDCHAR, maskChar, 0);
          ::InvalidateRect(st->hEdit1, NULL, TRUE);
          ::InvalidateRect(st->hEdit2, NULL, TRUE);
          ::InvalidateRect(st->hShowBtn, NULL, FALSE);
          return 0;
        }
        if (id == 1005 && code == BN_CLICKED)
        {
          st->IsDark = !st->IsDark;
          ::K7UserSetDarkModeEnabled(st->IsDark ? TRUE : FALSE);
          ::K7UserApplyWindowTheme(hwnd);
          K7UpdateEditBrush(st);
          ::RedrawWindow(hwnd, NULL, NULL, RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_FRAME | RDW_UPDATENOW);
          return 0;
        }
        if (id == IDOK)
        {
          const int len1 = ::GetWindowTextLengthW(st->hEdit1);
          const int len2 = ::GetWindowTextLengthW(st->hEdit2);
          std::wstring p1(static_cast<size_t>(len1 > 0 ? len1 : 0) + 1, L'\0');
          std::wstring p2(static_cast<size_t>(len2 > 0 ? len2 : 0) + 1, L'\0');
          if (len1 > 0) ::GetWindowTextW(st->hEdit1, &p1[0], len1 + 1);
          if (len2 > 0) ::GetWindowTextW(st->hEdit2, &p2[0], len2 + 1);
          p1.resize(static_cast<size_t>(len1 > 0 ? len1 : 0));
          p2.resize(static_cast<size_t>(len2 > 0 ? len2 : 0));

          bool valid = false;
          if (p1.empty())
          {
            st->StatusText = L"Password cannot be empty";
            st->StatusKind = 2;
            ::InvalidateRect(hwnd, &st->rcStatus, FALSE);
            ::SetFocus(st->hEdit1);
          }
          else if (p1 != p2)
          {
            st->StatusText = L"Passwords do not match. Please try again";
            st->StatusKind = 2;
            ::InvalidateRect(hwnd, &st->rcStatus, FALSE);
            ::SetWindowTextW(st->hEdit2, L"");
            ::SetFocus(st->hEdit2);
          }
          else
          {
            if (st->OutPassword)
              *(st->OutPassword) = p1.c_str();
            valid = true;
          }

          if (!p1.empty()) ::SecureZeroMemory(&p1[0], p1.size() * sizeof(wchar_t));
          if (!p2.empty()) ::SecureZeroMemory(&p2[0], p2.size() * sizeof(wchar_t));

          if (valid)
          {
            ::SetWindowTextW(st->hEdit1, L"");
            ::SetWindowTextW(st->hEdit2, L"");
            st->Accepted = true;
            st->Running = false;
            ::DestroyWindow(hwnd);
          }
          return 0;
        }
        if (id == IDCANCEL)
        {
          ::SetWindowTextW(st->hEdit1, L"");
          ::SetWindowTextW(st->hEdit2, L"");
          st->Accepted = false;
          st->Running = false;
          ::DestroyWindow(hwnd);
          return 0;
        }
      }
      break;

    case WM_CLOSE:
      if (st)
      {
        ::SetWindowTextW(st->hEdit1, L"");
        ::SetWindowTextW(st->hEdit2, L"");
        st->Accepted = false;
        st->Running = false;
      }
      ::DestroyWindow(hwnd);
      return 0;

    case WM_DESTROY:
      if (st)
        st->Running = false;
      return 0;
  }

  return ::DefWindowProcW(hwnd, msg, wParam, lParam);
}

static bool K7ShowConfirmPasswordDialog(const wchar_t *title, const wchar_t *hintText, UString &outPassword)
{
  const wchar_t *kClassName = L"NanaZipK7ConfirmPassDlg";
  WNDCLASSEXW wc;
  ::ZeroMemory(&wc, sizeof(wc));
  wc.cbSize = sizeof(wc);
  wc.lpfnWndProc = K7ConfirmPassWndProc;
  wc.hInstance = ::GetModuleHandleW(NULL);
  wc.hCursor = ::LoadCursorW(NULL, IDC_ARROW);
  wc.lpszClassName = kClassName;
  ::RegisterClassExW(&wc);

  HDC screenDc = ::GetDC(NULL);
  const int dpi = screenDc ? ::GetDeviceCaps(screenDc, LOGPIXELSY) : 96;
  if (screenDc) ::ReleaseDC(NULL, screenDc);
  auto S = [dpi](int px) -> int { return ::MulDiv(px, dpi, 96); };

  const int clientW = S(448);
  const int clientH = S(326);
  const DWORD style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU;
  const DWORD exStyle = WS_EX_DLGMODALFRAME | WS_EX_TOPMOST;

  RECT rc = { 0, 0, clientW, clientH };
  ::AdjustWindowRectEx(&rc, style, FALSE, exStyle);
  const int winW = rc.right - rc.left;
  const int winH = rc.bottom - rc.top;

  POINT pt = { 0, 0 };
  ::GetCursorPos(&pt);
  MONITORINFO mi;
  ::ZeroMemory(&mi, sizeof(mi));
  mi.cbSize = sizeof(mi);
  int posX = CW_USEDEFAULT;
  int posY = CW_USEDEFAULT;
  HMONITOR hMon = ::MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY);
  if (hMon && ::GetMonitorInfoW(hMon, &mi))
  {
    posX = mi.rcWork.left + ((mi.rcWork.right - mi.rcWork.left) - winW) / 2;
    posY = mi.rcWork.top + ((mi.rcWork.bottom - mi.rcWork.top) - winH) / 2;
  }

  CK7ConfirmPassDlgState state;
  state.ShowPassword = true;
  ::ZeroMemory(&state, sizeof(state));
  state.TitleText = title;
  state.HintText = hintText;
  state.Dpi = dpi;
  state.IsDark = (::K7UserIsDarkModeEnabled() != FALSE);
  state.Running = true;
  state.OutPassword = &outPassword;

  state.hTitleFont = ::CreateFontW(-S(19), 0, 0, 0, FW_SEMIBOLD, FALSE, FALSE, FALSE, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH | FF_SWISS, L"Segoe UI");
  state.hSubFont   = ::CreateFontW(-S(12), 0, 0, 0, FW_NORMAL,   FALSE, FALSE, FALSE, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH | FF_SWISS, L"Segoe UI");
  state.hLabelFont = ::CreateFontW(-S(13), 0, 0, 0, FW_SEMIBOLD, FALSE, FALSE, FALSE, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH | FF_SWISS, L"Segoe UI");
  state.hInputFont = ::CreateFontW(-S(14), 0, 0, 0, FW_NORMAL,   FALSE, FALSE, FALSE, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH | FF_SWISS, L"Segoe UI");
  state.hBtnFont   = ::CreateFontW(-S(13), 0, 0, 0, FW_SEMIBOLD, FALSE, FALSE, FALSE, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, DEFAULT_PITCH | FF_SWISS, L"Segoe UI");
  K7UpdateEditBrush(&state);

  const int m = S(24);
  const int cw = clientW - m * 2;
  const int cardH = S(36);
  state.rcCard1  = { m, S(110), m + cw, S(110) + cardH };
  state.rcCard2  = { m, S(178), m + cw, S(178) + cardH };
  state.rcStatus = { m, S(222), m + cw - S(130), S(244) };

  HWND hwnd = ::CreateWindowExW(
      exStyle, kClassName, title, style,
      posX, posY, winW, winH,
      NULL, NULL, wc.hInstance, &state);
  if (!hwnd)
    return false;

  ::K7UserApplyWindowTheme(hwnd);

  const int padX = S(11);
  const int editH = S(20);
  const int padY = (cardH - editH) / 2;

  state.hEdit1 = ::CreateWindowExW(0, L"EDIT", L"",
      WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL ,
      state.rcCard1.left + padX, state.rcCard1.top + padY, cw - padX * 2, editH,
      hwnd, reinterpret_cast<HMENU>(static_cast<INT_PTR>(1001)), wc.hInstance, NULL);

  state.hEdit2 = ::CreateWindowExW(0, L"EDIT", L"",
      WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL ,
      state.rcCard2.left + padX, state.rcCard2.top + padY, cw - padX * 2, editH,
      hwnd, reinterpret_cast<HMENU>(static_cast<INT_PTR>(1002)), wc.hInstance, NULL);

  state.hShowBtn = ::CreateWindowExW(0, L"BUTTON", L"Show password",
      WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW,
      clientW - m - S(124), S(221), S(124), S(24),
      hwnd, reinterpret_cast<HMENU>(static_cast<INT_PTR>(1003)), wc.hInstance, NULL);

  state.hThemeBtn = ::CreateWindowExW(0, L"BUTTON", L"Theme",
      WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW,
      clientW - m - S(118), S(18), S(118), S(28),
      hwnd, reinterpret_cast<HMENU>(static_cast<INT_PTR>(1005)), wc.hInstance, NULL);

  const int btnW = S(98);
  const int btnH = S(34);
  const int btnY = clientH - S(48);

  state.hCancelBtn = ::CreateWindowExW(0, L"BUTTON", L"Cancel",
      WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW,
      clientW - m - btnW * 2 - S(10), btnY, btnW, btnH,
      hwnd, reinterpret_cast<HMENU>(static_cast<INT_PTR>(IDCANCEL)), wc.hInstance, NULL);

  state.hOkBtn = ::CreateWindowExW(0, L"BUTTON", L"Encrypt",
      WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW,
      clientW - m - btnW, btnY, btnW, btnH,
      hwnd, reinterpret_cast<HMENU>(static_cast<INT_PTR>(IDOK)), wc.hInstance, NULL);

  ::SendMessageW(state.hEdit1, WM_SETFONT, reinterpret_cast<WPARAM>(state.hInputFont), TRUE);
  ::SendMessageW(state.hEdit2, WM_SETFONT, reinterpret_cast<WPARAM>(state.hInputFont), TRUE);
  ::SendMessageW(state.hEdit1, EM_SETPASSWORDCHAR, 0, 0);
  ::SendMessageW(state.hEdit2, EM_SETPASSWORDCHAR, 0, 0);

  ::ShowWindow(hwnd, SW_SHOW);
  ::UpdateWindow(hwnd);
  ::SetForegroundWindow(hwnd);
  ::SetFocus(state.hEdit1);

  MSG msg;
  while (state.Running && ::GetMessageW(&msg, NULL, 0, 0) > 0)
  {
    if (!::IsDialogMessageW(hwnd, &msg))
    {
      ::TranslateMessage(&msg);
      ::DispatchMessageW(&msg);
    }
  }

  if (state.hInputBrush) ::DeleteObject(state.hInputBrush);
  if (state.hTitleFont)  ::DeleteObject(state.hTitleFont);
  if (state.hSubFont)    ::DeleteObject(state.hSubFont);
  if (state.hLabelFont)  ::DeleteObject(state.hLabelFont);
  if (state.hInputFont)  ::DeleteObject(state.hInputFont);
  if (state.hBtnFont)    ::DeleteObject(state.hBtnFont);

  return state.Accepted;
}
// **************** NanaZip Apple-Style Password-Archive Helpers End ****************

using namespace NWindows;

#ifdef Z7_EXTERNAL_CODECS
extern
const CExternalCodecs *g_ExternalCodecs_Ptr;
const CExternalCodecs *g_ExternalCodecs_Ptr;
#endif

extern
HINSTANCE g_hInstance;
HINSTANCE g_hInstance;
extern
bool g_DisableUserQuestions;
bool g_DisableUserQuestions;

#ifndef UNDER_CE

#if !defined(Z7_WIN32_WINNT_MIN) || Z7_WIN32_WINNT_MIN < 0x0500  // win2000
#define Z7_USE_DYN_ComCtl32Version
#endif

#ifdef Z7_USE_DYN_ComCtl32Version
Z7_DIAGNOSTIC_IGNORE_CAST_FUNCTION

extern
DWORD g_ComCtl32Version;
DWORD g_ComCtl32Version;

static DWORD GetDllVersion(LPCTSTR dllName)
{
  DWORD dwVersion = 0;
  const HMODULE hmodule = LoadLibrary(dllName);
  if (hmodule)
  {
    const
     DLLGETVERSIONPROC f_DllGetVersion = Z7_GET_PROC_ADDRESS(
     DLLGETVERSIONPROC, hmodule,
    "DllGetVersion");
    if (f_DllGetVersion)
    {
      DLLVERSIONINFO dvi;
      ZeroMemory(&dvi, sizeof(dvi));
      dvi.cbSize = sizeof(dvi);
      const HRESULT hr = (*f_DllGetVersion)(&dvi);
      if (SUCCEEDED(hr))
        dwVersion = (DWORD)MAKELONG(dvi.dwMinorVersion, dvi.dwMajorVersion);
    }
    FreeLibrary(hmodule);
  }
  return dwVersion;
}

#endif
#endif

extern
bool g_LVN_ITEMACTIVATE_Support;
bool g_LVN_ITEMACTIVATE_Support = true;

DECLARE_AND_SET_CLIENT_VERSION_VAR

static void ErrorMessage(LPCWSTR message)
{
  if (!g_DisableUserQuestions)
    // **************** NanaZip Modification Start ****************
    //MessageBoxW(NULL, message, L"7-Zip", MB_ICONERROR | MB_OK);
    MessageBoxW(NULL, message, L"bzip", MB_ICONERROR | MB_OK);
    // **************** NanaZip Modification End ****************
}

static void ErrorMessage(const char *s)
{
  ErrorMessage(GetUnicodeString(s));
}

static void ErrorLangMessage(UINT resourceID)
{
  ErrorMessage(LangString(resourceID));
}

// **************** NanaZip Modification Start ****************
//static const char* const kNoFormats = "7-Zip cannot find the code that works with archives.";
static const char* const kNoFormats = "NanaZip cannot find the code that works with archives.";
// **************** NanaZip Modification End ****************

static int ShowMemErrorMessage()
{
  ErrorLangMessage(IDS_MEM_ERROR);
  return NExitCode::kMemoryError;
}

static int ShowSysErrorMessage(HRESULT errorCode)
{
  if (errorCode == E_OUTOFMEMORY)
    return ShowMemErrorMessage();
  ErrorMessage(HResultToMessage(errorCode));
  return NExitCode::kFatalError;
}

static void ThrowException_if_Error(HRESULT res)
{
  if (res != S_OK)
    throw CSystemException(res);
}

static int Main2()
{
  UStringVector commandStrings;
  NCommandLineParser::SplitCommandLine(GetCommandLineW(), commandStrings);

  #ifndef UNDER_CE
  if (commandStrings.Size() > 0)
    commandStrings.Delete(0);
  #endif
  if (commandStrings.Size() == 0)
  {
    // **************** NanaZip Modification Start ****************
    //MessageBoxW(NULL, L"Specify command", L"7-Zip", 0);
    MessageBoxW(NULL, L"Specify command", L"bzip", 0);
    // **************** NanaZip Modification End ****************
    return 0;
  }

  ::K7UserInitializeDarkModeSupport();

  // **************** NanaZip Custom Password-Archive Mode Start ****************
  bool k7CustomPassMode = false;
  bool k7NestedZipMode = false;
  UString k7CustomPassword;
  UString k7FinalOutArchive;
  UString k7TempDir;
  UString k7InnerZipPath;

  if (commandStrings.Size() >= 2 &&
      (::wcscmp(commandStrings[0], L"--k7-7z-pass") == 0 ||
       ::wcscmp(commandStrings[0], L"--k7-zip-pass") == 0))
  {
    const bool isZip = (::wcscmp(commandStrings[0], L"--k7-zip-pass") == 0);
    UString targetPath = commandStrings[1];
    while (targetPath.Len() > 3 && (targetPath.Back() == L'\\' || targetPath.Back() == L'/'))
      targetPath.DeleteBack();

    if (!K7ShowConfirmPasswordDialog(
          isZip ? L"ZIP with Password" : L"7-Zip with Password",
          isZip
            ? L"Enter password twice. Files are wrapped in an encrypted ZIP so names stay hidden."
            : L"Enter password twice. Archive headers will be encrypted so filenames stay hidden.",
          k7CustomPassword))
    {
      return 0;
    }

    k7CustomPassMode = true;
    if (!isZip)
    {
      k7FinalOutArchive = K7MakeUniqueArchivePath(targetPath, L".7z");
      commandStrings.Clear();
      commandStrings.Add(UString(L"a"));
      commandStrings.Add(UString(L"-t7z"));
      commandStrings.Add(UString(L"-mhe=on"));
      commandStrings.Add(k7FinalOutArchive);
      commandStrings.Add(targetPath);
    }
    else
    {
      k7NestedZipMode = true;
      k7FinalOutArchive = K7MakeUniqueArchivePath(targetPath, L".zip");
      if (!K7CreateTempWorkDir(k7TempDir))
      {
        K7WipeUString(k7CustomPassword);
        throw CSystemException(E_FAIL);
      }
      k7InnerZipPath = k7TempDir;
      k7InnerZipPath += L"\\content.zip";

      commandStrings.Clear();
      commandStrings.Add(UString(L"a"));
      commandStrings.Add(UString(L"-tzip"));
      commandStrings.Add(k7InnerZipPath);
      commandStrings.Add(targetPath);
    }
  }

  struct CK7PassCleanupGuard
  {
    UString &Pwd;
    UString &TempDir;
    UString &InnerZip;
    ~CK7PassCleanupGuard()
    {
      K7WipeUString(Pwd);
      if (!InnerZip.IsEmpty())
        ::DeleteFileW(InnerZip);
      if (!TempDir.IsEmpty())
        ::RemoveDirectoryW(TempDir);
    }
  } k7CleanupGuard{ k7CustomPassword, k7TempDir, k7InnerZipPath };
  // **************** NanaZip Custom Password-Archive Mode End ****************

  CArcCmdLineOptions options;
  CArcCmdLineParser parser;

  parser.Parse1(commandStrings, options);
  g_DisableUserQuestions = options.YesToAll;
  parser.Parse2(options);

  #ifndef Z7_NO_CRYPTO
  if (k7CustomPassMode && !k7NestedZipMode)
  {
    options.PasswordEnabled = true;
    options.Password = k7CustomPassword;
  }
  #endif

  CREATE_CODECS_OBJECT

  codecs->CaseSensitive_Change = options.CaseSensitive_Change;
  codecs->CaseSensitive = options.CaseSensitive;
  ThrowException_if_Error(codecs->Load());
  Codecs_AddHashArcHandler(codecs);

  #ifdef Z7_EXTERNAL_CODECS
  {
#if defined(__clang__) && __clang_major__ >= 23
    // stack memory associated with local variable '_externalCodecs' escapes
    // to the global variable 'g_ExternalCodecs_Ptr' which will dangle
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wlifetime-safety-dangling-global"
#endif
    g_ExternalCodecs_Ptr = &_externalCodecs;
#if defined(__clang__) && __clang_major__ >= 23
#pragma GCC diagnostic pop
#endif
    UString s;
    codecs->GetCodecsErrorMessage(s);
    if (!s.IsEmpty())
    {
      if (!g_DisableUserQuestions)
        // **************** NanaZip Modification Start ****************
        //MessageBoxW(NULL, s, L"7-Zip", MB_ICONERROR);
        MessageBoxW(NULL, s, L"bzip", MB_ICONERROR);
        // **************** NanaZip Modification End ****************
    }
  }
  #endif

  const bool isExtractGroupCommand = options.Command.IsFromExtractGroup();

  if (codecs->Formats.Size() == 0 &&
        (isExtractGroupCommand

        || options.Command.IsFromUpdateGroup()))
  {
    #ifdef Z7_EXTERNAL_CODECS
    if (!codecs->MainDll_ErrorPath.IsEmpty())
    {
      // **************** NanaZip Modification Start ****************
      //UString s ("7-Zip cannot load module: ");
      UString s("bzip cannot load module: ");
      // **************** NanaZip Modification End ****************
      s += fs2us(codecs->MainDll_ErrorPath);
      throw s;
    }
    #endif
    throw kNoFormats;
  }

  CObjectVector<COpenType> formatIndices;
  if (!ParseOpenTypes(*codecs, options.ArcType, formatIndices))
  {
    ErrorLangMessage(IDS_UNSUPPORTED_ARCHIVE_TYPE);
    return NExitCode::kFatalError;
  }

  CIntVector excludedFormats;
  FOR_VECTOR (k, options.ExcludedArcTypes)
  {
    CIntVector tempIndices;
    if (!codecs->FindFormatForArchiveType(options.ExcludedArcTypes[k], tempIndices)
        || tempIndices.Size() != 1)
    {
      ErrorLangMessage(IDS_UNSUPPORTED_ARCHIVE_TYPE);
      return NExitCode::kFatalError;
    }
    excludedFormats.AddToUniqueSorted(tempIndices[0]);
    // excludedFormats.Sort();
  }

  #ifdef Z7_EXTERNAL_CODECS
  if (isExtractGroupCommand
      || options.Command.IsFromUpdateGroup()
      || options.Command.CommandType == NCommandType::kHash
      || options.Command.CommandType == NCommandType::kBenchmark)
    ThrowException_if_Error(_externalCodecs.Load());
  #endif

  if (options.Command.CommandType == NCommandType::kBenchmark)
  {
    HRESULT res = Benchmark(
        EXTERNAL_CODECS_VARS_L
        options.Properties,
        options.NumIterations_Defined ?
          options.NumIterations :
          k_NumBenchIterations_Default);
    /*
    if (res == S_FALSE)
    {
      stdStream << "\nDecoding Error\n";
      return NExitCode::kFatalError;
    }
    */
    ThrowException_if_Error(res);
  }
  else if (isExtractGroupCommand)
  {
    UStringVector ArchivePathsSorted;
    UStringVector ArchivePathsFullSorted;

    CExtractCallbackImp *ecs = new CExtractCallbackImp;
    CMyComPtr<IFolderArchiveExtractCallback> extractCallback = ecs;

    #ifndef Z7_NO_CRYPTO
    ecs->PasswordIsDefined = options.PasswordEnabled;
    ecs->Password = options.Password;
    #endif

    ecs->Init();

    CExtractOptions eo;
    (CExtractOptionsBase &)eo = options.ExtractOptions;
    eo.StdInMode = options.StdInMode;
    eo.StdOutMode = options.StdOutMode;
    eo.YesToAll = options.YesToAll;
    ecs->YesToAll = options.YesToAll;
    eo.TestMode = options.Command.IsTestCommand();
    ecs->TestMode = eo.TestMode;
    // **************** NanaZip Modification Start ****************
    eo.OpenFolder = options.OpenFolder;
    // **************** NanaZip Modification End ****************

    #ifndef Z7_SFX
    eo.Properties = options.Properties;
    #endif

    bool messageWasDisplayed = false;

    #ifndef Z7_SFX
    CHashBundle hb;
    CHashBundle *hb_ptr = NULL;

    if (!options.HashMethods.IsEmpty())
    {
      hb_ptr = &hb;
      ThrowException_if_Error(hb.SetMethods(EXTERNAL_CODECS_VARS_L options.HashMethods));
    }
    #endif

    {
      CDirItemsStat st;
      HRESULT hresultMain = EnumerateDirItemsAndSort(
          options.arcCensor,
          NWildcard::k_RelatPath,
          UString(), // addPathPrefix
          ArchivePathsSorted,
          ArchivePathsFullSorted,
          st,
          NULL // &scan: change it!!!!
          );
      if (hresultMain != S_OK)
      {
        /*
        if (hresultMain != E_ABORT && messageWasDisplayed)
          return NExitCode::kFatalError;
        */
        throw CSystemException(hresultMain);
      }
    }

    ecs->MultiArcMode = (ArchivePathsSorted.Size() > 1);

    HRESULT result = ExtractGUI(
          // EXTERNAL_CODECS_VARS_L
          codecs,
          formatIndices, excludedFormats,
          ArchivePathsSorted,
          ArchivePathsFullSorted,
          options.Censor.Pairs.Front().Head,
          eo,
          #ifndef Z7_SFX
          hb_ptr,
          #endif
          options.ShowDialog, messageWasDisplayed, ecs);
    if (result != S_OK)
    {
      if (result != E_ABORT && messageWasDisplayed)
        return NExitCode::kFatalError;
      throw CSystemException(result);
    }
    if (!ecs->IsOK())
      return NExitCode::kFatalError;
    // **************** NanaZip Modification Start ****************
    else if (eo.OpenFolder.Val) {
      ShellExecuteW(NULL, NULL, ecs->Stat.OutDir, NULL, NULL, SW_SHOWNORMAL);
    }
    // **************** NanaZip Modification End ****************
  }
  else if (options.Command.IsFromUpdateGroup())
  {
    #ifndef Z7_NO_CRYPTO
    bool passwordIsDefined = options.PasswordEnabled && !options.Password.IsEmpty();
    #endif

    CUpdateCallbackGUI callback;
    // callback.EnablePercents = options.EnablePercents;

    #ifndef Z7_NO_CRYPTO
    callback.PasswordIsDefined = passwordIsDefined;
    callback.AskPassword = options.PasswordEnabled && options.Password.IsEmpty();
    callback.Password = options.Password;
    #endif

    // callback.StdOutMode = options.UpdateOptions.StdOutMode;
    callback.Init();

    if (!options.UpdateOptions.InitFormatIndex(codecs, formatIndices, options.ArchiveName) ||
        !options.UpdateOptions.SetArcPath(codecs, options.ArchiveName))
    {
      ErrorLangMessage(IDS_UPDATE_NOT_SUPPORTED);
      return NExitCode::kFatalError;
    }
    bool messageWasDisplayed = false;
    HRESULT result = UpdateGUI(
        codecs, formatIndices,
        options.ArchiveName,
        options.Censor,
        options.UpdateOptions,
        options.ShowDialog,
        messageWasDisplayed,
        &callback);

    if (result != S_OK)
    {
      if (result != E_ABORT && messageWasDisplayed)
        return NExitCode::kFatalError;
      throw CSystemException(result);
    }
    if (callback.FailedFiles.Size() > 0)
    {
      if (!messageWasDisplayed)
        throw CSystemException(E_FAIL);
      return NExitCode::kWarning;
    }

    if (k7NestedZipMode)
    {
      UStringVector outerCmd;
      outerCmd.Add(UString(L"a"));
      outerCmd.Add(UString(L"-tzip"));
      outerCmd.Add(UString(L"-mx=0"));
      outerCmd.Add(UString(L"-mem=AES256"));
      outerCmd.Add(k7FinalOutArchive);
      outerCmd.Add(k7InnerZipPath);

      CArcCmdLineOptions outerOptions;
      CArcCmdLineParser outerParser;
      outerParser.Parse1(outerCmd, outerOptions);
      outerParser.Parse2(outerOptions);

      CObjectVector<COpenType> outerFormatIndices;
      if (!ParseOpenTypes(*codecs, outerOptions.ArcType, outerFormatIndices))
      {
        ErrorLangMessage(IDS_UNSUPPORTED_ARCHIVE_TYPE);
        return NExitCode::kFatalError;
      }

      CUpdateCallbackGUI outerCallback;
      #ifndef Z7_NO_CRYPTO
      outerCallback.PasswordIsDefined = true;
      outerCallback.AskPassword = false;
      outerCallback.Password = k7CustomPassword;
      #endif
      outerCallback.Init();

      if (!outerOptions.UpdateOptions.InitFormatIndex(codecs, outerFormatIndices, outerOptions.ArchiveName) ||
          !outerOptions.UpdateOptions.SetArcPath(codecs, outerOptions.ArchiveName))
      {
        ErrorLangMessage(IDS_UPDATE_NOT_SUPPORTED);
        return NExitCode::kFatalError;
      }

      bool outerMessageWasDisplayed = false;
      HRESULT outerResult = UpdateGUI(
          codecs, outerFormatIndices,
          outerOptions.ArchiveName,
          outerOptions.Censor,
          outerOptions.UpdateOptions,
          false,
          outerMessageWasDisplayed,
          &outerCallback);

      if (outerResult != S_OK)
      {
        if (outerResult != E_ABORT && outerMessageWasDisplayed)
          return NExitCode::kFatalError;
        throw CSystemException(outerResult);
      }
      if (outerCallback.FailedFiles.Size() > 0)
      {
        if (!outerMessageWasDisplayed)
          throw CSystemException(E_FAIL);
        return NExitCode::kWarning;
      }
    }
  }
  else if (options.Command.CommandType == NCommandType::kHash)
  {
    bool messageWasDisplayed = false;
    HRESULT result = HashCalcGUI(EXTERNAL_CODECS_VARS_L
        options.Censor, options.HashOptions, messageWasDisplayed);

    if (result != S_OK)
    {
      if (result != E_ABORT && messageWasDisplayed)
        return NExitCode::kFatalError;
      throw CSystemException(result);
    }
    /*
    if (callback.FailedFiles.Size() > 0)
    {
      if (!messageWasDisplayed)
        throw CSystemException(E_FAIL);
      return NExitCode::kWarning;
    }
    */
  }
  else
  {
    throw "Unsupported command";
  }
  return 0;
}

#if defined(_UNICODE) && !defined(_WIN64) && !defined(UNDER_CE)
#define NT_CHECK_FAIL_ACTION ErrorMessage("Unsupported Windows version"); return NExitCode::kFatalError;
#endif

// **************** NanaZip Modification Start ****************
#include <K7Base.h>
#include <K7User.h>
#include <NanaZip.Modern.h>

void NanaZipInitialize()
{
    if (MO_RESULT_SUCCESS_OK != ::K7BaseInitialize())
    {
        ::ErrorMessage(L"K7BaseInitialize Failed");
        ::ExitProcess(1);
    }

    if (MO_RESULT_SUCCESS_OK != ::K7UserInitializeDarkModeSupport())
    {
        ::ErrorMessage(L"K7UserInitializeDarkModeSupport Failed");
    }

    if (MO_RESULT_SUCCESS_OK != ::K7BaseDisableDynamicCodeGeneration())
    {
        ::ErrorMessage(L"K7BaseDisableDynamicCodeGeneration Failed");
    }

    if (MO_RESULT_SUCCESS_OK != ::K7BaseDisableChildProcessCreation())
    {
        ::ErrorMessage(L"K7BaseDisableChildProcessCreation Failed");
    }

    ::K7ModernInitialize();
}
// **************** NanaZip Modification End ****************

int APIENTRY WinMain(HINSTANCE  hInstance, HINSTANCE /* hPrevInstance */,
  #ifdef UNDER_CE
  LPWSTR
  #else
  LPSTR
  #endif
  /* lpCmdLine */, int /* nCmdShow */)
{
  // **************** NanaZip Modification Start ****************
  ::NanaZipInitialize();
  // **************** NanaZip Modification End ****************

  g_hInstance = hInstance;

  #ifdef _WIN32
  NT_CHECK
  #endif

  InitCommonControls();

#ifdef Z7_USE_DYN_ComCtl32Version
  g_ComCtl32Version = ::GetDllVersion(TEXT("comctl32.dll"));
  g_LVN_ITEMACTIVATE_Support = (g_ComCtl32Version >= MAKELONG(71, 4));
#endif

  // OleInitialize is required for ProgressBar in TaskBar.
  #ifndef UNDER_CE
  OleInitialize(NULL);
  #endif

  #ifdef Z7_LANG
  LoadLangOneTime();
  #endif

  // setlocale(LC_COLLATE, ".ACP");
  try
  {
    #ifdef _WIN32
    My_SetDefaultDllDirectories();
    #endif

    return Main2();
  }
  catch(const CNewException &)
  {
    return ShowMemErrorMessage();
  }
  catch(const CMessagePathException &e)
  {
    ErrorMessage(e);
    return NExitCode::kUserError;
  }
  catch(const CSystemException &systemError)
  {
    if (systemError.ErrorCode == E_ABORT)
      return NExitCode::kUserBreak;
    return ShowSysErrorMessage(systemError.ErrorCode);
  }
  catch(const UString &s)
  {
    ErrorMessage(s);
    return NExitCode::kFatalError;
  }
  catch(const AString &s)
  {
    ErrorMessage(s);
    return NExitCode::kFatalError;
  }
  catch(const wchar_t *s)
  {
    ErrorMessage(s);
    return NExitCode::kFatalError;
  }
  catch(const char *s)
  {
    ErrorMessage(s);
    return NExitCode::kFatalError;
  }
  catch(int v)
  {
    AString e ("Error: ");
    e.Add_UInt32((unsigned)v);
    ErrorMessage(e);
    return NExitCode::kFatalError;
  }
  catch(...)
  {
    ErrorMessage("Unknown error");
    return NExitCode::kFatalError;
  }
}
