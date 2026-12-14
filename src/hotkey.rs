use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use eframe::egui;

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
const GWL_EXSTYLE: i32 = -20;
const WS_EX_LAYERED: isize = 0x0008_0000;
const LWA_ALPHA: u32 = 0x0000_0002;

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
    fn FindWindowW(lp_class_name: *const u16, lp_window_name: *const u16) -> *mut c_void;
    fn SetWindowRgn(hwnd: *mut c_void, h_rgn: *mut c_void, redraw: i32) -> i32;
    fn GetWindowLongPtrW(hwnd: *mut c_void, n_index: i32) -> isize;
    fn SetWindowLongPtrW(hwnd: *mut c_void, n_index: i32, dw_new_long: isize) -> isize;
    fn SetLayeredWindowAttributes(
        hwnd: *mut c_void,
        cr_key: u32,
        b_alpha: u8,
        dw_flags: u32,
    ) -> i32;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateEllipticRgn(x1: i32, y1: i32, x2: i32, y2: i32) -> *mut c_void;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentThreadId() -> u32;
}

/// Clip the overlay window to an exact circle and apply DWM layered translucency (0..=255).
/// When `circular` is false (e.g. Quick Search box), resets to a rounded rectangle region.
pub fn style_overlay_window(
    window_title: &str,
    size_logical: f32,
    pixels_per_point: f32,
    circular: bool,
    alpha: u8,
) {
    let mut wide: Vec<u16> = window_title.encode_utf16().collect();
    wide.push(0);
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), wide.as_ptr());
        if hwnd.is_null() {
            return;
        }
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        if (ex_style & WS_EX_LAYERED) == 0 {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style | WS_EX_LAYERED);
        }
        SetLayeredWindowAttributes(hwnd, 0, alpha, LWA_ALPHA);

        if circular {
            let px = (size_logical * pixels_per_point).round() as i32;
            let rgn = CreateEllipticRgn(2, 2, px - 2, px - 2);
            if !rgn.is_null() {
                SetWindowRgn(hwnd, rgn, 1);
            }
        } else {
            SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
        }
    }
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

/// Get the current mouse cursor position in logical egui screen points.
pub fn cursor_pos_logical(ctx: &egui::Context) -> (f32, f32) {
    let mut pt = Point::default();
    unsafe {
        GetCursorPos(&mut pt);
    }
    let ppp = ctx.pixels_per_point().max(1.0);
    (pt.x as f32 / ppp, pt.y as f32 / ppp)
}

/// Manages a background Win32 `RegisterHotKey` listener that wakes the egui UI on press.
pub struct GlobalHotkeyListener {
    triggered: Arc<AtomicBool>,
    thread_id: Arc<AtomicU32>,
    handle: Option<JoinHandle<()>>,
    pub registration_error: Option<String>,
}

impl GlobalHotkeyListener {
    pub fn new(ctx: egui::Context, option: WheelHotkeyOption) -> Self {
        let mut listener = Self {
            triggered: Arc::new(AtomicBool::new(false)),
            thread_id: Arc::new(AtomicU32::new(0)),
            handle: None,
            registration_error: None,
        };
        listener.start(ctx, option);
        listener
    }

    pub fn take_triggered(&self) -> bool {
        self.triggered.swap(false, Ordering::AcqRel)
    }

    pub fn restart(&mut self, ctx: egui::Context, option: WheelHotkeyOption) {
        self.stop();
        self.start(ctx, option);
    }

    fn start(&mut self, ctx: egui::Context, option: WheelHotkeyOption) {
        let triggered = Arc::clone(&self.triggered);
        let tid_arc = Arc::clone(&self.thread_id);
        let (mods, vk) = hotkey_params(option);

        let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();

        let handle = thread::spawn(move || unsafe {
            let tid = GetCurrentThreadId();
            tid_arc.store(tid, Ordering::Release);

            if RegisterHotKey(std::ptr::null_mut(), HOTKEY_ID, mods, vk) == 0 {
                let _ = tx.send(Err(format!(
                    "Could not register global hotkey '{}' (already in use by another app)",
                    option.label()
                )));
                return;
            }
            let _ = tx.send(Ok(()));

            let mut msg: Msg = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                if msg.message == WM_HOTKEY && msg.w_param == HOTKEY_ID as usize {
                    triggered.store(true, Ordering::Release);
                    ctx.request_repaint();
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
