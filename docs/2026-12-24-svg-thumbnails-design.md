# SVG thumbnails in File Explorer: design

Status: approved and built

## Why

See what is in an SVG while browsing in File Explorer, without opening it.

Windows cannot do this on this PC today. `.svg` is registered to a thumbnail
component (`{4CA20D9A-98AC-4DD6-9C16-7449F29AC08A}`) that is not installed, so
thumbnail requests fail with "class not registered".

## What you decided

- Thumbnails only: the picture in place of the file icon.

## Goals

- `.svg` files show their image in Medium icons view and larger.
- Opening a file still uses the current default app (Edge).
- Installs for your Windows account only, without administrator rights.
- Uninstalling removes everything it added.

## Not included

- Preview pane, zoom, or editing.
- Compressed `.svgz` files.
- Animation. A thumbnail is a still image.

It would be a failure if a bad SVG could crash or freeze Explorer, or if
viewing a folder made an SVG run a script or contact the internet.

## Approaches

| Approach | For | Against |
|---|---|---|
| **1. Rust component with the `resvg` drawing library (chosen)** | One small file, nothing else to install at run time. Draws directly. Never runs scripts. | Web-only features, such as HTML embedded in an SVG, do not draw. |
| 2. Component that uses Edge's engine (WebView2) | Matches the browser most closely. | Starts browser processes to draw thumbnails, so it is slower and heavier in big folders. |
| 3. .NET component | Familiar language. | Loads the .NET runtime into the thumbnail process and still needs a separate SVG library. |

Claude chose approach 1 because a folder of icons needs many fast, safe
drawings more than it needs exact browser matching.

## How it behaves (Claude's calls)

- **Shape:** the whole image is fitted and centred. It is never cropped or
  stretched.
- **Background:** transparent images get a light tile behind them, or a dark
  tile when the artwork is mostly white. Black icons therefore stay visible in
  dark mode, and white icons in light mode.
- **Text:** uses fonts installed on this PC. Fonts are loaded only for SVGs
  that contain text.
- **Broken, empty, or very large files (over 10 MB):** show the normal file
  icon.
- **Links inside an SVG** to other files or websites are ignored.

## How it is built

- A 64-bit DLL that implements the Windows thumbnail interfaces
  `IThumbnailProvider` and `IInitializeWithStream`.
- Windows runs it in a separate helper process by default, not inside
  Explorer. The setting that turns this off is never used.
- Errors and internal crashes are caught and reported to Windows as "no
  thumbnail".
- An install script copies the DLL to `%LOCALAPPDATA%\Programs\SvgThumbnails`
  and registers it under `HKEY_CURRENT_USER`. That overrides the broken
  machine-wide entry without changing it.
- An uninstall script removes the DLL and those registry entries.

## How it is checked

- Automated tests: normal, wide, tall, transparent, white-only, text,
  missing-size, broken, empty, and oversized SVGs, plus one that links to an
  outside file.
- After installing: request a thumbnail through Windows itself (the same check
  that fails today), then look at a sample folder in Explorer.
- After uninstalling: confirm that the added entries are gone.

## Left to the builder

Tile colours and margins, code layout, and the exact test images.
