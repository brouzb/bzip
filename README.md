# bzip 2.0

Ultra-lightweight, native Windows archive manager built from scratch in **Rust + Win32 + Direct2D/DirectWrite**.
Zero Electron, zero WebView2, zero .NET runtime — instant launch, sub-1 MB executable, and ~14 MB private RAM footprint.

## Highlights

- **Dual Official Engine Architecture** (loaded dynamically at runtime — no forked legacy C++ trees):
  - `UnRAR64.dll` for RAR4/RAR5, multi-volume (`.part*.rar`, `.r00`), and RAR SFX archives.
  - `7z.dll` (LGPL) for ZIP (UTF-8 + AES-256), 7z (with header encryption), SFX `.exe`, NSIS, MSI, CAB, TAR, GZ, XZ, and ISO.
  - Automatic `Rar.exe` detection: enables RAR5 creation when WinRAR's `Rar.exe` is installed on the machine.
- **Smart DPAPI Password Vault** (compatible with bzip v1.4.0 `%LOCALAPPDATA%\bzip\SmartPasswordVault.dat`):
  - User-only learning vault (no built-in password dictionary): only passwords successfully used by the user are saved, ranked by highest frequency first, with configurable timeout (default 30s).
  - Active unlocking password displayed directly beside **Passwords** in the top bar with one-click copy (`Copied!`).
  - Frictionless password prompt with **Show Password** enabled by default and inline instant retry (no error popups).
- **Full Persian / Unicode Support**:
  - End-to-end UTF-16 Win32 paths (with `\\?\` long-path support), DirectWrite BiDi rendering, ZWNJ preservation, and smart UTF-8 / Windows-1256 mojibake repair for legacy Persian ZIP archives.
- **Built for Real Workflows**:
  - **Minimal Light / Dark UI** with instant Sun/Moon toggle and synchronized Windows title bar.
  - **Delete Archive** in the top bar with explicit confirmation showing full path, total size, and every sibling multi-part volume — plus isolated cache cleanup.
  - **Direct Open, Open With…, and Real Drag & Drop (`DoDragDrop` `CF_HDROP`)** straight into external apps such as Rhino and Photoshop with auto-cleaning isolated cache.
  - **Smart UAC Elevation**: automatically launches an encrypted DPAPI elevated worker only when extracting into protected folders such as `C:\Program Files\`.

## Building from Source

Requirements: Windows 10/11 (x64) and Rust (`x86_64-pc-windows-msvc`).

1. Place official x64 `UnRAR64.dll` and `7z.dll` inside `engines/` (or next to `bzip.exe`).
2. Run tests and build the release binary:

```powershell
cargo test
cargo build --release
```

## Explorer Integration

```powershell
bzip.exe --register-shell --all-users   # Registers unified cascading 'bzip' Explorer submenu
bzip.exe --unregister-shell             # Removes Explorer context menu entries cleanly
```

## License

MIT License — see [LICENSE](LICENSE) and [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt).

## Engineering Note

Architected, tested, and shipped by Behrouz Rouzbehani using an AI-assisted systems engineering workflow with Gemini 4 Neon.
