//! Lets phones through Windows Firewall. Only runs when the user presses the button and agrees in UAC.

use std::os::windows::process::CommandExt;
use std::process::Command;
use windows::core::{w, HSTRING};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOWNORMAL};

pub const FLAG: &str = "--allow-firewall";

/// Starts this program again as administrator.
pub fn ask() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let code = unsafe { ShellExecuteW(None, w!("runas"), &HSTRING::from(exe.as_os_str()), &HSTRING::from(FLAG), None, SW_HIDE) };
    code.0 as usize > 32
}

/// Replaces the rules of this program: a "block" left by a closed Windows prompt would win over "allow".
pub fn apply() -> i32 {
    let Ok(exe) = std::env::current_exe() else { return 1 };
    let program = format!("program={}", exe.display());
    let netsh = |args: &[&str]| {
        const NO_WINDOW: u32 = 0x0800_0000;
        Command::new("netsh").args(["advfirewall", "firewall"]).args(args).creation_flags(NO_WINDOW).status()
    };
    let _ = netsh(&["delete", "rule", "name=all", "dir=in", &program]);
    let rule = ["add", "rule", "name=Sound to Phone", "dir=in", "action=allow", "protocol=TCP", "localport=5577-5586",
        "remoteip=localsubnet", "profile=any", &program];
    if netsh(&rule).is_ok_and(|s| s.success()) { 0 } else { 1 }
}

pub fn open(page: &str) {
    unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(page), None, None, SW_SHOWNORMAL) };
}
