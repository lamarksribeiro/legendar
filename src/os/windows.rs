use super::Place;
use raw_window_handle as rwh;
use std::ffi::{OsStr, OsString};
use std::io::{self, Read, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::IO::{GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::UI::Shell::*;

/// A named pipe that can be read in one thread while another writes, which a plain `File` cannot do.
pub struct Connection(Arc<OwnedHandle>);

impl Connection {
    pub fn try_clone(&self) -> io::Result<Self> {
        Ok(Self(self.0.clone()))
    }

    fn transfer(&self, start: impl FnOnce(HANDLE, *mut OVERLAPPED) -> i32) -> io::Result<usize> {
        let pipe = self.0.as_raw_handle() as HANDLE;
        // SAFETY: the event and `o` outlive the operation, because this waits for its end.
        unsafe {
            let event = CreateEventW(null(), 1, 0, null());
            if event.is_null() {
                return Err(io::Error::last_os_error());
            }
            let _close = OwnedHandle::from_raw_handle(event as _);
            let mut o: OVERLAPPED = std::mem::zeroed();
            o.hEvent = event;
            if start(pipe, &mut o) == 0 {
                let e = io::Error::last_os_error();
                if e.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
                    return Err(e);
                }
            }
            let mut n = 0;
            if GetOverlappedResult(pipe, &o, &mut n, 1) == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(n as usize)
        }
    }
}

impl Read for Connection {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        // SAFETY: `transfer` returns only after the system is done with `buf`.
        let r = self.transfer(|h, o| unsafe { ReadFile(h, buf.as_mut_ptr(), buf.len() as u32, null_mut(), o) });
        match r {
            Err(e) if e.raw_os_error() == Some(ERROR_BROKEN_PIPE as i32) => Ok(0),
            r => r,
        }
    }
}

impl Write for &Connection {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        // SAFETY: as in `read`.
        self.transfer(|h, o| unsafe { WriteFile(h, buf.as_ptr(), buf.len() as u32, null_mut(), o) })
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Write for Connection {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        (&*self).write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}

/// Where the player listens to us. mpv lets only the same user in.
pub fn endpoint(dir: &Path) -> PathBuf {
    Path::new(r"\\.\pipe").join(dir.file_name().unwrap_or_default())
}

pub fn connect(endpoint: &Path) -> io::Result<Connection> {
    let name = wide(endpoint.as_os_str());
    // The last flags keep whoever is on the other side from acting as this user.
    let flags = FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION;
    // SAFETY: `name` ends in zero, and the handle is checked before it is owned.
    unsafe {
        let h = CreateFileW(name.as_ptr(), GENERIC_READ | GENERIC_WRITE, 0, null(), OPEN_EXISTING, flags, null_mut());
        if h == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        #[allow(clippy::arc_with_non_send_sync)]
        Ok(Connection(Arc::new(OwnedHandle::from_raw_handle(h as _))))
    }
}

/// mpv, FFmpeg and yt-dlp come in `bin`, next to the program.
pub fn prepare() {
    let Some(bin) = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("bin"))) else { return };
    let path = std::env::var_os("PATH").unwrap_or_default();
    if let Ok(p) = std::env::join_paths(std::iter::once(bin).chain(std::env::split_paths(&path))) {
        std::env::set_var("PATH", p);
    }
}

/// Without a console window flashing for each program.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut c = Command::new(program);
    c.creation_flags(CREATE_NO_WINDOW);
    c
}

pub fn player_options() -> Vec<String> {
    vec!["--sub-font=Segoe UI".into()]
}

/// The temporary folder already belongs to the user alone.
pub fn private_dir(dir: &Path) -> io::Result<()> {
    std::fs::create_dir(dir)
}

pub fn alive(pid: u32) -> bool {
    // SAFETY: plain calls; the handle is closed by its owner.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return GetLastError() != ERROR_INVALID_PARAMETER; // the error for a process that does not exist
        }
        let h = OwnedHandle::from_raw_handle(h as _);
        let mut code = 0;
        GetExitCodeProcess(h.as_raw_handle() as HANDLE, &mut code) == 0 || code == STILL_ACTIVE as u32
    }
}

pub fn place(p: Place) -> Option<PathBuf> {
    let id = match p {
        Place::Config => FOLDERID_RoamingAppData,
        Place::State | Place::Data => FOLDERID_LocalAppData,
        Place::Downloads => FOLDERID_Downloads,
        Place::Pictures => FOLDERID_Pictures,
    };
    // SAFETY: on success the system gives a string ending in zero, which is ours to free either way.
    unsafe {
        let mut s = null_mut();
        let ok = SHGetKnownFolderPath(&id, 0, null_mut(), &mut s) == 0;
        let path = ok.then(|| {
            let n = (0..).take_while(|&i| *s.add(i) != 0).count();
            PathBuf::from(OsString::from_wide(std::slice::from_raw_parts(s, n)))
        });
        CoTaskMemFree(s as _);
        path
    }
}

/// The user's region, as in "pt-BR".
pub fn locale() -> String {
    let mut b = [0u16; 85];
    // SAFETY: the buffer has the size it says.
    let n = unsafe { GetUserDefaultLocaleName(b.as_mut_ptr(), b.len() as i32) };
    String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize])
}

pub fn forbidden(c: char) -> bool {
    r#"\/:*?"<>|"#.contains(c)
}

pub fn alert(message: &str) -> bool {
    if !io::stderr().as_raw_handle().is_null() {
        return false; // someone is reading it
    }
    rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Legendar").set_description(message).show();
    true
}

struct Owner(std::num::NonZeroIsize);

impl rwh::HasWindowHandle for Owner {
    fn window_handle(&self) -> Result<rwh::WindowHandle<'_>, rwh::HandleError> {
        // SAFETY: the system checks window handles itself; one that is gone only fails to be an owner.
        Ok(unsafe { rwh::WindowHandle::borrow_raw(rwh::Win32WindowHandle::new(self.0).into()) })
    }
}

impl rwh::HasDisplayHandle for Owner {
    fn display_handle(&self) -> Result<rwh::DisplayHandle<'_>, rwh::HandleError> {
        Ok(rwh::DisplayHandle::windows())
    }
}

/// Windows keeps a dialog of ours behind the player's window, unless that window owns it.
pub fn dialog(window: Option<i64>) -> rfd::FileDialog {
    match window.and_then(|w| std::num::NonZeroIsize::new(w as isize)) {
        Some(w) => rfd::FileDialog::new().set_parent(&Owner(w)),
        None => rfd::FileDialog::new(),
    }
}

/// Bytes of memory in this computer.
pub fn memory() -> Option<u64> {
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    (unsafe { GlobalMemoryStatusEx(&mut m) } != 0).then_some(m.ullTotalPhys)
}
