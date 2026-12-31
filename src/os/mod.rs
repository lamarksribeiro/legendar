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
