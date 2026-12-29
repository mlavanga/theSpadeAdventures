//! Two functions that macOS keeps for itself. The library that opens the window (`winit` 0.30) names them for windows through which the desktop shines
//! blurred. The game never has such a window, but the App Store refuses a program for the names alone. So the linker finds them here and does not ask
//! the system for them. `cargo xtask dist` looks whether that has worked (`xtask/src/macos.rs`).

#![expect(
    unsafe_code,
    reason = "nothing else gives a function the name that the linker looks for"
)]

use std::ffi::c_void;

/// The connection to the program that draws the windows: none.
#[unsafe(no_mangle)]
extern "C" fn CGSMainConnectionID() -> *mut c_void {
    std::ptr::null_mut()
}

/// Leaves the window as it is and says that all went well.
#[unsafe(no_mangle)]
extern "C" fn CGSSetWindowBackgroundBlurRadius(_connection: *mut c_void, _window: isize, _radius: i64) -> i32 {
    0
}
