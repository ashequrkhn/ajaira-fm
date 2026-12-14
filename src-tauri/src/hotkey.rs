use std::ffi::c_void;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};

use crate::models::WheelHotkeyOption;

const MOD_ALT: u32 = 0x0001;
const MOD_CONTROL: u32 = 0x0002;
const MOD_SHIFT: u32 = 0x0004;
const MOD_NOREPEAT: u32 = 0x4000;

const VK_SPACE: u32 = 0x20;
const VK_S: u32 = 0x53;
const VK_F9: u32 = 0x78;
const VK_F10: u32 = 0x79;

const WM_HOTKEY: u32 = 0x0312;
const WM_QUIT: u32 = 0x0012;
const HOTKEY_ID: i32 = 1;

#[repr(C)]
#[derive(Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
struct Msg {
    hwnd: *mut c_void,
    message: u32,
    w_param: usize,
    l_param: isize,
    time: u32,
    pt: Point,
}

#[link(name = "user32")]
extern "system" {
    fn RegisterHotKey(hwnd: *mut c_void, id: i32, fs_modifiers: u32, vk: u32) -> i32;
    fn UnregisterHotKey(hwnd: *mut c_void, id: i32) -> i32;
    fn GetMessageW(lp_msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32) -> i32;
    fn PostThreadMessageW(id_thread: u32, msg: u32, w_param: usize, l_param: isize) -> i32;
    fn GetCursorPos(lp_point: *mut Point) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
}

fn hotkey_params(opt: WheelHotkeyOption) -> (u32, u32) {
    match opt {
        WheelHotkeyOption::CtrlShiftS => (MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, VK_S),
        WheelHotkeyOption::CtrlShiftSpace => (MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, VK_SPACE),
        WheelHotkeyOption::AltSpace => (MOD_ALT | MOD_NOREPEAT, VK_SPACE),
        WheelHotkeyOption::F9 => (MOD_NOREPEAT, VK_F9),
        WheelHotkeyOption::F10 => (MOD_NOREPEAT, VK_F10),
    }
}

/// Toggle the transparent Tauri `wheel` window centered on the current mouse cursor.
pub fn toggle_wheel_window(app: &AppHandle) {
    let Some(wheel) = app.get_webview_window("wheel") else {
        return;
    };
    let is_visible = wheel.is_visible().unwrap_or(false);
    if is_visible {
        let _ = wheel.hide();
        let _ = app.emit("wheel-toggled", false);
        return;
    }

    let mut pt = Point::default();
    unsafe {
        GetCursorPos(&mut pt);
    }
    let scale = wheel.scale_factor().unwrap_or(1.0);
    let half_px = (250.0 * scale).round() as i32;
    let x = (pt.x - half_px).max(0);
    let y = (pt.y - half_px).max(0);

    let _ = wheel.set_position(PhysicalPosition::new(x, y));
    let _ = wheel.show();
    let _ = wheel.set_focus();
    let _ = app.emit("wheel-toggled", true);
}

/// Manages a background Win32 `RegisterHotKey` listener that toggles the `wheel` window.
pub struct GlobalHotkeyListener {
    thread_id: Arc<AtomicU32>,
    handle: Option<JoinHandle<()>>,
    pub registration_error: Option<String>,
}

impl GlobalHotkeyListener {
    pub fn new(app: AppHandle, option: WheelHotkeyOption) -> Self {
        let mut listener = Self {
            thread_id: Arc::new(AtomicU32::new(0)),
            handle: None,
            registration_error: None,
        };
        listener.start(app, option);
        listener
    }

    pub fn restart(&mut self, app: AppHandle, option: WheelHotkeyOption) {
        self.stop();
        self.start(app, option);
    }

    fn start(&mut self, app: AppHandle, option: WheelHotkeyOption) {
        let tid_arc = Arc::clone(&self.thread_id);
        let (mods, vk) = hotkey_params(option);
        let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();

        let handle = thread::spawn(move || unsafe {
            let tid = GetCurrentThreadId();
            tid_arc.store(tid, Ordering::Release);

            if RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, mods, vk) == 0 {
                let _ = tx.send(Err(format!(
                    "Could not register global hotkey '{}' (already in use)",
                    option.label()
                )));
                return;
            }
            let _ = tx.send(Ok(()));

            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if msg.message == WM_HOTKEY && msg.w_param == HOTKEY_ID as usize {
                    toggle_wheel_window(&app);
                }
            }

            UnregisterHotKey(std::ptr::null_mut(), HOTKEY_ID);
        });

        self.handle = Some(handle);
        self.registration_error = match rx.recv() {
            Ok(Ok(())) => None,
            Ok(Err(e)) => Some(e),
            Err(_) => Some("Hotkey thread failed to start".to_string()),
        };
    }

    fn stop(&mut self) {
        let tid = self.thread_id.swap(0, Ordering::AcqRel);
        if tid != 0 {
            unsafe {
                PostThreadMessageW(tid, WM_QUIT, 0, 0);
            }
        }
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for GlobalHotkeyListener {
    fn drop(&mut self) {
        self.stop();
    }
}
