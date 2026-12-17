//! Window plumbing: a hidden controller window owns the timers and the tray icon,
//! and a canvas window (a child of the desktop, or a normal window with
//! `--windowed`) shows the framebuffer through a DIB section.

use crate::desktop;
use crate::support::{accent_for, app_dir, config_path, offset_in_parent, wide};
use crate::system::{self, StatsSampler};
use crate::taskbar;
use crate::tray;
use inkpond_core::config::TaskbarMode;
use inkpond_core::engine::Damage;
use inkpond_core::pacing::{self, RunMode};
use inkpond_core::raster::{Framebuffer, Rect};
use inkpond_core::{Config, Engine};
use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;
use std::time::{Instant, SystemTime};
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
    DeleteDC, DeleteObject, EndPaint, GdiFlush, GetDC, HBITMAP, HDC, HGDIOBJ, InvalidateRect, PAINTSTRUCT, ReleaseDC,
    SRCCOPY, SelectObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GWL_STYLE, GetClientRect,
    GetMessageW, GetSystemMetrics, IDC_ARROW, IsWindow, KillTimer, LoadCursorW, MSG, PostQuitMessage, RegisterClassW,
    RegisterWindowMessageW, SM_CXSCREEN, SM_CYSCREEN, SPI_GETDESKWALLPAPER, SPI_SETDESKWALLPAPER, SW_SHOWNORMAL,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SetTimer, SetWindowLongPtrW, SetWindowPos,
    SystemParametersInfoW, TranslateMessage, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_ERASEBKGND, WM_LBUTTONDBLCLK,
    WM_PAINT, WM_RBUTTONUP, WM_SIZE, WM_TIMER, WNDCLASSW, WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    WS_OVERLAPPEDWINDOW, WS_POPUP, WS_VISIBLE,
};

const TIMER_FRAME: usize = 1;
const TIMER_SLOW: usize = 2;
const SLOW_MS: u32 = 1000;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn log_line(msg: &str) {
    let dir = app_dir(std::env::var_os("APPDATA"));
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("inkpond.log")) {
        let secs = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "[{secs}] {msg}");
    }
}

struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    width: u32,
    height: u32,
}

impl Surface {
    fn new(width: u32, height: u32) -> Result<Self, String> {
        let mut bmi: BITMAPINFO = unsafe { std::mem::zeroed() };
        bmi.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: -(height as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..unsafe { std::mem::zeroed() }
        };
        unsafe {
            let dc = CreateCompatibleDC(std::ptr::null_mut());
            if dc.is_null() {
                return Err("CreateCompatibleDC failed".into());
            }
            let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
            let bitmap = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                DeleteDC(dc);
                return Err(format!("CreateDIBSection {width}x{height} failed"));
            }
            let old = SelectObject(dc, bitmap);
            Ok(Surface { dc, bitmap, old, bits: bits.cast(), width, height })
        }
    }

    fn pixels_mut(&mut self) -> &mut [u32] {
        unsafe { std::slice::from_raw_parts_mut(self.bits, self.width as usize * self.height as usize) }
    }

    fn upload(&mut self, fb: &Framebuffer, rects: Option<&[Rect]>) {
        if fb.width() != self.width || fb.height() != self.height {
            return;
        }
        unsafe { GdiFlush() };
        let w = self.width as usize;
        let src = fb.pixels();
        let dst = self.pixels_mut();
        match rects {
            None => dst.copy_from_slice(src),
            Some(rects) => {
                for r in rects {
                    for y in r.y as usize..(r.y + r.h) as usize {
                        let a = y * w + r.x as usize;
                        let b = a + r.w as usize;
                        dst[a..b].copy_from_slice(&src[a..b]);
                    }
                }
            }
        }
    }

    fn blit(&self, hdc: HDC, r: &Rect) {
        unsafe {
            BitBlt(hdc, r.x as i32, r.y as i32, r.w as i32, r.h as i32, self.dc, r.x as i32, r.y as i32, SRCCOPY)
        };
    }

    fn full(&self) -> Rect {
        Rect { x: 0, y: 0, w: self.width, h: self.height }
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

struct App {
    controller: HWND,
    canvas: HWND,
    windowed: bool,
    engine: Engine,
    surface: Surface,
    stats: StatsSampler,
    last_frame: Instant,
    config_path: PathBuf,
    config_mtime: Option<SystemTime>,
    mode: RunMode,
    user_paused: bool,
    shutting_down: bool,
    canvas_lost: bool,
    taskbar_created: u32,
}

fn module() -> windows_sys::Win32::Foundation::HINSTANCE {
    unsafe { GetModuleHandleW(std::ptr::null()) }
}

fn register(class: &[u16]) {
    let wc = WNDCLASSW {
        lpfnWndProc: Some(wndproc),
        hInstance: module(),
        lpszClassName: class.as_ptr(),
        hCursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) },
        ..unsafe { std::mem::zeroed() }
    };
    unsafe { RegisterClassW(&wc) };
}

fn client_size(hwnd: HWND) -> (u32, u32) {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetClientRect(hwnd, &mut r) };
    ((r.right - r.left).max(1) as u32, (r.bottom - r.top).max(1) as u32)
}

fn primary_size() -> (u32, u32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN).max(1) as u32, GetSystemMetrics(SM_CYSCREEN).max(1) as u32) }
}

fn create_canvas(windowed: bool) -> Result<(HWND, u32, u32), String> {
    let class = wide("InkpondCanvas");
    let title = wide("inkpond");
    unsafe {
        if windowed {
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                title.as_ptr(),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                1280,
                720,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                module(),
                std::ptr::null(),
            );
            if hwnd.is_null() {
                return Err("could not create the preview window".into());
            }
            let (w, h) = client_size(hwnd);
            return Ok((hwnd, w, h));
        }
        let host = desktop::find_host()?;
        let (w, h) = primary_size();
        let pr = host.parent_rect();
        let (x, y) = offset_in_parent(pr.left, pr.top);
        let hwnd = CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            x,
            y,
            w as i32,
            h as i32,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            module(),
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return Err("could not create the wallpaper window".into());
        }
        host.adopt(hwnd);
        SetWindowLongPtrW(hwnd, GWL_STYLE, (WS_CHILD | WS_VISIBLE) as isize);
        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            x,
            y,
            w as i32,
            h as i32,
            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_SHOWWINDOW,
        );
        log_line(&format!("attached to desktop host {host:?} at ({x},{y}) {w}x{h}"));
        Ok((hwnd, w, h))
    }
}

fn read_config(path: &PathBuf) -> (Config, Option<SystemTime>) {
    if !path.exists() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = format!(
            "# inkpond configuration. Saved changes are picked up within a second.\n# Full reference: https://github.com/daviffc/inkpond#configuration\n\n{}",
            Config::default().to_toml()
        );
        if let Err(e) = std::fs::write(path, text) {
            log_line(&format!("could not write default config: {e}"));
        }
    }
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    match std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|t| Config::from_toml(&t).map_err(|e| e.to_string()))
    {
        Ok(c) => (c, mtime),
        Err(e) => {
            log_line(&format!("using defaults, config error: {e}"));
            (Config::default(), mtime)
        }
    }
}

fn refresh_wallpaper() {
    let mut buf = [0u16; 1024];
    unsafe {
        if SystemParametersInfoW(SPI_GETDESKWALLPAPER, buf.len() as u32, buf.as_mut_ptr().cast(), 0) != 0 {
            SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, buf.as_mut_ptr().cast(), 0);
        }
    }
}

fn open_in_editor(path: &std::path::Path) {
    let file = wide(&path.to_string_lossy());
    let open = wide("open");
    unsafe {
        let r = ShellExecuteW(
            std::ptr::null_mut(),
            open.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        ) as isize;
        if r <= 32 {
            let notepad = wide("notepad.exe");
            ShellExecuteW(
                std::ptr::null_mut(),
                open.as_ptr(),
                notepad.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            );
        }
    }
}

impl App {
    fn tick(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32();
        self.last_frame = now;
        let damage = self.engine.frame(dt, &system::local_time(), &self.stats.last());
        let rects = match damage {
            Damage::None => return,
            Damage::Full => None,
            Damage::Rects(r) => Some(r),
        };
        self.surface.upload(self.engine.framebuffer(), rects.as_deref());
        unsafe {
            let hdc = GetDC(self.canvas);
            if hdc.is_null() {
                return;
            }
            match &rects {
                None => self.surface.blit(hdc, &self.surface.full()),
                Some(rs) => rs.iter().for_each(|r| self.surface.blit(hdc, r)),
            }
            ReleaseDC(self.canvas, hdc);
        }
    }

    fn set_mode(&mut self, mode: RunMode) {
        unsafe { KillTimer(self.controller, TIMER_FRAME) };
        if let Some(ms) = mode.frame_interval_ms() {
            self.last_frame = Instant::now();
            unsafe { SetTimer(self.controller, TIMER_FRAME, ms, None) };
        }
        self.mode = mode;
    }

    fn desired_mode(&self) -> RunMode {
        if self.user_paused {
            return RunMode::Paused;
        }
        let cfg = self.engine.config();
        pacing::decide(&cfg.power, cfg.fps, &system::env_state())
    }

    fn resize(&mut self, w: u32, h: u32) {
        if w == self.surface.width && h == self.surface.height {
            return;
        }
        match Surface::new(w, h) {
            Ok(s) => {
                self.surface = s;
                self.engine.resize(w, h);
                self.engine.invalidate();
            }
            Err(e) => log_line(&format!("resize failed: {e}")),
        }
    }

    fn reload(&mut self, force: bool) {
        let mtime = std::fs::metadata(&self.config_path).and_then(|m| m.modified()).ok();
        if !force && mtime == self.config_mtime {
            return;
        }
        self.config_mtime = mtime;
        let text = match std::fs::read_to_string(&self.config_path) {
            Ok(t) => t,
            Err(e) => return log_line(&format!("config read failed: {e}")),
        };
        match Config::from_toml(&text) {
            Ok(cfg) => {
                let was_on = self.engine.config().taskbar.mode != TaskbarMode::Off;
                if was_on && cfg.taskbar.mode == TaskbarMode::Off {
                    taskbar::restore();
                }
                self.engine.reconfigure(cfg);
                taskbar::apply(accent_for(&self.engine.config().taskbar));
                let mode = self.desired_mode();
                self.set_mode(mode);
                log_line("config reloaded");
            }
            Err(e) => log_line(&format!("config not applied: {e}")),
        }
    }

    fn slow(&mut self) {
        self.stats.sample();
        self.reload(false);
        if self.canvas_lost {
            self.recreate_canvas();
        }
        let mode = self.desired_mode();
        if mode != self.mode {
            self.set_mode(mode);
        }
        taskbar::apply(accent_for(&self.engine.config().taskbar));
    }

    fn recreate_canvas(&mut self) {
        match create_canvas(self.windowed) {
            Ok((hwnd, w, h)) => {
                self.canvas = hwnd;
                self.canvas_lost = false;
                self.resize(w, h);
                self.engine.invalidate();
            }
            Err(e) => log_line(&format!("could not reattach: {e}")),
        }
    }

    fn command(&mut self, cmd: usize) {
        match cmd {
            tray::CMD_OPEN_CONFIG => open_in_editor(&self.config_path),
            tray::CMD_RELOAD => self.reload(true),
            tray::CMD_TOGGLE_PAUSE => {
                self.user_paused = !self.user_paused;
                let mode = self.desired_mode();
                self.set_mode(mode);
            }
            tray::CMD_QUIT => self.shutdown(),
            _ => {}
        }
    }

    fn shutdown(&mut self) {
        if self.shutting_down {
            return;
        }
        self.shutting_down = true;
        unsafe {
            KillTimer(self.controller, TIMER_FRAME);
            KillTimer(self.controller, TIMER_SLOW);
        }
        tray::remove(self.controller);
        if self.engine.config().taskbar.mode != TaskbarMode::Off {
            taskbar::restore();
        }
        unsafe {
            if IsWindow(self.canvas) != 0 {
                DestroyWindow(self.canvas);
            }
        }
        if !self.windowed {
            refresh_wallpaper();
        }
        unsafe { PostQuitMessage(0) };
    }

    fn handle(&mut self, hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        if hwnd == self.controller {
            match msg {
                WM_TIMER if wparam == TIMER_FRAME => self.tick(),
                WM_TIMER if wparam == TIMER_SLOW => self.slow(),
                tray::WM_TRAY => match lparam as u32 {
                    WM_RBUTTONUP => {
                        let cmd = tray::show_menu(self.controller, self.user_paused);
                        self.command(cmd);
                    }
                    WM_LBUTTONDBLCLK => open_in_editor(&self.config_path),
                    _ => {}
                },
                WM_DISPLAYCHANGE if !self.windowed => {
                    let (w, h) = primary_size();
                    unsafe {
                        SetWindowPos(
                            self.canvas,
                            std::ptr::null_mut(),
                            0,
                            0,
                            w as i32,
                            h as i32,
                            SWP_NOZORDER | SWP_NOACTIVATE,
                        )
                    };
                    self.resize(w, h);
                }
                m if m == self.taskbar_created && m != 0 => {
                    tray::add(self.controller);
                    if !self.windowed {
                        self.canvas_lost = true;
                    }
                }
                _ => return None,
            }
            return Some(0);
        }
        if hwnd == self.canvas {
            match msg {
                WM_ERASEBKGND => return Some(1),
                WM_PAINT => {
                    unsafe {
                        let mut ps: PAINTSTRUCT = std::mem::zeroed();
                        let hdc = BeginPaint(hwnd, &mut ps);
                        self.surface.blit(hdc, &self.surface.full());
                        EndPaint(hwnd, &ps);
                    }
                    return Some(0);
                }
                WM_SIZE if self.windowed => {
                    let (w, h) = client_size(hwnd);
                    self.resize(w, h);
                    return Some(0);
                }
                WM_CLOSE if self.windowed => {
                    self.shutdown();
                    return Some(0);
                }
                WM_DESTROY if !self.shutting_down => {
                    self.canvas_lost = true;
                    return Some(0);
                }
                _ => return None,
            }
        }
        None
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let handled = APP.with(|cell| match cell.try_borrow_mut() {
        Ok(mut guard) => guard.as_mut().and_then(|app| app.handle(hwnd, msg, wparam, lparam)),
        Err(_) => None,
    });
    match handled {
        Some(r) => r,
        None => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn run(windowed: bool) -> Result<(), String> {
    unsafe {
        let name = wide("Local\\inkpond-single-instance");
        let mutex = CreateMutexW(std::ptr::null(), 1, name.as_ptr());
        if mutex.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return Err("inkpond is already running".into());
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let path = config_path(std::env::var_os("APPDATA"));
    let (config, mtime) = read_config(&path);

    let controller_class = wide("InkpondController");
    register(&controller_class);
    register(&wide("InkpondCanvas"));
    let title = wide("inkpond controller");
    let controller = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            controller_class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            module(),
            std::ptr::null(),
        )
    };
    if controller.is_null() {
        return Err("could not create the controller window".into());
    }
    let (canvas, w, h) = create_canvas(windowed)?;
    let surface = Surface::new(w, h)?;
    let taskbar_created = unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };

    let mut app = App {
        controller,
        canvas,
        windowed,
        engine: Engine::new(config, w, h),
        surface,
        stats: StatsSampler::new(),
        last_frame: Instant::now(),
        config_path: path,
        config_mtime: mtime,
        mode: RunMode::Paused,
        user_paused: false,
        shutting_down: false,
        canvas_lost: false,
        taskbar_created,
    };
    tray::add(controller);
    taskbar::apply(accent_for(&app.engine.config().taskbar));
    app.tick();
    let mode = app.desired_mode();
    app.set_mode(mode);
    unsafe { SetTimer(controller, TIMER_SLOW, SLOW_MS, None) };
    APP.with(|cell| *cell.borrow_mut() = Some(app));
    unsafe { InvalidateRect(canvas, std::ptr::null(), 0) };
    log_line("started");

    let mut msg: MSG = unsafe { std::mem::zeroed() };
    unsafe {
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    APP.with(|cell| cell.borrow_mut().take());
    log_line("stopped");
    Ok(())
}
