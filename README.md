# bzip

**Smart Password Vault & Minimalist Windows Archive Manager**  
A focused, performance-first fork of [NanaZip](https://github.com/M2Team/NanaZip) (derived from [7-Zip](https://www.7-zip.org/)).

[![Latest Release](https://img.shields.io/github/v/release/brouzb/bzip?style=flat-square&color=2563eb)](https://github.com/brouzb/bzip/releases/latest)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-334155?style=flat-square)](#download--installation)
[![License](https://img.shields.io/badge/license-MIT%20%2F%20LGPL-475569?style=flat-square)](License.md)
[![Downloads](https://img.shields.io/github/downloads/brouzb/bzip/total?style=flat-square&color=0f766e)](https://github.com/brouzb/bzip/releases)

Working with password-protected archives every day usually means digging through notes, browser history, or chat logs for forgotten passwords—and fighting decades-old Win32 archive UI quirks. **bzip** builds on NanaZip's modern codec engine and security foundation to eliminate forgotten-password friction and fix everyday Windows archive workflows, while staying lightweight enough to run smoothly even on legacy hardware.

---

## Why bzip?

| Feature | Stock 7-Zip | NanaZip | **bzip** |
| :--- | :---: | :---: | :---: |
| Modern codecs (Zstd, Brotli, LZ4, LZ5, BLAKE3) | No | Yes | **Yes** |
| Local DPAPI-encrypted Password Vault & auto-unlock | No | No | **Yes (30s, all formats)** |
| Show Password enabled by default + zero-click retry | No | No | **Yes** |
| WinRAR-style Drag & Drop to external apps (Rhino, Blender, Photoshop) | Breaks | Breaks | **Fixed** |
| Instant Light / Dark mode toggle (no restart) | No | System-only | **Yes** |
| Smart UAC elevation for `C:\Program Files\` | Manual | Manual | **Automatic prompt** |
| Traditional standalone installer (no Microsoft Store / MSIX) | Yes | MSIX-first | **Yes (Inno Setup)** |

---

## Key Features

### Smart Password Vault & 30-Second Auto-Unlock
- **Format-agnostic vault:** Any verified password that unlocks a `.rar`, `.7z`, `.zip`, or other encrypted archive is stored once and automatically reused across all archive formats.
- **Frequency-ranked probing:** Saved passwords are tested automatically in order of highest success count (tie-broken by most recent use) for up to **30 seconds** (configurable in *Tools -> Options*).
- **30 built-in common passwords:** Includes 30 widely used default archive passwords tested as a fallback layer *after* your own saved passwords—strictly deduplicated, with only verified successful passwords ever recorded.
- **Optimized for Solid `.7z` & large files:** Selects the lowest-index encrypted file for Solid `.7z` blocks and caps verification on large files (>32 MB) to avoid double decompression.

### Effortless Password Entry & Instant Retry
- **Show Password on by default** across unlock, extract, compress, and right-click quick-encrypt dialogs, with immediate keyboard focus inside the input field.
- **Zero-click wrong-password retry:** Entering an incorrect password immediately re-focuses the input box with `Wrong password. Try again:`—no error popup to dismiss and no restarting extraction.

### WinRAR-Style Drag & Drop
- Fixes the classic 7-Zip/NanaZip issue where dragging files directly from an archive into external applications (such as **Rhinoceros 3D**, Blender, or Photoshop) fails because the temporary directory is deleted before the target app reads the file.
- Temporary extraction folders are preserved until bzip closes, then cleaned up automatically.

### Minimalist Native Win32 UI & Quality-of-Life Fixes
- High-DPI vector toolbar with automatic button sizing and an integrated **Sun / Moon live theme toggle**.
- Consistent dark-mode styling across Win32 controls and dialogs, while keeping native Windows file/folder pickers clean and readable.
- **Smart UAC Elevation:** Detects `Access is denied` when extracting to protected directories (e.g., `C:\Program Files\`) and offers one-click elevated extraction without forcing the main app to run permanently as Administrator (preserving Explorer Drag & Drop).
- Fixed dialog Z-order (progress and error dialogs stay above the main window), clean off-screen taskbar thumbnails, and the upstream NanaZip 7.0.1935.0 Windows 11 ComboBox selection fix.

---

## Download & Installation

Download the latest release from the [Releases](https://github.com/brouzb/bzip/releases/latest) page:

- **`bzip_Setup_1.3.0.exe`** — Standalone Windows 10/11 (x64) installer
- **`SHA256SUMS.txt`** — SHA-256 verification checksum

Verify integrity in PowerShell before installing:

```powershell
Get-FileHash .\bzip_Setup_1.3.0.exe -Algorithm SHA256
```

---

## Security & Privacy

- **100% local & offline:** No telemetry, no analytics, no network requests.
- **OS-level vault encryption:** Stored passwords are encrypted per-user using the Windows Data Protection API (**DPAPI** / `CryptProtectData`) inside `%LOCALAPPDATA%\NanaZip\SmartPasswordVault.dat`.
- **Memory hygiene:** Candidate password buffers are wiped with `SecureZeroMemory` immediately after probing.
- **One-click vault reset:** Clear all saved passwords or adjust the auto-probe timeout anytime under *Tools -> Options*.

---

## Building from Source

### Prerequisites
- Windows 10/11 (x64)
- **Visual Studio 2022** (or newer) with the **Desktop development with C++** workload
- **Inno Setup 6** (for packaging `bzip_Setup_*.exe`)

### Build Steps

1. Open an **x64 Native Tools Command Prompt for VS** in the repository root.
2. Build the core libraries and binaries:

```bat
MSBuild -m K7Base\K7Base.vcxproj -p:Configuration=Release;Platform=x64;PreferredToolArchitecture=x64;NanaZipBuildPreviewRelease=false;NanaZipDisableModern=true
MSBuild -m K7User\K7User.vcxproj -p:Configuration=Release;Platform=x64;PreferredToolArchitecture=x64;NanaZipBuildPreviewRelease=false;NanaZipDisableModern=true
MSBuild -m NanaZip.UI.Classic\NanaZip.vcxproj -p:Configuration=Release;Platform=x64;PreferredToolArchitecture=x64;NanaZipBuildPreviewRelease=false;NanaZipDisableModern=true
MSBuild -m NanaZip.Universal\NanaZip.Universal.Windows.vcxproj -p:Configuration=Release;Platform=x64;PreferredToolArchitecture=x64;NanaZipBuildPreviewRelease=false;NanaZipDisableModern=true
MSBuild -m NanaZip.Universal\NanaZip.Universal.Console.vcxproj -p:Configuration=Release;Platform=x64;PreferredToolArchitecture=x64;NanaZipBuildPreviewRelease=false;NanaZipDisableModern=true
```

3. Build the standalone installer:

```bat
ISCC.exe NanaZip.Installer\bzip.Installer.iss /DRepoRoot=%CD% /OOutput\Release
```

---

## Upstream Attribution & License

**bzip** is an open-source derivative fork of:
- **[NanaZip](https://github.com/M2Team/NanaZip)** by Kenji Mouri / M2-Team (MIT License)
- **[7-Zip](https://www.7-zip.org/)** by Igor Pavlov (GNU LGPL + unRAR restriction)

All original copyright notices and license terms are preserved in [`License.md`](License.md).