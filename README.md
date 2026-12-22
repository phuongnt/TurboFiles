<p align="center">
  <img src="docs/images/banner.svg" width="100%" alt="TurboFiles — Your files. At turbo speed.">
</p>

<p align="center">
  <strong>English</strong> · <a href="README.vi.md">Tiếng Việt</a>
</p>

<p align="center">
  <img src="docs/images/badges.svg" width="506" alt="v1.2.0 · Windows x64 · Rust · 875 KiB">
</p>

<p align="center">
  <a href="https://github.com/phuongnt/TurboFiles/releases/download/v1.2.0/TurboFiles.exe"><img src="docs/images/download.svg" width="270" alt="Download TurboFiles.exe"></a>
</p>

**TurboFiles** is a native Windows file manager built with Rust and Win32. Keep a source folder and a destination open in separate tabs, type a few letters to jump to a file, and use installed tools such as TortoiseGit without leaving the file list.

[Release notes and SHA-256](https://github.com/phuongnt/TurboFiles/releases/tag/v1.2.0) · [Keyboard shortcuts](#keyboard-shortcuts) · [Performance](#performance) · [Build from source](#build-from-source)

![TurboFiles in dark mode with two tabs, three pinned folders and two selected folders](docs/images/dark.png)

## Get started

1. [Download TurboFiles.exe for Windows x64](https://github.com/phuongnt/TurboFiles/releases/download/v1.2.0/TurboFiles.exe). Sign in with a GitHub account that has access to this private repository.
2. Run the executable directly. No installer, .NET runtime or WSL is required. Windows Explorer stays in place.
3. Open a folder and click **+** beside **Quick Access** to pin it. Middle-click another folder to open it in a new tab.

English is the first-run default. Use **EN / VI** to switch languages and the moon or sun button to change themes. TurboFiles saves preferences and pins in `%LOCALAPPDATA%\TurboFiles`. It imports earlier Rattle Files settings when the corresponding files are missing. On a normal exit TurboFiles saves tab paths, filters, sort order and scroll positions in `tabs.txt`. Launch without arguments to restore them. Disable this in Settings to clear the saved session.

## Working with files

- **Jump or filter.** Type `P` in the file list to select the first matching name. Repeat it to cycle through matches, or type `Par` within one second to narrow the prefix. Press Enter to open the selection. Use Ctrl+F to filter the current folder instead.
- **Select a group.** Use checkboxes, Ctrl+click, Shift+click or drag down the checkbox column. Ctrl+A selects all matching items, including those off screen. Filtering drops selections that no longer match.
- **Move between tabs.** Each tab remembers its folder history, selection, filter and sort order. Copy or cut a selection, switch tabs and paste. The status bar shows the selection count.
- **Use the Windows Shell.** Right-click a selected group or empty space for the classic Shell menu. Compatible extensions such as TortoiseGit and 7-Zip decide which commands apply. Shift+right-click requests extended verbs. A separate process hosts extensions with your user permissions. Only load trusted extensions.
- **Review before deletion.** Check the paths and scroll through long selections. Cancel is the default in the TurboFiles confirmation. Some drives and Shell commands can bypass the Recycle Bin. Read any additional Windows prompts.

### New in v1.2.0

![Dual pane showing Showcase and Exports](docs/images/dual.png)

- **Two folders side by side.** F6 pairs the active tab with the next one, creating a second tab if needed. Click a pane or press Tab to activate it. Each side scrolls independently. Drag between panes to copy, or hold Shift to move.
- **Tab controls.** Drag a tab onto another tab to reorder it. Right-click to duplicate, pin or unpin it. Pinning prevents accidental closure and persists with session restore.
- **Paths and navigation.** Copy selected paths as separate lines, or copy the current folder when nothing is selected. Open Windows Terminal in the current folder with a Windows PowerShell fallback. Use the mouse side buttons for Back and Forward.
- **Batch rename.** Select several items and press F2. Use `{name}` for the original stem and `{n}` for a sequence in list order. For example, `Trip-{n}` creates `Trip-01.jpg`, `Trip-02.png` and so on. Extensions are preserved. Duplicate and occupied names stop the preflight. A later I/O error can leave a partially completed batch. Ctrl+Z undoes recorded changes.
- **Drive space.** The sidebar displays available GiB and a usage bar for fixed drives. Values refresh in the background every minute or on F5.

### Windows integration and settings

- **Windows integration.** Copy and cut files between TurboFiles and Explorer. Drag names or icons onto folders, tabs or compatible Windows apps. Drops into TurboFiles copy by default. Hold Shift for a move within TurboFiles.
- **Navigation.** Click a path segment to go up, or press Ctrl+L to edit the path. The active folder refreshes automatically on supported drives. Windows icons load in the background and are cached.
- **Undo.** Ctrl+Z covers up to 32 recent built-in operations in this session, including rename, new folder, copy, move and verified Recycle Bin restores. Changed items or occupied destinations can block undo. Shell extension commands and external drops handled by other apps have separate histories.
- **[Settings](docs/images/settings.png)** controls tab restoration, automatic refresh, icons, clickable paths, hidden items, theme and language.

### Screenshots

| Light theme · Vietnamese | Recycle Bin confirmation · English |
| --- | --- |
| [![Light theme with Quick Access and multi-selection](docs/images/light.png)](docs/images/light.png) | [![Folder confirmation with Cancel focused](docs/images/recycle.png)](docs/images/recycle.png) |

[View a multi-item confirmation](docs/images/selection.png) · [App logo](docs/images/logo.svg)

The screenshots come from the v1.2.0 executable’s built-in renderer using sample folders. The captures show the client area without the Windows title bar.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| F6 / Tab | Toggle dual pane / switch the focused pane |
| Ctrl+Shift+D / Ctrl+Shift+P | Duplicate / pin or unpin the active tab |
| Ctrl+Shift+C | Copy paths as text |
| Ctrl + backtick | Open a terminal |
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
| Ctrl+Shift+N / F2 | Create a folder / rename one or more items |
| Delete | Review the selection before moving it to the Recycle Bin |

File shortcuts apply when the list has focus. In a text field, Ctrl+A selects text.

## Performance

![TurboFiles v1.1.0 and v1.2.0 benchmark comparison](docs/images/benchmark.png)

| Single pane | v1.1.0 | v1.2.0 | Reduction |
| --- | ---: | ---: | ---: |
| System32, 5,127 visible entries | 9.47 ms | 8.87 ms | 6.3% |
| 50,000 empty text files | 51.44 ms | 41.52 ms | 19.3% |
| Idle working set with 50,000 files | 29.43 MiB | 26.06 MiB | 11.5% |

![TurboFiles displaying a directory with 50,000 files](docs/images/large.png)

[Raw timings](docs/benchmark.csv) · [Idle samples](docs/idle.csv)

Measured on Windows x64, Intel Core i3-10105. Each result is the median of 40 runs across four launches per version, alternating launch order. Iteration zero is excluded from each launch. The timer covers directory enumeration, sorting, filtering and painting visible rows to a 1160 × 660 offscreen buffer. It excludes startup, screen presentation and opening file contents. The System32 baseline uses the original v1.1.0 executable. For the 50,000-file test, v1.1.0 was rebuilt from 5a1be24 with only the benchmark directory changed to read TF_BENCH_DIR.

For idle measurements both release executables ran with the same folder, a four-second settling period and a twelve-second observation interval. Neither process registered additional CPU time at the counter’s resolution. This does not establish zero CPU use. RAM is a single working set sample per case. Results depend on machine load and filesystem cache.

Run `TurboFiles.exe --bench` in an empty scratch directory. It replaces `rust.csv`, `light.bmp` and `dark.bmp`. Set `$env:TF_BENCH_DIR` to the absolute path of a test folder to override System32. Add `--large-preview` to capture it, `--dual-preview` for a sample folder containing Exports or `--notice-preview` for the delete confirmation.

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
