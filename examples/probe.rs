//! Loads the finished DLL the way Windows does and draws every SVG in a folder.
//! Usage: probe <dll> <folder of svgs> <size> [sheet.png]

use std::{env, ffi::c_void, fs, mem::transmute, path::Path, time::Instant};

use resvg::tiny_skia::{Color, Pixmap, PixmapPaint, Transform};
use windows::Win32::Graphics::Gdi::{BITMAP, DeleteObject, GetObjectW, HBITMAP};
use windows::Win32::System::Com::IClassFactory;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Shell::PropertiesSystem::IInitializeWithStream;
use windows::Win32::UI::Shell::{IThumbnailProvider, SHCreateMemStream, WTS_ALPHATYPE};
use windows::core::{GUID, HRESULT, HSTRING, Interface, Result, s};

type GetClassObject = unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> HRESULT;

unsafe fn draw(factory: &IClassFactory, data: &[u8], size: u32) -> Result<Pixmap> {
    unsafe {
        let provider: IThumbnailProvider = factory.CreateInstance(None)?;
        provider.cast::<IInitializeWithStream>()?.Initialize(&SHCreateMemStream(Some(data)).unwrap(), 0)?;
        let (mut bitmap, mut alpha) = (HBITMAP::default(), WTS_ALPHATYPE::default());
        provider.GetThumbnail(size, &mut bitmap, &mut alpha)?;
        let mut info = BITMAP::default();
        GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut info).cast()));
        let mut out = Pixmap::new(info.bmWidth as u32, info.bmHeight as u32).unwrap();
        let bytes = std::slice::from_raw_parts(info.bmBits.cast::<u8>(), out.data().len());
        for (to, from) in out.data_mut().chunks_exact_mut(4).zip(bytes.chunks_exact(4)) {
            to.copy_from_slice(&[from[2], from[1], from[0], from[3]]);
        }
        let _ = DeleteObject(bitmap.into());
        Ok(out)
    }
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let size: u32 = args[3].parse().unwrap();
    let factory = unsafe {
        let dll = LoadLibraryW(&HSTRING::from(args[1].as_str())).expect("load the DLL");
        let entry = GetProcAddress(dll, s!("DllGetClassObject")).expect("find the entry point");
        let entry: GetClassObject = transmute(entry);
        let mut raw = std::ptr::null_mut();
        entry(&svg_thumbnails::com::CLSID, &IClassFactory::IID, &mut raw).ok().unwrap();
        IClassFactory::from_raw(raw)
    };

    let mut files: Vec<_> = fs::read_dir(Path::new(&args[2])).unwrap().map(|f| f.unwrap().path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg")));
    files.sort();

    let mut drawn = Vec::new();
    let (mut failed, mut slowest) = (0, (0, String::new()));
    let all = Instant::now();
    for file in &files {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        let start = Instant::now();
        let result = unsafe { draw(&factory, &fs::read(file).unwrap(), size) };
        let ms = start.elapsed().as_millis();
        slowest = slowest.max((ms, name.clone()));
        match result {
            Ok(image) => drawn.push(image),
            Err(_) => {
                failed += 1;
                println!("no thumbnail: {name} ({ms} ms)");
            }
        }
    }
    println!(
        "{} drawn, {failed} without a thumbnail, {} ms in total, slowest {} ms ({})",
        drawn.len(), all.elapsed().as_millis(), slowest.0, slowest.1
    );

    // One sheet: the same thumbnails on Explorer's light and dark backgrounds.
    if let Some(path) = args.get(4) {
        let (cell, columns) = (size + 20, 6.min(drawn.len() as u32));
        let rows = (drawn.len() as u32).div_ceil(columns);
        let mut sheet = Pixmap::new(cell * columns, cell * rows * 2).unwrap();
        for (theme, grey) in [(0, 255), (1, 25)] {
            let mut half = Pixmap::new(cell * columns, cell * rows).unwrap();
            half.fill(Color::from_rgba8(grey, grey, grey, 255));
            for (i, image) in drawn.iter().enumerate() {
                let x = i as u32 % columns * cell + (cell - image.width()) / 2;
                let y = i as u32 / columns * cell + (cell - image.height()) / 2;
                half.draw_pixmap(x as i32, y as i32, image.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            }
            sheet.draw_pixmap(0, theme * (cell * rows) as i32, half.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        }
        sheet.save_png(path).unwrap();
    }
}
