# SVG thumbnails for File Explorer

Shows the image in place of the file icon for `.svg` files, in Medium icons
view and larger. Works for your Windows account only and needs no
administrator rights.

![Sample thumbnails on light and dark backgrounds](samples/preview.png)

## Install

Download and run `SvgThumbnails-Setup-<version>.exe` from the
[latest release](https://github.com/sreeharims98/svg-thumbnail-viewer/releases/latest).
Needs 64-bit Windows 10 or 11 on an Intel or AMD processor.

The installer is not digitally signed, so Windows may warn about it when it was
downloaded. Choose **More info**, then **Run anyway**.

Or install from this folder without the setup program:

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

If you used the setup program, open **Settings > Apps > Installed apps** and
uninstall **SVG Thumbnails**. If you used the script:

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

## Build the installer

Needs [Inno Setup 6](https://jrsoftware.org/isinfo.php)
(`winget install JRSoftware.InnoSetup`). It packs the DLL that is in `dist`,
and takes the version from `Cargo.toml`.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1
powershell -ExecutionPolicy Bypass -File scripts\test-installer.ps1
```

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
