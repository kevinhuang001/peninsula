use objc2::rc::Retained;
use objc2_app_kit::{NSEvent, NSStatusWindowLevel, NSView, NSWindow, NSWindowCollectionBehavior};
use raw_window_handle::{RawWindowHandle, WindowHandle};

fn window(handle: WindowHandle<'_>) -> Option<Retained<NSWindow>> {
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return None;
    };
    let view = unsafe { &*handle.ns_view.as_ptr().cast::<NSView>() };
    view.window()
}

pub fn configure_floating(handle: WindowHandle<'_>) -> bool {
    let Some(window) = window(handle) else {
        return false;
    };
    let current = unsafe { window.collectionBehavior() };
    unsafe {
        window.setCollectionBehavior(
            current
                | NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
    }
    window.setLevel(NSStatusWindowLevel);
    true
}

pub fn window_number(handle: WindowHandle<'_>) -> Option<isize> {
    Some(unsafe { window(handle)?.windowNumber() })
}

pub fn local_pointer(handle: WindowHandle<'_>) -> Option<[f32; 2]> {
    let window = window(handle)?;
    let point = unsafe { window.mouseLocationOutsideOfEventStream() };
    Some([
        point.x as f32,
        (window.frame().size.height - point.y) as f32,
    ])
}

pub fn set_mouse_passthrough(handle: WindowHandle<'_>, passthrough: bool) {
    if let Some(window) = window(handle) {
        window.setIgnoresMouseEvents(passthrough);
    }
}

#[derive(Default)]
pub struct Drag {
    start: Option<([f64; 2], [f64; 2])>,
}

impl Drag {
    pub fn begin(&mut self, handle: WindowHandle<'_>) {
        if let Some(window) = window(handle) {
            let cursor = unsafe { NSEvent::mouseLocation() };
            let origin = window.frame().origin;
            self.start = Some(([cursor.x, cursor.y], [origin.x, origin.y]));
        }
    }

    pub fn update(&mut self, handle: Option<WindowHandle<'_>>) -> bool {
        let Some((cursor_start, origin)) = self.start else {
            return false;
        };
        if unsafe { NSEvent::pressedMouseButtons() } & 1 == 0 {
            self.start = None;
            return false;
        }
        if let Some(window) = handle.and_then(window) {
            let cursor = unsafe { NSEvent::mouseLocation() };
            let new_origin = super::drag::moved_origin(origin, cursor_start, [cursor.x, cursor.y]);
            let point = objc2_foundation::NSPoint::new(new_origin[0], new_origin[1]);
            unsafe { window.setFrameOrigin(point) };
        }
        true
    }
}
