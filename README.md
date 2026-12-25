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
| Local DPAPI-encrypted Password Vault & 30s auto-unlock | No | No | **Yes (all formats)** |
| Built-in Password Vault Manager + one-click active password copy | No | No | **Yes** |
| **Delete Archive** (permanent removal + multi-volume + cache purge) | No | No | **Yes** |
| **Open With...** inside archives (any media player or desktop app) | No | No | **Yes** |
| WinRAR-style Drag & Drop to external apps (Rhino, Blender, Photoshop) | Breaks | Breaks | **Fixed** |
| Instant Light / Dark mode toggle (no restart) | No | System-only | **Yes** |
| Smart UAC elevation for `C:\Program Files\` | Manual | Manual | **Automatic prompt** |
| Standalone Inno Setup installer (no Microsoft Store / MSIX) | Yes | MSIX-first | **Yes** |

---

## Key Features

### Smart Password Vault & Inline Toolbar Controls
- **Format-agnostic 30-second auto-unlock:** Verified passwords that unlock `.rar`, `.7z`, `.zip`, or other encrypted archives are saved once and automatically tested in order of highest success count (tie-broken by most recent use) for up to **30 seconds** (configurable).
- **Full Password Vault Manager (`Passwords` button):** View all saved and built-in passwords ranked by usage, manually add custom passwords, double-click or click **Copy**, delete individual entries, clear saved passwords, or tune the auto-try timeout.
- **Inline active password indicator:** When an encrypted archive is opened, its unlocking password appears directly in the top toolbar to the left of `Passwords`—click it once to copy it straight to the clipboard.
- **30 built-in common passwords & Solid `.7z` optimization:** Tests 30 widely used fallback passwords after your own vault (strictly deduplicated) and optimizes probe selection for Solid `.7z` and large files (>32 MB).
- **Zero-click wrong-password retry:** Show Password is enabled by default, and entering a wrong password immediately re-focuses the input box with `Wrong password. Try again:`.

### One-Click Permanent `Delete Archive` & Isolated Temp Cache
- **Clean archive removal:** Click **Delete Archive** in the top toolbar to permanently remove the currently open (or selected) archive—including multi-volume parts (`.part*.rar`, `.001`, `.r00`)—after an explicit confirmation dialog.
- **Zero leftover temp cache:** Every file opened, dragged, or launched via `Open With...` is tracked per archive in `%TEMP%\bzip_cache\` and purged automatically when the archive is deleted or when bzip exits.

### Direct `Open With...` & WinRAR-Style Drag & Drop
- **`Open With...` right-click menu:** Right-click any file inside an archive to launch the native Windows app picker and open videos, audio, images, CAD models, or documents directly in any player or desktop app without manual extraction.
- **Reliable external Drag & Drop:** Drag files directly from archives into external apps (**Rhinoceros 3D**, Blender, Photoshop, etc.) without premature temp-folder deletion.

### Minimalist Native Win32 UI & Standalone Isolation
- High-DPI flat vector toolbar with an integrated **Sun / Moon live theme toggle** and consistent dark-mode styling.
- **Smart UAC Elevation:** Prompts for elevated extraction only when writing to protected folders (e.g., `C:\Program Files\`), keeping normal Drag & Drop intact.
- **Independent storage:** Isolated settings (`HKCU\Software\bzip\FM`) and vault (`%LOCALAPPDATA%\bzip\`) so bzip coexists cleanly alongside upstream NanaZip, with automatic one-time migration of existing saved passwords.

---

## Download & Installation

Download the latest release from the [Releases](https://github.com/brouzb/bzip/releases/latest) page:

- **`bzip_Setup_1.4.0.exe`** — Standalone Windows 10/11 (x64) installer
- **`SHA256SUMS.txt`** — SHA-256 verification checksum

Verify integrity in PowerShell before installing:

```powershell
Get-FileHash .\bzip_Setup_1.4.0.exe -Algorithm SHA256
```

---

## Security & Privacy

- **100% local & offline:** No telemetry, no analytics, no network requests.
- **OS-level vault encryption:** Stored passwords are encrypted per-user using the Windows Data Protection API (**DPAPI** / `CryptProtectData`) inside `%LOCALAPPDATA%\bzip\SmartPasswordVault.dat`.
- **Memory hygiene:** Active and candidate password buffers are wiped with `SecureZeroMemory` immediately after use or when closing an archive.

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
ISCC.exe NanaZip.Installer\bzip.Installer.iss /DRepoRoot=%CD% /DAppVersion=1.4.0 /OOutput\Release
```

---

## Upstream Attribution & License

**bzip** is an open-source derivative fork of:
- **[NanaZip](https://github.com/M2Team/NanaZip)** by Kenji Mouri / M2-Team (MIT License)
- **[7-Zip](https://www.7-zip.org/)** by Igor Pavlov (GNU LGPL + unRAR restriction)

All original copyright notices and license terms are preserved in [`License.md`](License.md).