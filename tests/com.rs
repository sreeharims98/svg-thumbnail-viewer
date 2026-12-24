use std::ffi::c_void;

use svg_thumbnails::com::{CLSID, DllCanUnloadNow, DllGetClassObject};
use windows::Win32::Foundation::{CLASS_E_CLASSNOTAVAILABLE, ERROR_ALREADY_INITIALIZED, S_FALSE};
use windows::Win32::Graphics::Gdi::{BITMAP, DeleteObject, GetObjectW, HBITMAP};
use windows::Win32::System::Com::{IClassFactory, IStream};
use windows::Win32::UI::Shell::PropertiesSystem::IInitializeWithStream;
use windows::Win32::UI::Shell::{IThumbnailProvider, SHCreateMemStream, WTS_ALPHATYPE, WTSAT_RGB};
use windows::core::{GUID, HRESULT, Interface};

const WIDE_RED: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="red"/></svg>"#;

fn factory(class: &GUID) -> Result<IClassFactory, HRESULT> {
    let mut raw: *mut c_void = std::ptr::null_mut();
    let hr = unsafe { DllGetClassObject(class, &IClassFactory::IID, &mut raw) };
    if hr.is_ok() { Ok(unsafe { IClassFactory::from_raw(raw) }) } else { Err(hr) }
}

fn provider() -> IThumbnailProvider {
    unsafe { factory(&CLSID).unwrap().CreateInstance(None) }.unwrap()
}

fn stream(data: &[u8]) -> IStream {
    unsafe { SHCreateMemStream(Some(data)) }.unwrap()
}

fn load(provider: &IThumbnailProvider, data: &[u8]) -> windows::core::Result<()> {
    unsafe { provider.cast::<IInitializeWithStream>().unwrap().Initialize(&stream(data), 0) }
}

fn thumbnail(provider: &IThumbnailProvider, size: u32) -> windows::core::Result<(HBITMAP, WTS_ALPHATYPE)> {
    let (mut bitmap, mut alpha) = (HBITMAP::default(), WTS_ALPHATYPE::default());
    unsafe { provider.GetThumbnail(size, &mut bitmap, &mut alpha) }.map(|()| (bitmap, alpha))
}

#[test]
fn gives_a_bitmap_of_the_right_size_and_colour() {
    let p = provider();
    load(&p, WIDE_RED).unwrap();
    let (bitmap, alpha) = thumbnail(&p, 96).unwrap();
    assert_eq!(alpha, WTSAT_RGB);
    let mut info = BITMAP::default();
    unsafe {
        GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut info).cast()));
        assert_eq!((info.bmWidth, info.bmHeight, info.bmBitsPixel), (96, 48, 32));
        let pixels = std::slice::from_raw_parts(info.bmBits.cast::<[u8; 4]>(), 96 * 48);
        assert!(pixels.iter().all(|p| *p == [0, 0, 255, 255]));
        assert!(DeleteObject(bitmap.into()).as_bool());
    }
}

#[test]
fn broken_file_gives_an_error() {
    let p = provider();
    load(&p, b"<svg").unwrap();
    assert!(thumbnail(&p, 96).is_err());
}

#[test]
fn oversized_file_gives_an_error() {
    let p = provider();
    let mut data = WIDE_RED.to_vec();
    data.resize(svg_thumbnails::render::MAX_BYTES + 1_000_000, b' ');
    load(&p, &data).unwrap();
    assert!(thumbnail(&p, 96).is_err());
}

#[test]
fn asking_before_loading_gives_an_error() {
    assert!(thumbnail(&provider(), 96).is_err());
}

#[test]
fn loads_only_once() {
    let p = provider();
    load(&p, WIDE_RED).unwrap();
    assert_eq!(load(&p, WIDE_RED).unwrap_err().code(), ERROR_ALREADY_INITIALIZED.to_hresult());
}

#[test]
fn only_answers_to_its_own_class() {
    assert_eq!(factory(&GUID::from_u128(1)).unwrap_err(), CLASS_E_CLASSNOTAVAILABLE);
    assert_eq!(DllCanUnloadNow(), S_FALSE);
}
