//! macOS AppKit Dock badge and application-icon helpers via `libobjc` message sends.

use std::ffi::{CString, c_char, c_void};

/// Pre-rendered 512×512 PNG wolf logo for the macOS Dock and Cmd+Tab switcher.
const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/brand/app-icon.png");

// SAFETY: These are standard macOS `libobjc` C ABI entry points linked into every
// AppKit process; their exact signatures match `<objc/runtime.h>` and `<objc/message.h>`.
unsafe extern "C" {
    /// libobjc: look up a class by name, or NULL when absent.
    fn objc_getClass(name: *const c_char) -> *mut c_void;
    /// libobjc: intern a selector string into a SEL handle.
    fn sel_registerName(name: *const c_char) -> *mut c_void;
    /// libobjc: the universal message-send trampoline; cast per signature at the call site.
    fn objc_msgSend();
}

/// Set or clear (`None`) the Dock badge label by messaging the shared
/// NSApplication's dock tile directly, without an objc crate.
pub(super) fn macos_set_dock_badge(badge: Option<&str>) {
    // SAFETY: This is the standard Objective-C runtime dance, done without an objc crate.
    // * `objc_msgSend` is a variadic trampoline; casting it to the exact signature used at
    //   each call site is the documented libobjc contract (cast-per-signature).
    // * Every class pointer and selector handle is checked for NULL before use, static
    //   `c"..."` literals live for `'static`, and `c_text` outlives its pointer use.
    // * `setBadgeLabel:`/`display` are invoked on the *shared* NSApplication's dock tile,
    //   which AppKit guarantees to exist on the main thread after the tray is built.
    // * No state is shared with Rust code, so there is no aliasing to uphold.
    unsafe {
        let msg_send_0: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const ());
        let msg_send_1_ptr: unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            *const c_char,
        ) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
        let msg_send_1_obj: unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            *mut c_void,
        ) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());

        let ns_app_cls = objc_getClass(c"NSApplication".as_ptr());
        if ns_app_cls.is_null() {
            return;
        }
        let ns_app = msg_send_0(ns_app_cls, sel_registerName(c"sharedApplication".as_ptr()));
        if ns_app.is_null() {
            return;
        }
        let dock_tile = msg_send_0(ns_app, sel_registerName(c"dockTile".as_ptr()));
        if dock_tile.is_null() {
            return;
        }

        let set_badge_sel = sel_registerName(c"setBadgeLabel:".as_ptr());
        if let Some(text) = badge
            && let Ok(c_text) = CString::new(text)
        {
            let ns_str_cls = objc_getClass(c"NSString".as_ptr());
            if !ns_str_cls.is_null() {
                let utf8_sel = sel_registerName(c"stringWithUTF8String:".as_ptr());
                let ns_str = msg_send_1_ptr(ns_str_cls, utf8_sel, c_text.as_ptr());
                let _ = msg_send_1_obj(dock_tile, set_badge_sel, ns_str);
            }
        } else {
            let _ = msg_send_1_obj(dock_tile, set_badge_sel, std::ptr::null_mut());
        }

        let _ = msg_send_0(dock_tile, sel_registerName(c"display".as_ptr()));
    }
}

/// Set the macOS Dock and Cmd+Tab application icon from the embedded PNG
/// so the wolf mark shows up even when launched outside a `.app` bundle.
pub(super) fn macos_set_application_icon() {
    // SAFETY: Standard libobjc message sends with exact cast-per-signature types.
    // All class/object pointers are null-checked before use, static `c"..."` literals
    // and `APP_ICON_PNG` have `'static` lifetime.
    unsafe {
        let msg_send_0: unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void =
            std::mem::transmute(objc_msgSend as *const ());
        let msg_send_1_obj: unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            *mut c_void,
        ) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
        let msg_send_bytes_len: unsafe extern "C" fn(
            *mut c_void,
            *mut c_void,
            *const c_void,
            usize,
        ) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());

        let ns_app_cls = objc_getClass(c"NSApplication".as_ptr());
        let ns_data_cls = objc_getClass(c"NSData".as_ptr());
        let ns_image_cls = objc_getClass(c"NSImage".as_ptr());
        if ns_app_cls.is_null() || ns_data_cls.is_null() || ns_image_cls.is_null() {
            return;
        }

        let ns_app = msg_send_0(ns_app_cls, sel_registerName(c"sharedApplication".as_ptr()));
        if ns_app.is_null() {
            return;
        }

        let ns_data = msg_send_bytes_len(
            ns_data_cls,
            sel_registerName(c"dataWithBytes:length:".as_ptr()),
            APP_ICON_PNG.as_ptr().cast::<c_void>(),
            APP_ICON_PNG.len(),
        );
        if ns_data.is_null() {
            return;
        }

        let ns_image_alloc = msg_send_0(ns_image_cls, sel_registerName(c"alloc".as_ptr()));
        if ns_image_alloc.is_null() {
            return;
        }
        let ns_image = msg_send_1_obj(
            ns_image_alloc,
            sel_registerName(c"initWithData:".as_ptr()),
            ns_data,
        );
        if ns_image.is_null() {
            return;
        }

        let _ = msg_send_1_obj(
            ns_app,
            sel_registerName(c"setApplicationIconImage:".as_ptr()),
            ns_image,
        );
        let _ = msg_send_0(ns_image, sel_registerName(c"release".as_ptr()));
    }
}
