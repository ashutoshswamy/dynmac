//! Keeps the island still while macOS slides between desktops and full-screen apps.
//!
//! A window that joins every desktop still slides away with the old one. Only a window in a
//! space of its own, above them all, stays put, and AppKit offers no way to ask for that.
//! These window server functions are private, so each is looked up while running: if one is
//! ever gone, the island works as before, it only slides again.

use objc2::rc::Retained;
use objc2_app_kit::NSWindow;
use objc2_foundation::{NSArray, NSNumber};
use std::ffi::{CStr, c_char, c_void};

/// Desktops are at 0 and the lock screen at 300, which has to keep covering the island.
const LEVEL: i32 = 1;

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}

fn find(name: &CStr) -> Option<*mut c_void> {
    const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;
    let found = unsafe { dlsym(RTLD_DEFAULT, name.as_ptr()) };
    (!found.is_null()).then_some(found)
}

type List = Retained<NSArray<NSNumber>>;

/// Call once, after the window is on screen. macOS removes the space when the app quits.
pub fn float_above_spaces(window: &NSWindow) {
    let list = |n: isize| -> List { NSArray::from_retained_slice(&[NSNumber::new_isize(n)]) };
    let run = || -> Option<()> {
        // Signatures as used by other notch apps; NSArray and CFArray are the same object.
        unsafe {
            let connection: extern "C" fn() -> i32 =
                std::mem::transmute(find(c"CGSMainConnectionID")?);
            let create: extern "C" fn(i32, i32, *const c_void) -> u64 =
                std::mem::transmute(find(c"CGSSpaceCreate")?);
            let set_level: extern "C" fn(i32, u64, i32) -> i32 =
                std::mem::transmute(find(c"CGSSpaceSetAbsoluteLevel")?);
            let show: extern "C" fn(i32, *const NSArray<NSNumber>) -> i32 =
                std::mem::transmute(find(c"CGSShowSpaces")?);
            let add: extern "C" fn(i32, *const NSArray<NSNumber>, *const NSArray<NSNumber>) -> i32 =
                std::mem::transmute(find(c"CGSAddWindowsToSpaces")?);

            let id = connection();
            let space = create(id, 1, std::ptr::null()); // 1: not a desktop, so Finder ignores it.
            if space == 0 {
                return None;
            }
            set_level(id, space, LEVEL);
            let spaces = list(space as isize);
            show(id, &*spaces);
            add(id, &*list(window.windowNumber()), &*spaces);
            Some(())
        }
    };
    run();
}
