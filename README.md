<p align="center">
  <img src="docs/images/banner.svg" width="100%" alt="TurboFiles — Your files. At turbo speed.">
</p>

<p align="center">
  <strong>English</strong> · <a href="README.vi.md">Tiếng Việt</a>
</p>

<p align="center">
  <img src="docs/images/badges.svg" width="506" alt="v1.1.0 · Windows x64 · Rust · 804 KiB">
</p>

<p align="center">
  <a href="https://github.com/phuongnt/TurboFiles/releases/download/v1.1.0/TurboFiles.exe"><img src="docs/images/download.svg" width="270" alt="Download TurboFiles.exe"></a>
</p>

**TurboFiles** is a native Windows file manager built with Rust and Win32. Keep a source folder and a destination open in separate tabs, type a few letters to jump to a file, and use installed tools such as TortoiseGit without leaving the file list.

[Release notes and SHA-256](https://github.com/phuongnt/TurboFiles/releases/tag/v1.1.0) · [Keyboard shortcuts](#keyboard-shortcuts) · [Performance](#performance) · [Build from source](#build-from-source)

![TurboFiles in dark mode with two tabs, three pinned folders and two selected folders](docs/images/dark.png)

## Get started

1. [Download TurboFiles.exe for Windows x64](https://github.com/phuongnt/TurboFiles/releases/download/v1.1.0/TurboFiles.exe). Sign in with a GitHub account that has access to this private repository.
2. Run the executable directly. No installer, .NET runtime or WSL is required. Windows Explorer stays in place.
3. Open a folder and click **+** beside **Quick Access** to pin it. Middle-click another folder to open it in a new tab.

English is the first-run default. Use **EN / VI** to switch languages and the moon or sun button to change themes. TurboFiles saves preferences and pins in `%LOCALAPPDATA%\TurboFiles`. It imports earlier Rattle Files settings when the corresponding files are missing. On a normal exit TurboFiles saves tab paths, filters, sort order and scroll positions in `tabs.txt`. Launch without arguments to restore them. Disable this in Settings to clear the saved session.

## Working with files

- **Jump or filter.** Type `P` in the file list to select the first matching name. Repeat it to cycle through matches, or type `Par` within one second to narrow the prefix. Press Enter to open the selection. Use Ctrl+F to filter the current folder instead.
- **Select a group.** Use checkboxes, Ctrl+click, Shift+click or drag down the checkbox column. Ctrl+A selects all matching items, including those off screen. Filtering drops selections that no longer match.
- **Move between tabs.** Each tab remembers its folder history, selection, filter and sort order. Copy or cut a selection, switch tabs and paste. The status bar shows the selection count.
- **Use the Windows Shell.** Right-click a selected group or empty space for the classic Shell menu. Compatible extensions such as TortoiseGit and 7-Zip decide which commands apply. Shift+right-click requests extended verbs. A separate process hosts extensions with your user permissions. Only load trusted extensions.
- **Review before deletion.** Check the paths and scroll through long selections. Cancel is the default in the TurboFiles confirmation. Some drives and Shell commands can bypass the Recycle Bin. Read any additional Windows prompts.

### New in v1.1.0

- **Windows integration.** Copy and cut files between TurboFiles and Explorer. Drag names or icons onto folders, tabs or compatible Windows apps. Drops into TurboFiles copy by default. Hold Shift for a move within TurboFiles.
- **Navigation.** Click a path segment to go up, or press Ctrl+L to edit the path. The active folder refreshes automatically on supported drives. Windows icons load in the background and are cached.
- **Undo.** Ctrl+Z covers up to 32 recent built-in operations in this session, including rename, new folder, copy, move and verified Recycle Bin restores. Changed items or occupied destinations can block undo. Shell extension commands and external drops handled by other apps have separate histories.
- **[Settings](docs/images/settings.png)** controls tab restoration, automatic refresh, icons, clickable paths, hidden items, theme and language.

### Screenshots

| Light theme · Vietnamese | Recycle Bin confirmation · English |
| --- | --- |
| [![Light theme with Quick Access and multi-selection](docs/images/light.png)](docs/images/light.png) | [![Folder confirmation with Cancel focused](docs/images/recycle.png)](docs/images/recycle.png) |

[View a multi-item confirmation](docs/images/selection.png) · [App logo](docs/images/logo.svg)

The screenshots come from the v1.1.0 executable’s built-in renderer using sample folders. The captures show the client area without the Windows title bar.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| Ctrl+T / Ctrl+W | Open a tab / close the current tab or last window |
| Ctrl+Tab / Ctrl+Shift+Tab | Next / previous tab |
| Ctrl+Enter | Open the selected folder in a new tab |
| Ctrl+L / Ctrl+F | Focus the address bar / folder filter |
| Backspace / F5 | Go to the parent folder / rescan |
| Ctrl+A / Esc | Select all matching items / clear selection |
| Shift+↑ / Shift+↓ | Extend a selection |
| Ctrl+C / Ctrl+X / Ctrl+V | Copy / cut / paste via Windows |
| Ctrl+Shift+T | Reopen the last closed tab |
| Ctrl+Z | Undo a supported file operation |
| Ctrl+, | Open Settings |
| Ctrl+Shift+N / F2 | Create a folder / rename one item |
| Delete | Review the selection before moving it to the Recycle Bin |

File shortcuts apply when the list has focus. In a text field, Ctrl+A selects text.

## Performance

TurboFiles scans folders in the background, filters cached names and draws only the visible rows. The bundled benchmark measured **5,127 visible entries** in Windows System32 on an Intel Core i3-10105 at 3.70 GHz, Windows x64 build 26300.

| Operation | Median of 10 warm runs |
| --- | ---: |
| Read directory entries and metadata | 4.59 ms |
| Sort and filter | 0.66 ms |
| Draw visible rows | 4.48 ms |
| **Total per run** | **9.71 ms** |

[Raw measurements](docs/benchmark.csv) include the first warm-up run. Each median was calculated independently. The benchmark uses a hidden 1160 × 660 drawing buffer. It excludes startup, message delivery and screen presentation. Results vary by machine and folder.

To reproduce, run `TurboFiles.exe --bench` **from an empty scratch directory**. It creates or replaces `rust.csv`, `light.bmp` and `dark.bmp` in the working directory. Add `--notice-preview` in a sample directory to capture the confirmation UI.

## Build from source

Use Windows x64 with stable Rust for MSVC, Visual Studio C++ Build Tools and the Windows 10 or 11 SDK. Run these commands from the repository root so Cargo reads `.cargo/config.toml`.

```powershell
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
.\target\release\TurboFiles.exe
```

To run the extra Shell tests, use `cargo test --release --locked -- --include-ignored`. These tests load installed extensions and briefly open and dismiss native menus. They also recycle and restore a temporary test file.

## Current limits

Built-in transfers skip existing destinations and do not support cross-drive moves or copying links. A failed folder transfer can leave a partial copy. Use F5 if a drive lacks change notifications. Extensions that require Explorer-specific services or only support the modern Windows 11 menu may be unavailable. The custom GDI controls can differ from standard Windows controls in accessibility and DPI behavior.
