# SVG thumbnails for File Explorer

Shows the image in place of the file icon for `.svg` files, in Medium icons
view and larger. Works for your Windows account only and needs no
administrator rights.

![Sample thumbnails on light and dark backgrounds](samples/preview.png)

Run these from this folder.

## Install

```powershell
powershell -ExecutionPolicy Bypass -File scripts\install.ps1
```

If a folder you had already opened still shows the old icons, press F5. If that
does not help, open Disk Cleanup, tick only Thumbnails, and clean up.

To check that it works, ask Windows for thumbnails of the sample files:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\check-installed.ps1
```

Every sample except `broken.svg` should report a thumbnail.

## Uninstall

```powershell
powershell -ExecutionPolicy Bypass -File scripts\uninstall.ps1
```

## Build and test

Needs Rust and the Visual Studio C++ build tools.

```powershell
cargo test
cargo build --release
Copy-Item target\release\svg_thumbnails.dll dist\
powershell -ExecutionPolicy Bypass -File scripts\test-scripts.ps1
cargo run --release --example probe -- dist\svg_thumbnails.dll samples 160 sheet.png
```

If the build fails because a path is too long, set `CARGO_TARGET_DIR` to a
short folder and copy the DLL from there.

## Limits

- Files over 10 MB, broken files, and drawings that take over 5 seconds keep
  the normal icon.
- Animations show as a still image. HTML embedded in an SVG is not drawn.
- Links to other files or websites are ignored.

## License

[MIT](LICENSE). The DLL also contains open-source libraries, listed with their
licenses in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt). After changing
dependencies or updating Rust, refresh that file with
`python scripts/update-notices.py`.
