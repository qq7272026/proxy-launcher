//! Windows 可执行文件图标提取，供快速启动页缓存为 egui 纹理。

use eframe::egui;
use std::path::Path;

/// 保留本次提取错误，供 `--check` 在回退图标时给出可定位原因。
#[cfg(windows)]
static LAST_ERROR: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

#[cfg(windows)]
fn fail(reason: impl Into<String>) -> Option<egui::ColorImage> {
    if let Ok(mut error) = LAST_ERROR.lock() {
        *error = Some(reason.into());
    }
    None
}

#[cfg(windows)]
pub fn last_error() -> Option<String> {
    LAST_ERROR.lock().ok().and_then(|mut error| error.take())
}

#[cfg(not(windows))]
pub fn last_error() -> Option<String> {
    None
}

/// 提取程序的原始图标；非 exe 或图标读取失败时返回 None。
#[cfg(windows)]
pub fn load(path: &Path) -> Option<egui::ColorImage> {
    if path.extension()?.to_string_lossy().to_ascii_lowercase() != "exe" || !path.is_file() {
        return None;
    }
    unsafe { load_windows(path) }
}

#[cfg(not(windows))]
pub fn load(_path: &Path) -> Option<egui::ColorImage> {
    None
}

#[cfg(windows)]
unsafe fn load_windows(path: &Path) -> Option<egui::ColorImage> {
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Graphics::Gdi::{
        CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO,
        BITMAPINFOHEADER, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::UI::Shell::ExtractIconExW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut icon = std::ptr::null_mut();
    if ExtractIconExW(wide.as_ptr(), 0, &mut icon, std::ptr::null_mut(), 1) == 0 || icon.is_null() {
        return fail(format!(
            "ExtractIconExW 失败，错误码 {}",
            std::io::Error::last_os_error()
        ));
    }
    let mut info: ICONINFO = zeroed();
    if GetIconInfo(icon, &mut info) == 0 {
        let reason = format!(
            "GetIconInfo 失败，错误码 {}",
            std::io::Error::last_os_error()
        );
        DestroyIcon(icon);
        return fail(reason);
    }
    if info.hbmColor.is_null() {
        // 单色图标没有颜色位图，但掩码位图仍由调用方负责释放。
        if !info.hbmMask.is_null() {
            DeleteObject(info.hbmMask);
        }
        DestroyIcon(icon);
        return fail("图标没有颜色位图");
    }
    let mut bitmap: BITMAP = zeroed();
    let valid = GetObjectW(
        info.hbmColor,
        size_of::<BITMAP>() as i32,
        &mut bitmap as *mut _ as *mut _,
    ) != 0;
    let (width, height) = (bitmap.bmWidth, bitmap.bmHeight);
    if !valid || width <= 0 || height <= 0 {
        DeleteObject(info.hbmColor);
        DeleteObject(info.hbmMask);
        DestroyIcon(icon);
        return fail(format!(
            "GetObjectW 失败：valid={valid}, width={width}, height={height}"
        ));
    }
    let mut bmi: BITMAPINFO = zeroed();
    bmi.bmiHeader = BITMAPINFOHEADER {
        biSize: size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        biHeight: -height,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: 0,
        biSizeImage: (width * height * 4) as u32,
        ..zeroed()
    };
    let mut bgra = vec![0u8; (width * height * 4) as usize];
    let dc = CreateCompatibleDC(std::ptr::null_mut());
    if dc.is_null() {
        DeleteObject(info.hbmColor);
        DeleteObject(info.hbmMask);
        DestroyIcon(icon);
        return fail("CreateCompatibleDC 失败");
    }
    let rows = GetDIBits(
        dc,
        info.hbmColor,
        0,
        height as u32,
        bgra.as_mut_ptr() as *mut _,
        &mut bmi,
        DIB_RGB_COLORS,
    );
    DeleteDC(dc);
    DeleteObject(info.hbmColor);
    DeleteObject(info.hbmMask);
    DestroyIcon(icon);
    if rows == 0 {
        return fail(format!(
            "GetDIBits 失败，错误码 {}",
            std::io::Error::last_os_error()
        ));
    }
    let mut rgba = Vec::with_capacity(bgra.len());
    for pixel in bgra.chunks_exact(4) {
        let alpha = pixel[3];
        if alpha == 0 && (pixel[0] != 0 || pixel[1] != 0 || pixel[2] != 0) {
            // 某些旧图标没有 alpha 通道，避免其被误判为全透明。
            rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], 255]);
        } else {
            rgba.extend_from_slice(&[pixel[2], pixel[1], pixel[0], alpha]);
        }
    }
    Some(egui::ColorImage::from_rgba_unmultiplied(
        [width as usize, height as usize],
        &rgba,
    ))
}
