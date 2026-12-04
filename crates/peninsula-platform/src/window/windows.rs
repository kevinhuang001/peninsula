use raw_window_handle::{RawWindowHandle, WindowHandle};
use std::cell::Cell;
use windows::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, ScreenToClient, SetWindowRgn},
    UI::WindowsAndMessaging::GetCursorPos,
};

fn hwnd(handle: WindowHandle<'_>) -> Option<HWND> {
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return None;
    };
    Some(HWND(handle.hwnd.get() as *mut _))
}

pub fn local_pointer(handle: WindowHandle<'_>) -> Option<[i32; 2]> {
    let window = hwnd(handle)?;
    let mut point = POINT::default();
    unsafe {
        GetCursorPos(&mut point).ok()?;
    }
    unsafe { ScreenToClient(window, &mut point) }
        .as_bool()
        .then_some([point.x, point.y])
}

pub fn set_rounded_region(handle: WindowHandle<'_>, bounds: [i32; 5]) {
    let Some(window) = hwnd(handle) else {
        return;
    };
    thread_local! {
        static PREVIOUS: Cell<Option<(isize, [i32; 5])>> = const { Cell::new(None) };
    }
    let key = (window.0 as isize, bounds);
    PREVIOUS.with(|previous| {
        if previous.get() == Some(key) {
            return;
        }
        unsafe {
            let region = CreateRoundRectRgn(
                bounds[0], bounds[1], bounds[2], bounds[3], bounds[4], bounds[4],
            );
            if region.0.is_null() {
                return;
            }
            if SetWindowRgn(window, region, true) == 0 {
                // Windows owns the region only after a successful call.
                let _ = DeleteObject(region);
            } else {
                previous.set(Some(key));
            }
        }
    });
}
