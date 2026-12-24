//! The few things egui cannot do with the window: tray hiding, rounded corners, single instance.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const TITLE: &str = "Sound to Phone";
const TITLE_W: PCWSTR = w!("Sound to Phone");

fn find() -> Option<HWND> {
    // "Window Class" is winit's class name
    unsafe { FindWindowW(w!("Window Class"), TITLE_W).ok() }
}

pub fn show() {
    if let Some(w) = find() {
        unsafe {
            let _ = ShowWindow(w, SW_SHOW);
            if IsIconic(w).as_bool() {
                let _ = ShowWindow(w, SW_RESTORE);
            }
            let _ = SetForegroundWindow(w);
        }
    }
}

pub fn minimize(to_tray: bool) {
    if let Some(w) = find() {
        let _ = unsafe { ShowWindow(w, if to_tray { SW_HIDE } else { SW_MINIMIZE }) };
    }
}

pub fn is_hidden() -> bool {
    find().is_some_and(|w| unsafe { !IsWindowVisible(w).as_bool() })
}

/// Windows 11 only, ignored on Windows 10.
pub fn round_corners() {
    if let Some(w) = find() {
        let round = DWMWCP_ROUND;
        let _ = unsafe {
            DwmSetWindowAttribute(w, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as *const _, 4)
        };
    }
}

/// False if another copy is running. The mutex lives until the process ends.
pub fn is_first_instance() -> bool {
    unsafe {
        CreateMutexW(None, false, w!("SoundToPhone.SingleInstance")).is_err()
            || GetLastError() != ERROR_ALREADY_EXISTS
    }
}
