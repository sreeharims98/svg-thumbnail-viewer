# SVG Thumbnails Implementation Plan

**Goal:** `.svg` files show their image in place of the file icon in File Explorer.

**Architecture:** `render` turns SVG bytes into an opaque BGRA bitmap and knows
nothing about Windows. `com` wraps it in the Windows thumbnail interfaces.
PowerShell scripts install and uninstall the DLL for one user.

**Tech stack:** Rust, `resvg` 0.51, `windows` crate, PowerShell 5.1.

**Spec:** `docs/2026-12-24-svg-thumbnails-design.md`

**Execution:** in this session, task by task. No commits (this folder is not a
Git repository).

## Global constraints

- 64-bit DLL; `IThumbnailProvider` + `IInitializeWithStream`.
- Never set `DisableProcessIsolation`.
- Files over 10 MB, broken files and empty files give no thumbnail.
- No scripts, no outside files, no network.
- Install dir `%LOCALAPPDATA%\Programs\SvgThumbnails`; registry under
  `HKEY_CURRENT_USER` only.
- CLSID `{7B0E6A52-3C1D-4F0B-9E57-2D8A41C6F3B9}`.

## Review focus

1. UTF-16 or Latin-1 SVGs from older design tools: draw normally.
2. An SVG that takes extremely long to draw: give up after 5 seconds.
3. Very deep nesting: no stack overflow (draw on a thread with a large stack).
4. Extreme shapes such as 10000 x 1: a bitmap at least 1 pixel high.
5. Reinstalling while Windows has the old DLL loaded: still succeeds.

## Task 1: Drawing (`src/render.rs`, `tests/render.rs`)

Produces:

- `pub struct Thumbnail { pub width: u32, pub height: u32, pub bgra: Vec<u8> }`
- `pub fn render(data: &[u8], size: u32) -> Result<Thumbnail, RenderError>`
- `pub fn render_with_timeout(data: Vec<u8>, size: u32, limit: Duration) -> Result<Thumbnail, RenderError>`
- `pub enum RenderError { TooLarge, Invalid, Empty, TimedOut, Crashed }`
- `pub const MAX_BYTES: usize = 10 * 1024 * 1024`

Tests, written first and seen failing: square, wide (2:1), tall (1:2), 10000 x 1,
opaque fills edge to edge, black on transparent gets a light tile, white on
transparent gets a dark tile, text draws, viewBox only, UTF-16, Latin-1, linked
outside file is not drawn, broken, empty, nothing visible, over 10 MB, deep
nesting, timeout.

## Task 2: Windows component (`src/com.rs`, `src/lib.rs`, `tests/com.rs`)

Consumes `render_with_timeout`. Produces exports `DllGetClassObject` and
`DllCanUnloadNow` (always `S_FALSE`, because a timed-out drawing thread may
still be running).

Tests: SVG stream gives a bitmap of the expected size and colour; broken stream
gives an error; unknown CLSID gives `CLASS_E_CLASSNOTAVAILABLE`; second
`Initialize` is refused; `GetThumbnail` before `Initialize` fails.

## Task 3: Scripts (`scripts/install.ps1`, `scripts/uninstall.ps1`, `scripts/test-scripts.ps1`)

Both take `-ClassesRoot` and `-InstallDir` so the test can use a throwaway
location. Test: install, reinstall with the DLL loaded, uninstall; an existing
handler and unrelated `.svg` entries survive.

## Task 4: Finished DLL (`examples/probe.rs`)

Loads the release DLL the way Windows does, draws a sample folder, and saves
PNGs to look at. Installing into Explorer waits for the user's go-ahead.
