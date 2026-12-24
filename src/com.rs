//! The Windows side: the COM class that Explorer asks for thumbnails.

use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;
use std::time::Duration;

use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_POINTER, E_UNEXPECTED,
    ERROR_ALREADY_INITIALIZED, S_FALSE,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl, IStream};
use windows::Win32::UI::Shell::PropertiesSystem::{IInitializeWithStream, IInitializeWithStream_Impl};
use windows::Win32::UI::Shell::{IThumbnailProvider, IThumbnailProvider_Impl, WTS_ALPHATYPE, WTSAT_RGB};
use windows::core::{BOOL, GUID, HRESULT, IUnknown, Interface, Ref, Result, implement};

use crate::render::{MAX_BYTES, Thumbnail, render_with_timeout};

/// Also written in scripts/install.ps1 and scripts/uninstall.ps1.
pub const CLSID: GUID = GUID::from_u128(0x7B0E6A52_3C1D_4F0B_9E57_2D8A41C6F3B9);

const TIME_LIMIT: Duration = Duration::from_secs(5);

/// The largest thumbnail Explorer asks for.
const MAX_SIZE: u32 = 2560;

#[implement(IThumbnailProvider, IInitializeWithStream)]
#[derive(Default)]
struct Provider {
    svg: Mutex<Option<Vec<u8>>>,
}

impl IInitializeWithStream_Impl for Provider_Impl {
    fn Initialize(&self, stream: Ref<IStream>, _mode: u32) -> Result<()> {
        guard(|| {
            let mut svg = self.svg.lock().map_err(|_| E_UNEXPECTED)?;
            if svg.is_some() {
                return Err(ERROR_ALREADY_INITIALIZED.to_hresult().into());
            }
            *svg = Some(read_all(stream.ok()?)?);
            Ok(())
        })
    }
}

impl IThumbnailProvider_Impl for Provider_Impl {
    fn GetThumbnail(&self, size: u32, bitmap: *mut HBITMAP, alpha: *mut WTS_ALPHATYPE) -> Result<()> {
        guard(|| {
            if bitmap.is_null() || alpha.is_null() {
                return Err(E_POINTER.into());
            }
            let svg = self.svg.lock().map_err(|_| E_UNEXPECTED)?.clone().ok_or(E_UNEXPECTED)?;
            let thumbnail = render_with_timeout(svg, size.clamp(1, MAX_SIZE), TIME_LIMIT)
                .map_err(|_| E_FAIL)?;
            // SAFETY: both pointers were checked above and belong to the caller.
            unsafe {
                *bitmap = to_bitmap(&thumbnail)?;
                *alpha = WTSAT_RGB;
            }
            Ok(())
        })
    }
}

/// A panic must never cross into Windows code.
fn guard(work: impl FnOnce() -> Result<()>) -> Result<()> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or_else(|_| Err(E_UNEXPECTED.into()))
}

/// Stops one block after the size limit, so a huge file is never fully loaded.
fn read_all(stream: &IStream) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    let mut block = vec![0u8; 64 * 1024];
    while data.len() <= MAX_BYTES {
        let mut read = 0u32;
        // SAFETY: `block` is writable for the length passed.
        unsafe { stream.Read(block.as_mut_ptr().cast(), block.len() as u32, Some(&mut read)) }.ok()?;
        if read == 0 {
            break;
        }
        data.extend_from_slice(&block[..read as usize]);
    }
    Ok(data)
}

fn to_bitmap(thumbnail: &Thumbnail) -> Result<HBITMAP> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: thumbnail.width as i32,
            // Negative height means the first row is the top one.
            biHeight: -(thumbnail.height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = std::ptr::null_mut();
    // SAFETY: on success `bits` points to width * height * 4 writable bytes,
    // which is exactly the length of `bgra`.
    unsafe {
        let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        std::ptr::copy_nonoverlapping(thumbnail.bgra.as_ptr(), bits.cast(), thumbnail.bgra.len());
        Ok(bitmap)
    }
}

#[implement(IClassFactory)]
struct Factory;

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<IUnknown>, iid: *const GUID, object: *mut *mut c_void) -> Result<()> {
        if object.is_null() || iid.is_null() {
            return Err(E_POINTER.into());
        }
        // SAFETY: both pointers were checked above and belong to the caller.
        unsafe {
            *object = std::ptr::null_mut();
            if !outer.is_null() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            IUnknown::from(Provider::default()).query(iid, object).ok()
        }
    }

    fn LockServer(&self, _lock: BOOL) -> Result<()> {
        Ok(())
    }
}

/// Windows calls this first, to get the factory for a class.
///
/// # Safety
/// Follows the COM contract: valid `class` and `iid`, writable `object`.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    class: *const GUID,
    iid: *const GUID,
    object: *mut *mut c_void,
) -> HRESULT {
    if class.is_null() || iid.is_null() || object.is_null() {
        return E_POINTER;
    }
    unsafe {
        *object = std::ptr::null_mut();
        if *class != CLSID {
            return CLASS_E_CLASSNOTAVAILABLE;
        }
        IUnknown::from(Factory).query(iid, object)
    }
}

/// Always "no": a drawing that ran out of time may still be running our code.
/// Windows frees the DLL when its helper process ends.
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    S_FALSE
}
