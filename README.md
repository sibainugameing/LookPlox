# LookPlox

A fast, local-first file search and application launcher for macOS, Windows, and Linux.

LookPlox provides a compact floating search window for finding files and launching installed applications.
It builds a searchable index on your device from folders that you choose.
It is designed for quick keyboard-driven use rather than full-text document search.

## Features

- **Local filename search** — search files and folders inside user-selected directories.
- **Application search** — search installed applications with the `@` prefix.
- **Fast indexed lookup** — use a Tantivy-backed local index instead of walking every tracked folder for each query.
- **Live index updates** — filesystem events keep the index synchronized after the initial scan.
- **Typo suggestions** — receive a suggested name when a query is close to an indexed result.
- **Unicode-aware matching** — normalize width, case, kana, combining marks, and accents before matching.
- **Usage-based ranking** — frequently opened results can move higher in the result list.
- **Result previews** — display supported image previews and platform-supported application icons.
- **Keyboard-first workflow** — navigate results and open items without leaving the search field.
- **Configurable storage** — choose where the settings database and search index are stored.
- **Cross-platform implementation** — isolate OS-specific discovery and launch behavior behind platform modules.

## Privacy and data handling

LookPlox indexes filenames and filesystem paths from the folders you select.
It does not upload indexed file contents to a remote service.
The search index, settings database, and usage history are stored locally.

The application does not implement cloud synchronization or a remote search backend.
Application discovery is performed using local operating-system facilities and known application directories.

> The index contains local file and path metadata. Treat the index and application data directory as private data on shared or untrusted devices.

## Supported platforms

The codebase contains platform-specific implementations for:

| Platform | Application discovery | Opening files | Application previews | Native window effect |
| --- | --- | --- | --- | --- |
| macOS | Spotlight with filesystem fallback | `open` | Native application icon support | Liquid Glass with vibrancy fallback |
| Windows | Common Program Files and Start Menu locations | `explorer.exe` | Not implemented in the current platform module | Default window behavior |
| Linux | Standard application `.desktop` directories | `xdg-open` | Not implemented in the current platform module | Default window behavior |

The application is built with Tauri 2, but platform behavior is not identical.
In particular, native application previews and the macOS result action menu are platform-specific.
The CI workflow compiles the application on all three desktop operating systems.

## Search behavior

### File and folder search

Enter a filename or part of a filename in the search field.
LookPlox searches the index built from your tracked folders.
All search terms must match the candidate name for it to be returned.

The search index stores the display name, normalized searchable name, path, and directory flag.
It does not index document text or file contents.

### Application search

Prefix a query with `@` to search installed applications:

```text
@Safari
@Visual Studio Code
@vsc
```

Application search is independent of the folders selected for file indexing.
You do not need to add system application directories to your tracked folders.

On macOS, LookPlox first queries Spotlight and supplements the result with a bounded filesystem scan.
The discovered application catalog is cached for 30 seconds.
Windows and Linux use their platform-specific application search roots.

### Query normalization

Before matching, LookPlox normalizes queries and candidate names.
This makes several visually or linguistically different forms searchable as equivalent text:

- Full-width and half-width forms.
- Uppercase and lowercase Latin characters.
- Hiragana and katakana.
- Half-width kana and their normalized forms.
- Decomposed and precomposed combining marks.
- Common Latin accent differences.

For example, a full-width query such as `ＳＡＦＡＲＩ` can match `Safari`.
A hiragana query can match a katakana filename.
A query containing multiple terms can match a filename containing those terms in a different order.

### Ranking

Results are ranked using several signals:

1. Exact filename or stem matches.
2. Prefix matches.
3. Word-boundary matches.
4. Other substring matches.
5. Application and directory bonuses.
6. Path depth and noisy-directory penalties.
7. Previous open frequency.

Application search additionally supports initials and subsequence matching.
For example, `@vsc` can match Visual Studio Code, and `@chrm` can match Google Chrome.

Some development and dependency directories receive a ranking penalty, including `node_modules`, `.git`, `site-packages`, and `__pycache__`.
They are not described as globally excluded from indexing.

When no result is found, LookPlox may calculate an edit-distance-based suggestion.
Press Enter to search using the suggested name.

## Search syntax and commands

| Input | Action |
| --- | --- |
| `Safari` | Search indexed files and folders |
| `@Safari` | Search installed applications |
| `/config` | Open settings |
| `/add-folder` | Choose and index another folder |
| `/help` | Show the built-in help view |

The full-width at sign (`＠`) is also accepted for application searches.
Command matching is performed against the beginning of the command name.

## Keyboard controls

| Key | Action |
| --- | --- |
| `Option + Space` | Show or hide the search window on macOS |
| `Arrow Down` | Move selection down |
| `Arrow Up` | Move selection up |
| `Enter` | Open the selected result or run the selected command |
| `Enter` | Accept a displayed search suggestion |
| `Escape` | Hide the search window |
| `Command + Enter` | Open the selected result's action menu on macOS |

The global shortcut is currently registered as `Option + Space`.
`Command + Space` is intentionally not used because macOS commonly reserves it for Spotlight.
The frontend also avoids handling navigation keys while an input method editor is composing text.

## Result actions

The macOS action menu provides additional operations for a selected result.
Depending on the selected item, these include:

- Open the item with another compatible application.
- Show basic file information.
- Reveal the item in Finder.
- Copy the item's path.

The action menu can be opened with `Command + Enter`, Command-click, or a right-click on a result.
Opening a result normally delegates to the operating system's default handler.

## First launch and indexing

On first launch, LookPlox displays a setup flow.
Choose at least one folder before starting the initial index build.

The setup flow can offer common folders such as Desktop, Documents, Downloads, Pictures, and Videos when those directories exist.
You can add other folders with the folder picker.
Overlapping folder selections are consolidated so that a parent folder does not need to be indexed repeatedly alongside its child.

During indexing, the interface displays progress and allows the operation to be canceled.
The index is built by walking the selected directories and recording files and directories.
Symbolic links are not followed by the filesystem traversal.

After setup, filesystem notifications update the index when tracked files or directories are created, changed, or removed.
Newly created directories are scanned so their existing contents can be added.
Changes are committed to the local search index after related filesystem events are processed.

You can add or remove tracked folders later.
You can also rebuild the index from Settings.
Indexing can be canceled from the setup flow or Settings.

## Settings

The current settings include:

| Setting | Available values / behavior |
| --- | --- |
| Result limit | 6, 12, 24, or 50 results |
| Show paths | Show or hide result paths |
| Theme | System, Light, or Dark |
| Hide on blur | Hide the search window when it loses focus |
| Image previews | Enable or disable supported image previews |
| Application previews | Enable or disable supported application icon previews |

Settings are stored in a local SQLite database.
The frontend serializes settings saves to avoid overlapping writes.
Older browser-local settings are migrated to SQLite when the legacy setting is present.

### Storage locations

LookPlox stores its settings database and Tantivy index in the application's local data directory by default.
The Settings view can move the settings database directory and the search index directory independently.

The destination for a moved index must be empty if it already exists.
The selected settings database directory must already exist.
LookPlox prevents the new index directory from containing, or being contained by, the current index directory.
The application restarts after a successful storage-location change.

## Technology stack

### Desktop runtime

- [Tauri 2](https://v2.tauri.app/) — desktop application runtime and native integration.
- [Rust](https://www.rust-lang.org/) — indexing, searching, persistence, and platform operations.
- [Svelte 5](https://svelte.dev/) — user interface.
- [TypeScript](https://www.typescriptlang.org/) — frontend application logic.
- [Vite](https://vite.dev/) — frontend development server and production build.

### Rust dependencies

- [Tantivy](https://github.com/quickwit-oss/tantivy) — local full-text indexing engine used for filename indexing.
- [notify](https://github.com/notify-rs/notify) — filesystem change notifications.
- [rusqlite](https://github.com/rusqlite/rusqlite) — SQLite settings persistence.
- [walkdir](https://github.com/BurntSushi/walkdir) — directory traversal.
- [unicode-normalization](https://github.com/unicode-rs/unicode-normalization) — Unicode normalization.
- [serde](https://serde.rs/) and [serde_json](https://github.com/serde-rs/json) — serialization.
- Tauri dialog and global-shortcut plugins — folder selection and the global hotkey.

## Project structure

```text
.
├── index.html
├── package.json
├── package-lock.json
├── vite.config.ts
├── tsconfig.json
├── src/
│   ├── main.ts
│   ├── App.svelte
│   ├── ActionMenu.svelte
│   ├── app.css
│   └── assets/
└── src-tauri/
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── capabilities/
    │   └── default.json
    └── src/
        ├── main.rs
        ├── lib.rs
        ├── actions.rs
        ├── ranking.rs
        └── platform/
            ├── mod.rs
            ├── common.rs
            ├── macos.rs
            ├── windows.rs
            ├── linux.rs
            └── unsupported.rs
```

The frontend is responsible for the search window, setup flow, settings, keyboard interaction, and result presentation.
The Rust backend owns the index, filesystem watchers, settings database, application discovery, and native file operations.
Platform-specific behavior is selected at compile time in `src-tauri/src/platform/`.

## Requirements

To build LookPlox from source, install:

- Node.js (an active LTS release is recommended).
- npm.
- The stable Rust toolchain, including Cargo.
- The native build dependencies required by Tauri for your operating system.

Tauri's prerequisites vary by platform.
Consult the official [Tauri v2 prerequisites](https://v2.tauri.app/start/prerequisites/) before building.

### Linux build dependencies

The CI workflow installs the following packages on Ubuntu:

```bash
sudo apt-get update
sudo apt-get install -y \
  libwebkit2gtk-4.1-dev \
  build-essential \
  curl \
  wget \
  file \
  libxdo-dev \
  libssl-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev
```

Other Linux distributions may use different package names.
Install the equivalent WebKitGTK, compiler, OpenSSL, and Tauri system dependencies for your distribution.

### macOS and Windows

On macOS, install the Xcode Command Line Tools and the Rust target toolchain required by Tauri.
On Windows, install the Microsoft C++ Build Tools and WebView2 prerequisites required by Tauri.
Refer to the official Tauri prerequisites for the exact requirements for your environment.

## Development

Clone the repository and install the frontend dependencies:

```bash
git clone https://github.com/sibainugameing/LookPlox.git
cd LookPlox
npm install
```

Start the desktop application in development mode:

```bash
npm run tauri dev
```

This starts the Vite development server and launches the Tauri application.
The Vite development server is configured to listen on `127.0.0.1:1420`.

### Frontend build

Type-check and build the Svelte frontend:

```bash
npm run build
```

### Rust tests

Run the backend unit tests:

```bash
cd src-tauri
cargo test
```

### Production build

Build the application bundle for the current host platform:

```bash
npm run tauri build
```

The generated bundle formats depend on the host operating system and Tauri bundler configuration.
A successful frontend build alone does not verify the native desktop build.

## Continuous integration

The `Build` GitHub Actions workflow runs for pushes to `main`, pull requests targeting `main`, and manual dispatches.
It uses a matrix containing Ubuntu, Windows, and macOS runners.

The workflow performs these checks on each platform:

1. Install the platform's native build dependencies.
2. Set up Node.js and the stable Rust toolchain.
3. Install npm dependencies.
4. Run `npm run build`.
5. Run `cargo test` in `src-tauri/`.
6. Run `npm run tauri build -- --ci --no-bundle`.

A separate manually triggered workflow builds a macOS DMG and uploads it as a workflow artifact.
That workflow is not an automatic release or a published GitHub Release.

## Implementation notes

- The search index is versioned. When the stored index version is outdated, LookPlox recreates the index.
- The Tantivy writer is protected by a mutex because indexing and filesystem updates may occur on background threads.
- Filesystem events are briefly grouped before changes are committed.
- Preview generation is limited to the currently visible results and processed in small batches by the frontend.
- Application preview results are cached locally when supported by the platform implementation.
- The macOS window first attempts to use Liquid Glass and falls back to vibrancy if the native effect is unavailable.
- The app data directory contains settings, index data, usage history, and preview cache data as applicable.

## Current limitations

- Search is based on filenames and paths, not the contents of documents.
- The index covers only folders explicitly selected by the user.
- Application discovery depends on operating-system conventions and may not find every portable or unusually installed application.
- Application icon previews are currently implemented for macOS; other platform modules return no application preview.
- The extended result action menu is implemented for macOS.
- Global shortcut behavior and native window effects can differ between operating systems.
- Filesystem notifications and permissions vary by filesystem and operating system.
- The project should be treated as actively developed software; behavior may change between revisions.

## Contributing

Contributions and bug reports are welcome.
Before submitting a change:

1. Keep platform-specific code inside the relevant module under `src-tauri/src/platform/`.
2. Preserve local-only indexing behavior unless a change explicitly documents a different privacy model.
3. Add or update Rust tests for search, normalization, indexing, and ranking behavior where appropriate.
4. Run `npm run build` and `cargo test`.
5. For platform-related changes, verify the behavior on the target operating system.

Please include the operating system, relevant application version or commit, and steps to reproduce when reporting a bug.

## License

No license file was present in the repository at the time this README was written.
Until a license is added, the repository should not be assumed to grant permission to use, modify, or redistribute the code.

---

For implementation details, see the source under `src/` and `src-tauri/src/`.
