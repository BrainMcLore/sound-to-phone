//! Replaces the program with the latest GitHub release. The new version runs after the next start.

use sha2::{Digest, Sha256};
use std::ffi::c_void;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;
use windows::core::{w, Error, Result, HSTRING, PCWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
/// The new copy waits until the process with this id ends.
pub const AFTER: &str = "--after";
const LIMIT: usize = 64 << 20;

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Result<Self> {
        if raw.is_null() { Err(Error::from_win32()) } else { Ok(Self(raw)) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

struct Reply {
    status: u32,
    location: String,
    body: Vec<u8>,
}

/// HTTPS only: WinHTTP checks the certificate and refuses to be redirected to plain http.
fn get(path: &str, follow: bool) -> Result<Reply> {
    unsafe {
        let agent = HSTRING::from(concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION")));
        let none = PCWSTR::null();
        let session = Handle::new(WinHttpOpen(&agent, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, none, none, 0))?;
        let server = Handle::new(WinHttpConnect(session.0, w!("github.com"), 443, 0))?;
        let path = HSTRING::from(path);
        let request =
            Handle::new(WinHttpOpenRequest(server.0, w!("GET"), &path, none, none, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        if !follow {
            let off = WINHTTP_DISABLE_REDIRECTS.to_ne_bytes();
            WinHttpSetOption(Some(request.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&off))?;
        }
        WinHttpSendRequest(request.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut())?;

        let (mut status, mut size) = (0u32, 4u32);
        let query = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
        let out = &mut status as *mut u32 as *mut c_void;
        WinHttpQueryHeaders(request.0, query, none, Some(out), &mut size, std::ptr::null_mut())?;

        let mut text = [0u16; 1024];
        let mut size = size_of_val(&text) as u32;
        let out = text.as_mut_ptr() as *mut c_void;
        let found =
            WinHttpQueryHeaders(request.0, WINHTTP_QUERY_LOCATION, none, Some(out), &mut size, std::ptr::null_mut());
        let length = if found.is_ok() { size as usize / 2 } else { 0 };
        let location = String::from_utf16_lossy(&text[..length]);

        let (mut body, mut chunk) = (Vec::new(), vec![0u8; 64 << 10]);
        loop {
            let mut read = 0;
            WinHttpReadData(request.0, chunk.as_mut_ptr() as *mut c_void, chunk.len() as u32, &mut read)?;
            if read == 0 || body.len() > LIMIT {
                return Ok(Reply { status, location, body });
            }
            body.extend_from_slice(&chunk[..read as usize]);
        }
    }
}

fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|p| p.parse().ok());
    let all = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(all)
}

fn is_newer(version: &str) -> bool {
    matches!((numbers(version), numbers(CURRENT)), (Some(new), Some(old)) if new > old)
}

/// Finds the line of `file` in SHA256SUMS.txt.
fn expected(sums: &str, file: &str) -> Option<String> {
    let line = sums.lines().find(|l| l.split_whitespace().nth(1).is_some_and(|n| n.trim_start_matches('*') == file))?;
    line.split_whitespace().next().map(str::to_lowercase)
}

fn beside(exe: &Path, extension: &str) -> PathBuf {
    exe.with_extension(extension)
}

/// A running program cannot be overwritten, but it can be renamed.
fn replace(exe: &Path, new: &[u8]) -> std::io::Result<()> {
    let (fresh, old) = (beside(exe, "new"), beside(exe, "old"));
    fs::write(&fresh, new)?;
    let _ = fs::remove_file(&old);
    fs::rename(exe, &old)?;
    fs::rename(&fresh, exe).inspect_err(|_| {
        let _ = fs::rename(&old, exe);
    })
}

/// Returns the version that was put in place of this program.
fn update(file: &str) -> Option<String> {
    let base = concat!("/BrainMcLore/", env!("CARGO_PKG_NAME"), "/releases");
    let latest = get(&format!("{base}/latest"), false).ok()?;
    let version = latest.location.rsplit_once("/tag/v")?.1.to_owned();
    if !is_newer(&version) {
        return None;
    }
    let download = |name: &str| get(&format!("{base}/download/v{version}/{name}"), true).ok().filter(|r| r.status == 200);
    let sums = String::from_utf8(download("SHA256SUMS.txt")?.body).ok()?;
    let want = expected(&sums, file)?;
    let program = download(file)?.body;
    let got: String = Sha256::digest(&program).iter().map(|b| format!("{b:02x}")).collect();
    if got != want {
        return None;
    }
    replace(&std::env::current_exe().ok()?, &program).ok()?;
    Some(version)
}

/// Checks now and every six hours. The result is the new version, already in place.
pub fn start(file: &'static str, installed: impl Fn() + Send + 'static) -> Arc<Mutex<Option<String>>> {
    let ready = Arc::new(Mutex::new(None));
    let result = ready.clone();
    thread::spawn(move || {
        if let Ok(exe) = std::env::current_exe() {
            let _ = fs::remove_file(beside(&exe, "old"));
        }
        loop {
            if let Some(version) = update(file) {
                *result.lock().unwrap() = Some(version);
                return installed();
            }
            thread::sleep(Duration::from_secs(6 * 60 * 60));
        }
    });
    ready
}

/// Starts the new version, which waits for this one to end.
pub fn restart(more: &[&str]) -> bool {
    let id = std::process::id().to_string();
    std::env::current_exe().and_then(|exe| std::process::Command::new(exe).args([AFTER, &id]).args(more).spawn()).is_ok()
}

/// Call before anything else in `main`.
pub fn wait_for_old(args: &[String]) {
    let id = args.iter().position(|a| a == AFTER).and_then(|i| args.get(i + 1)?.parse().ok());
    if let Some(process) = id.and_then(|id| unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, id) }.ok()) {
        unsafe {
            WaitForSingleObject(process, 10_000);
            let _ = CloseHandle(process);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_as_numbers() {
        assert!(numbers("1.10.0") > numbers("1.9.9"));
        assert_eq!((numbers("1.2"), numbers("1.2.3.4"), numbers("1.2.x")), (None, None, None));
        assert!(!is_newer(CURRENT) && !is_newer("0.0.1") && !is_newer("junk") && is_newer("999.0.0"));
    }

    #[test]
    fn checksum_is_found_by_name() {
        let sums = "AA11  Other.exe\nbb22  App.exe\ncc33 *Third.exe\n";
        assert_eq!(expected(sums, "App.exe").as_deref(), Some("bb22"));
        assert_eq!(expected(sums, "Third.exe").as_deref(), Some("cc33"));
        assert_eq!(expected(sums, "pp.exe"), None);
    }

    #[test]
    fn program_is_replaced_and_kept_aside() {
        let dir = std::env::temp_dir().join(format!("update-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("App.exe");
        fs::write(&exe, "one").unwrap();
        for new in ["two", "three"] {
            replace(&exe, new.as_bytes()).unwrap();
            assert_eq!(fs::read_to_string(&exe).unwrap(), new);
        }
        assert_eq!(fs::read_to_string(dir.join("App.old")).unwrap(), "two");
        assert!(!dir.join("App.new").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
