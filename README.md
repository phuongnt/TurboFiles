<p align="center">
  <img src="docs/images/banner.svg" width="100%" alt="TurboFiles — Your files. At turbo speed.">
</p>

<p align="center">
  <strong>English</strong> · <a href="README.vi.md">Tiếng Việt</a>
</p>

<p align="center">
  <img src="docs/images/badges.svg" width="506" alt="v1.5.0 · Windows x64 · Rust · 1.71 MiB">
</p>

<p align="center">
  <a href="https://github.com/phuongnt/TurboFiles/releases/download/v1.5.0/TurboFiles.exe"><img src="docs/images/download.svg" width="270" alt="Download TurboFiles.exe"></a>
</p>

**TurboFiles** is a native Windows file manager built with Rust and Win32. Keep a source folder and a destination open in separate tabs, type a few letters to jump to a file, and use installed tools such as TortoiseGit without leaving the file list.

[Release notes and SHA-256](https://github.com/phuongnt/TurboFiles/releases/tag/v1.5.0) · [Keyboard shortcuts](#keyboard-shortcuts) · [Performance](#performance) · [Build from source](#build-from-source)

![TurboFiles in dark mode with two tabs, three pinned folders and two selected folders](docs/images/dark.png)

## Get started

1. [Download TurboFiles.exe for Windows x64](https://github.com/phuongnt/TurboFiles/releases/download/v1.5.0/TurboFiles.exe). Sign in with a GitHub account that has access to this private repository.
2. Run the executable directly. No installer, .NET runtime or WSL is required. Windows Explorer stays in place.
3. Open a folder and click **+** beside **Quick Access** to pin it. Middle-click another folder to open it in a new tab.

English is the first-run default. Use **EN / VI** to switch languages and the moon or sun button to change themes. TurboFiles saves preferences and pins in `%LOCALAPPDATA%\TurboFiles`. It imports earlier Rattle Files settings when the corresponding files are missing. On a normal exit TurboFiles saves tab paths, filters, sort order and scroll positions in `tabs.txt`. Launch without arguments to restore them. Disable this in Settings to clear the saved session.

## What's new in v1.5.0

Open **Settings → Features** to switch each group on or off. All six start enabled. Developer Mode remains a separate opt-in. Settings, recent folders, groups and profiles are stored locally in `%LOCALAPPDATA%\TurboFiles\features.json`.

![Six independent switches in Settings](docs/images/features.png)

| Feature | How to use it |
| --- | --- |
| Instant Search | **Ctrl+F** filters this folder. **Ctrl+E** searches subfolders. Try `tbf ext:rs !target !.git`, `size:>100MB`, `modified:today` or `type:folder`. Names match letters in order. Results arrive in batches up to 5,000. Enter opens a folder or reveals a file. Esc cancels. |
| Smart Navigation | **Ctrl+K** searches open tabs, pins, favorites, locations and recent folders. **Ctrl+H** shows the last 100 folders. Add the current folder to a named group under Favorites. Alt+←/→/↑ goes back, forward or up. Ctrl+N opens this folder in another window. Ctrl+Shift+W duplicates the window's tabs and pane layout. |
| Transfer Manager | **Ctrl+J** opens the queue. Copy and move jobs run in order. View bytes, speed and estimated time, pause, resume or cancel. On collision, skip, keep both or replace with a backup. Copying within the same folder creates a numbered copy. |
| Workspace Profiles | In **Workspaces**, save or restore named sets of tabs with paths, filters, sort order, pins, scroll positions and the second pane. Saving under the same name updates that profile. Export the current layout to a new JSON file or open a trusted JSON file by path. Only visible panes load initially. |
| Professional UI | In **Customize file list**, switch density, font size, accent and optional Type, Extension and Created columns. Drag single-pane header dividers to resize. Hover for paths. See matching text and selected file sizes. Restart for DPI changes. |
| Performance Engine | Reuses a drawing buffer, limits icon and Git caches, cancels stale scans, updates changed entries when supported and checks inactive windows less often. No persistent file index. |

![Searching a sample Rust repository](docs/images/search.png)

![Compact view with three additional columns](docs/images/compact.png)

**Transfer safety.** A cross-volume move stages a copy, checks the source metadata, then removes matching source entries. Cancellation can leave completed items at the destination and remaining originals at the source. Check both locations before retrying. Replace renames the old destination to a numbered `(previous 1)` backup. Cross-volume moves and replacements are outside Ctrl+Z. Allow space for the staged copy and backups.

## Developer Edition

**Developer Mode is off by default.** Open Settings with Ctrl+, and turn on **Developer Mode**. The switch is saved in your local preferences. Turn it off to remove the developer controls, stop scheduling Git checks and close integrated terminals after confirmation. The regular file manager and external terminal shortcut remain available.

![Integrated CMD session in a Git working tree](docs/images/terminal.png)

| [Settings](docs/images/settings.png) | [Command Palette](docs/images/palette.png) |
| --- | --- |
| ![Developer Mode switch](docs/images/settings.png) | ![Git commands filtered in the palette](docs/images/palette.png) |

### Command Palette

Press **Ctrl+Shift+P** or click **>_** beside the branch. Type a few letters in order, use ↑ and ↓ to select, Enter to run, and Esc to dismiss. The palette lists shortcuts and prioritizes recent commands. Use Ctrl+Alt+P to pin or unpin tabs in Developer Mode. With Developer Mode off, Ctrl+Shift+P retains its previous pin action.

### Git

Install Git for Windows on PATH. Open a trusted working tree, click the branch for status, or search for **Git** in the palette. Select files to stage or unstage them. Commit uses the full staged index. Pull uses `--ff-only`. Push uses the configured upstream. Review the confirmation before running any of these commands. Use History for the last 150 commits or open a standard github.com origin in your browser. Configure credentials separately. The app disables interactive Git prompts.

[Git screenshot](docs/images/git.png) · The active repository is checked in the background on navigation, refresh and detected changes, with a periodic check about every 12 seconds. Marks include **M** modified, **A** added, **D** deleted, **U** untracked, **!** conflict and **·** ignored. Deleted paths appear in status. Folders summarize changes. TortoiseGit remains available from the Windows Shell menu.

### Integrated terminal

Use **Ctrl + backtick** to open or hide the panel. Start up to eight PowerShell, CMD or Git Bash sessions. Git Bash requires a standard installation. Drag the top handle, use Max to expand, or select Tabs to find sessions in the palette. Follow switches to a session opened for the destination folder or creates one while the panel is visible. It does not send directory changes into a running process.

ConPTY provides Unicode text and ANSI colors. Scroll with the wheel. Drag to select text and press Ctrl+Shift+C to copy the selection or the visible screen. Ctrl+Shift+V pastes. Ctrl+C interrupts a command. Hiding the panel keeps sessions alive. Closing a terminal stops its shell.

### File Compare

Select two files or select one file in each pane. Press **Ctrl+Shift+F**, choose Compare from the palette or right-click two files. Read-only side-by-side comparison supports UTF-8 text up to 4 MiB and 100,000 lines per file. Both columns scroll together. Use ← and → to pan, F3 and Shift+F3 to navigate changes, and Ignore whitespace to recalculate. The palette can also open WinMerge or Beyond Compare 4/5 installed under Program Files.

![Side-by-side changes with inserted and replaced lines](docs/images/compare.png)

### Custom commands

Open **Settings → Custom Commands** to add, edit, delete, import or export commands. Enter `Name | Shortcut | Program arguments`. Leave the middle field empty or choose Ctrl+Alt plus a letter or digit other than P. Use a command name and arguments, without shell pipelines. Run from the palette, a shortcut, or the right-click **TurboFiles Developer Commands** entry. Check the expanded PowerShell command before confirming.

| Variable | Value |
| --- | --- |
| `{file}` / `{files}` | First selected path / all paths as individual arguments |
| `{folder}` / `{repo}` | Current folder / detected Git root |
| `{name}` / `{ext}` | First filename including extension / extension without dot |

[Custom Commands screenshot](docs/images/custom.png) · [Example JSON](docs/commands.example.json)

Import appends a JSON array with unique names and shortcuts. Export requires a new file path. Commands, recent actions and Follow are stored in `%LOCALAPPDATA%\TurboFiles\developer.json`. Only import commands you trust. Developer tools use English labels in this version.

## Working with files

- **Jump or filter.** Type `P` in the file list to select the first matching name. Repeat it to cycle through matches, or type `Par` within one second to narrow the prefix. Press Enter to open the selection. Use Ctrl+F to filter the current folder instead.
- **Select a group.** Click the button beside Copy Path to show checkboxes, hidden by default. Use checkboxes, Ctrl+click, Shift+click or drag down the checkbox column. Ctrl+A selects all matching items, including those off screen. Filtering drops selections that no longer match.
- **Move between tabs.** Each tab remembers its folder history, selection, filter and sort order. Copy or cut a selection, switch tabs and paste. The status bar shows the selection count.
- **Use the Windows Shell.** Right-click a selected group or empty space for the classic Shell menu. Compatible extensions such as TortoiseGit and 7-Zip decide which commands apply. Shift+right-click requests extended verbs. A separate process hosts extensions with your user permissions. Only load trusted extensions.
- **Review before deletion.** Check the paths and scroll through long selections. Cancel is the default in the TurboFiles confirmation. Some drives and Shell commands can bypass the Recycle Bin. Read any additional Windows prompts.

### Tabs and navigation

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

The screenshots come from the v1.5.0 executable’s built-in renderer using sample folders. The captures show the client area without the Windows title bar.

## Keyboard shortcuts

| Keys | Action |
| --- | --- |
| F6 / Tab | Toggle dual pane / switch the focused pane |
| Ctrl+Shift+D / Ctrl+Shift+P (default) | Duplicate / pin or unpin the active tab |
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

![Three configurations on the same PC](docs/images/benchmark.png)

| Single pane | v1.4.0 | v1.5.0 default | v1.5.0 Developer |
| --- | ---: | ---: | ---: |
| System32 · 5,127 | 8.70 ms | 9.15 ms | 8.40 ms |
| 50,000 | 39.43 ms | 38.60 ms | 39.53 ms |
| 100,000 | 67.07 ms | 67.31 ms | 67.33 ms |
| 100,000 · p95 | 80.51 ms | 71.83 ms | 78.39 ms |
| RAM · System32 | 17.11 MiB | 16.99 MiB | 17.04 MiB |
| RAM · 50,000 | 26.29 MiB | 25.99 MiB | 26.32 MiB |
| RAM · 100,000 | 35.66 MiB | 35.49 MiB | 35.89 MiB |
| CPU · idle · 100,000 | 0.10% | 0.00% | 0.10% |

The two large folders contain empty .txt files. P95 is the 57th fastest sample out of 60.

![100,000 files in the default view](docs/images/large.png)

[Raw timings](docs/benchmark.csv) · [Idle samples](docs/idle.csv)

We reran both release executables on the same Windows x64 PC with an Intel Core i3-10105. Each median covers 60 measured iterations per configuration across six launches in balanced order. Iteration zero of each launch is a warm-up. Timings cover scanning, sorting, filtering and drawing visible rows to a 1160 × 660 offscreen buffer. They exclude startup, display latency and reading file contents. None of the test folders was a Git repository. The terminal was closed. The developer timing measures the enabled UI, excluding Git background work.

Each working set sample follows a four-second settling period and 15 seconds idle. CPU is expressed as a share of one core and excludes child processes. Zero means no additional CPU ticks were observed during the sample. Small differences can reflect system load and caching.

Run `TurboFiles.exe --bench` in a scratch directory. It replaces `rust.csv`, `light.bmp` and `dark.bmp`. Set `$env:TF_BENCH_DIR` to an absolute path to override System32. Use `--large-preview` to capture the test folder. With Developer Mode enabled, use `--palette-preview`, `--terminal-preview`, `--custom-preview` or `--compare-preview` with sample files named before.rs and after.rs.

## Build from source

Use Windows x64 with stable Rust for MSVC, Visual Studio C++ Build Tools and the Windows 10 or 11 SDK. Run these commands from the repository root so Cargo reads `.cargo/config.toml`.

```powershell
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo build --release --locked
.\target\release\TurboFiles.exe
```

The optional tests also exercise ConPTY, PowerShell and Git against a temporary local remote. To run the extra Shell tests, use `cargo test --release --locked -- --include-ignored`. These tests load installed extensions and briefly open and dismiss native menus. They also recycle and restore a temporary test file.

## Current limits

The manager skips links and junctions when copying. With Transfer Manager off, legacy transfers skip conflicts and cannot move across volumes. Some new labels remain in English in Vietnamese mode. Use F5 if a drive lacks change notifications. Extensions that require Explorer-specific services or only support the modern Windows 11 menu may be unavailable. The custom GDI controls can differ from standard Windows controls in accessibility and DPI behavior.
