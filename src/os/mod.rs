//! The few things each system does in its own way. Both sides offer the same names.
#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::*;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

/// Where things go when no `XDG_*` variable says otherwise.
#[derive(Clone, Copy)]
pub enum Place {
    Config,
    State,
    Data,
    Downloads,
    Pictures,
}

/// Ends the program at once. The ordinary way destroys what the models share while a thread may still be using it, and
/// crashes.
pub fn leave(ok: bool) -> ! {
    extern "C" {
        fn _exit(code: std::ffi::c_int) -> !;
    }
    use std::io::Write;
    let _ = std::io::stdout().flush();
    // SAFETY: it takes any number and never comes back.
    unsafe { _exit(!ok as std::ffi::c_int) }
}
