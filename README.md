<div align="center">
<img src="crates/blobi-views/assets/logo.png" alt="Blobi" width="96" />

# Blobi

A dynamic island for Windows 10 and 11: music, focus, files, AI agents and widgets at the top of the screen.
</div>

Blobi is a native Rust program. It draws its own interface with Direct2D and DirectWrite, without a browser inside.

## Install

Run `Blobi-Setup-<version>.exe` from [Releases](https://github.com/KiranTejz20005/Blobi/releases). It installs for the current user and needs no administrator. The program is not signed yet, so Windows SmartScreen may warn about it. Settings and data of the Electron version are kept.

## Build

You need Rust and the Visual C++ build tools.

```powershell
cargo build --release -p blobi-app -p blobi-hook   # target\release\Blobi.exe
cargo test --workspace

.\installer\fetch-cloudflared.ps1                  # once
.\installer\build.ps1                              # target\dist\Blobi-Setup-<version>.exe
```

To try a build without touching your own data: `.\target\release\Blobi.exe --sandbox C:\some\folder`.

## What is where

| Folder | What it is |
|---|---|
| `crates/` | The program: see [docs/architecture.md](docs/architecture.md) |
| `installer/` | The Windows installer |
| `.github/` | CI on Windows, and the release workflow that builds the installer for a version tag |
| `parity/` | Pictures of the Electron app that the interface is compared with |
| `bench/` | Memory measurements, and the UI toolkits that were tried first |
| `docs/` | How it works, [performance](docs/performance.md) and [what is not finished](docs/remaining-issues.md) |
| `archive/` | The Electron app and everything around it, no longer developed |

## Privacy and license

See [PRIVACY.md](PRIVACY.md). Blobi is released under the [MIT License](LICENSE).
