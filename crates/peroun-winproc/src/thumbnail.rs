#![allow(unsafe_code)]
//! The shell's still image of a file, as a PNG.

use std::io;
use std::marker::PhantomData;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use ::windows::Win32::Foundation::{RPC_E_CHANGED_MODE, SIZE};
use ::windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
    DeleteObject, GetDIBits, GetObjectW, HBITMAP, HDC,
};
use ::windows::Win32::Storage::FileSystem::{GetFileAttributesW, INVALID_FILE_ATTRIBUTES};
use ::windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize, IBindCtx,
};
use ::windows::Win32::System::SystemServices::SFGAO_LINK;
use ::windows::Win32::UI::Shell::{
    IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_RESIZETOFIT,
    SIIGBF_THUMBNAILONLY,
};
use ::windows::core::{Interface, PCWSTR};

use crate::shell;

const FILE_ATTRIBUTE_OFFLINE: u32 = 0x1000;
const FILE_ATTRIBUTE_RECALL_ON_OPEN: u32 = 0x4_0000;
const FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;

fn unsupported() -> io::Error {
    io::ErrorKind::Unsupported.into()
}

/// The shell's image of `path`, at most `side` pixels on its longer side, as a PNG. Every
/// failure, and a file kept in the cloud, answers `Unsupported`.
pub fn shell_image(path: &Path, side: u32) -> io::Result<Vec<u8>> {
    let path = wide(path).ok_or_else(unsupported)?;
    // SAFETY: `path` is a NUL-terminated UTF-16 string that outlives the call, which only reads it.
    let attributes = unsafe { GetFileAttributesW(PCWSTR(path.as_ptr())) };
    if attributes == INVALID_FILE_ATTRIBUTES || is_cloud_placeholder(attributes) {
        return Err(unsupported());
    }
    let _apartment = Apartment::enter()?;
    draw(&path, side)
}

/// Whether a file's attributes say its bytes live elsewhere and reading them would fetch them.
pub fn is_cloud_placeholder(attributes: u32) -> bool {
    attributes
        & (FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
        != 0
}

fn wide(path: &Path) -> Option<Vec<u16>> {
    shell::shell_path(path.as_os_str().encode_wide().collect())
}

/// COM for this thread, ended when dropped where this value began it.
struct Apartment {
    ours: bool,
    _thread: PhantomData<*const ()>,
}

impl Apartment {
    fn enter() -> io::Result<Apartment> {
        let flags = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
        // SAFETY: the reserved pointer is null, as the call requires; it takes nothing else.
        let result = unsafe { CoInitializeEx(None, flags) };
        let ours = if result.is_ok() {
            true
        } else if result == RPC_E_CHANGED_MODE {
            // The thread is already in another apartment, which the factory works in too.
            false
        } else {
            return Err(unsupported());
        };
        Ok(Apartment {
            ours,
            _thread: PhantomData,
        })
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.ours {
            // SAFETY: pairs with this thread's successful `CoInitializeEx`; the value is not
            // `Send`, and every interface obtained under it is released before it drops.
            unsafe { CoUninitialize() };
        }
    }
}

struct Bitmap(HBITMAP);

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: the value alone owns the bitmap the factory returned, never selected into a
        // device context; it is neither `Clone` nor `Copy`, so the bitmap is deleted once.
        let _ = unsafe { DeleteObject(self.0.into()) };
    }
}

struct MemoryDc(HDC);

impl Drop for MemoryDc {
    fn drop(&mut self) {
        // SAFETY: the value alone owns the memory device context it was made with, and no object
        // is selected into it; it is deleted once.
        let _ = unsafe { DeleteDC(self.0) };
    }
}

fn draw(path: &[u16], side: u32) -> io::Result<Vec<u8>> {
    let edge = shell::edge(side).ok_or_else(unsupported)?;
    let bitmap = {
        let name = PCWSTR(path.as_ptr());
        // SAFETY: `name` points into `path`, a NUL-terminated UTF-16 string that outlives the
        // call, which only reads it; no bind context is passed.
        let item = unsafe { SHCreateItemFromParsingName(name, None::<&IBindCtx>) };
        let item: IShellItem = item.map_err(|_| unsupported())?;
        // A shell link would be drawn from its target, outside the grant, or fetch its icon from
        // a share the file names.
        // SAFETY: `item` is a live interface this scope owns; the mask goes by value.
        let attributes = unsafe { item.GetAttributes(SFGAO_LINK) }.map_err(|_| unsupported())?;
        if attributes.0 & SFGAO_LINK.0 != 0 {
            return Err(unsupported());
        }
        let factory: IShellItemImageFactory = item.cast().map_err(|_| unsupported())?;
        let size = SIZE { cx: edge, cy: edge };
        // Thumbnail handlers only: no icon stands in for a file the system cannot draw.
        let flags = SIIGBF_RESIZETOFIT | SIIGBF_THUMBNAILONLY;
        // SAFETY: `factory` is a live interface this scope owns; the size and flags go by value.
        let image = unsafe { factory.GetImage(size, flags) };
        Bitmap(image.map_err(|_| unsupported())?)
    };

    let mut info = BITMAP::default();
    let wanted = i32::try_from(size_of::<BITMAP>()).map_err(|_| unsupported())?;
    // SAFETY: `bitmap` owns a live bitmap; the pointer is to `info`, a live `BITMAP` of the size
    // passed, which the call only writes.
    let written = unsafe { GetObjectW(bitmap.0.into(), wanted, Some((&raw mut info).cast())) };
    if written != wanted {
        return Err(unsupported());
    }
    let (width, height) = shell::fits(info.bmWidth, info.bmHeight, side).ok_or_else(unsupported)?;

    // SAFETY: a null device context asks for a memory context like the screen's; the call takes
    // nothing else, and a failure answers a null handle, checked below.
    let dc = MemoryDc(unsafe { CreateCompatibleDC(None) });
    if dc.0.is_invalid() {
        return Err(unsupported());
    }
    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).map_err(|_| unsupported())?,
            biWidth: info.bmWidth,
            // Negative: rows top to bottom, as PNG stores them.
            biHeight: -i32::try_from(height).map_err(|_| unsupported())?,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    // SAFETY: `dc` and `bitmap` own live objects and the bitmap is selected into no context; the
    // buffer holds exactly `height` rows of `width` 32-bit pixels, and `header` is a live
    // `BITMAPINFO` describing that layout; the call writes only within both.
    let lines = unsafe {
        GetDIBits(
            dc.0,
            bitmap.0,
            0,
            height,
            Some(pixels.as_mut_ptr().cast()),
            &raw mut header,
            DIB_RGB_COLORS,
        )
    };
    if u32::try_from(lines).ok() != Some(height) {
        return Err(unsupported());
    }
    drop(dc);
    drop(bitmap);
    encode(&shell::rgba(pixels), width, height)
}

fn encode(pixels: &[u8], width: u32, height: u32) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|_| unsupported())?;
    writer.write_image_data(pixels).map_err(|_| unsupported())?;
    writer.finish().map_err(|_| unsupported())?;
    Ok(out)
}
