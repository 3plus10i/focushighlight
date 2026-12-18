use crate::config::Config;
use std::{
    io,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::*},
    UI::{HiDpi::*, WindowsAndMessaging::*},
};
mod focus;
mod ipc;
mod overlay;
mod restore;
mod shortcut;
pub mod startup;
mod tray;
pub use ipc::{TITLE, preview};
const CALLBACK: u32 = WM_APP + 2;
const OPEN: u32 = WM_APP + 3;
const SHOW_PREVIEW: u32 = WM_APP + 4;
const MENU: u32 = WM_APP + 5;
const RESTORE_TRAY: u32 = WM_APP + 6;
const RELOAD: usize = 1;
static TASKBAR: std::sync::OnceLock<u32> = std::sync::OnceLock::new();

const HOST_NAME: &str = "FocusHighlight.Host";
const FOCUS: u32 = WM_APP + 1;
const RESTORING: u32 = WM_APP + 9;
const SELECTOR: u32 = WM_APP + 8;
const SWITCH_END: u32 = WM_APP + 7;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

struct Window(HWND);
impl Window {
    fn new(name: &str, flags: u32) -> io::Result<Self> {
        let h = unsafe {
            CreateWindowExW(
                flags,
                wide(name).as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if h.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(h))
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.0);
        }
    }
}
fn register(name: &str, proc: WNDPROC) -> io::Result<()> {
    unsafe {
        let name = wide(name);
        let mut wc: WNDCLASSW = zeroed();
        wc.hInstance = GetModuleHandleW(null());
        wc.lpfnWndProc = proc;
        wc.lpszClassName = name.as_ptr();
        if RegisterClassW(&wc) == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
}

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
struct Animation {
    overlay: overlay::Overlay,
    timer: Handle,
    active: Option<(Instant, Config)>,
}
impl Animation {
    fn new() -> io::Result<Self> {
        unsafe {
            let mut h = CreateWaitableTimerExW(
                null(),
                null(),
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS,
            );
            if h.is_null() {
                h = CreateWaitableTimerW(null(), 0, null());
            }
            if h.is_null() {
                return Err(io::Error::last_os_error());
            }
            let timer = Handle(h);
            Ok(Self {
                overlay: overlay::Overlay::new()?,
                timer,
                active: None,
            })
        }
    }
    fn cancel(&mut self) {
        if self.active.take().is_some() {
            unsafe {
                CancelWaitableTimer(self.timer.0);
            }
            self.overlay.hide();
        }
    }
    fn start(&mut self, h: HWND, c: &Config) -> bool {
        self.cancel();
        let start = Instant::now();
        let Some((origin, shape)) = focus::bounds(h, c) else {
            return false;
        };
        if self.overlay.prepare(origin, shape).is_err() {
            return false;
        }
        self.active = Some((start, c.clone()));
        self.tick();
        true
    }
    fn tick(&mut self) {
        let Some((start, c)) = &self.active else {
            return;
        };
        let ms = start.elapsed().as_secs_f32() * 1000.;
        let end = c.duration() as f32;
        let initial_wait = ms < 5. && ms < c.fade_in as f32;
        if ms >= end || (!initial_wait && !self.overlay.frame(c.alpha(ms))) {
            self.cancel();
            return;
        }
        let next = c.next_sample(ms);
        let due =
            -(((next.min(end) - start.elapsed().as_secs_f32() * 1000.) * 10000.) as i64).max(1);
        if unsafe { SetWaitableTimer(self.timer.0, &due, 0, None, null(), 0) } == 0 {
            self.cancel()
        }
    }
}
impl Drop for Animation {
    fn drop(&mut self) {
        self.cancel();
    }
}

unsafe extern "system" fn host_proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    unsafe {
        match m {
            WM_COPYDATA => ipc::receive(h, w, l),
            x if x != 0 && TASKBAR.get() == Some(&x) => {
                PostMessageW(h, RESTORE_TRAY, 0, 0);
                0
            }
            CALLBACK => {
                match l as u32 {
                    WM_LBUTTONDBLCLK => {
                        PostMessageW(h, OPEN, 0, 0);
                    }
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        PostMessageW(h, MENU, 0, 0);
                    }
                    _ => {}
                }
                0
            }
            WM_ENDSESSION if w == 0 => 0,
            WM_CLOSE | WM_ENDSESSION => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}

pub fn run() -> io::Result<()> {
    unsafe {
        if std::env::args_os().any(|arg| arg == "--settings") {
            let Some(_instance) = ipc::Instance::claim(true)? else {
                return Ok(());
            };
            return crate::panel::run();
        }
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let Some(_instance) = ipc::Instance::claim(false)? else {
            return Ok(());
        };
        register(HOST_NAME, Some(host_proc))?;
        let host = Window::new(HOST_NAME, WS_EX_TOOLWINDOW)?;
        let mut anim = Animation::new()?;
        let _hook = focus::Hook::new(host.0, EVENT_SYSTEM_FOREGROUND)?;
        let _switch = focus::Hook::new(host.0, EVENT_SYSTEM_SWITCHEND)?;
        let _restore_hook = focus::Hook::new(host.0, EVENT_SYSTEM_MINIMIZEEND)?;
        let mut restore = restore::Restore::default();
        let mut switches = crate::trigger::Switch::default();
        let mut tray = tray::Tray::new(host.0)?;
        let mut panel = ipc::Panel::default();
        TASKBAR.get_or_init(|| RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
        let watch = ipc::Watch::new()?;
        let mut config = Config::load().unwrap_or_default();
        let mut enabled = true;
        let mut keys = None;
        let mut target = GetForegroundWindow();

        let mut last = target;
        let mut selector = None;
        loop {
            if enabled && config.trigger == crate::config::Trigger::AltTab {
                if keys.is_none() {
                    keys = shortcut::Listener::install(host.0);
                }
            } else {
                keys = None;
            }
            let child = panel.handle();
            let handles = [anim.timer.0, watch.0, child];
            let event = MsgWaitForMultipleObjectsEx(
                if child.is_null() { 2 } else { 3 },
                handles.as_ptr(),
                restore.poll(&mut anim, &config),
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            if event == WAIT_FAILED {
                return Err(io::Error::last_os_error());
            }
            if event == WAIT_OBJECT_0 {
                anim.tick();
            }
            if event == WAIT_OBJECT_0 + 1 {
                watch.rearm()?;
                // 合并编辑器的截断、写入、重命名通知。空闲期间没有此计时器。
                if SetTimer(host.0, RELOAD, 55, None) == 0 {
                    return Err(io::Error::last_os_error());
                }
            }
            if !child.is_null() && event == WAIT_OBJECT_0 + 2 {
                panel.reap();
            }
            let mut msg: MSG = zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                match msg.message {
                    WM_QUIT => return Ok(()),
                    WM_TIMER if msg.hwnd == host.0 && msg.wParam == RELOAD => {
                        KillTimer(host.0, RELOAD);
                        if let Ok(updated) = Config::load() {
                            restore.cancel();
                            config = updated;
                            switches = Default::default();
                        }
                    }
                    WM_INPUT if msg.hwnd == host.0 => {
                        if enabled
                            && config.trigger == crate::config::Trigger::AltTab
                            && let Some(key) = keys.as_ref().and_then(|k| k.event(msg.lParam))
                            && let Some(window) = switches.shortcut(key, msg.time)
                            && window as HWND == target
                            && target == GetForegroundWindow()
                        {
                            restore.request(target, &mut anim, &config);
                        }
                        DispatchMessageW(&msg);
                    }
                    RESTORING => restore.notice(msg.wParam as HWND, msg.lParam as u32, &mut anim),
                    SELECTOR => {
                        restore.cancel();
                        anim.cancel();
                        if enabled {
                            selector = Some(msg.lParam as u32);
                        }
                    }
                    FOCUS | SWITCH_END => {
                        let h = msg.wParam as HWND;
                        let ended = msg.message == SWITCH_END;
                        if h.is_null() {
                            continue;
                        }
                        if !ended {
                            // Win10 的切换器会先把焦点交给临时窗口，不能在此消耗切换标记。
                            if focus::class_name(h) == "ForegroundStaging"
                                || h != GetForegroundWindow()
                            {
                                continue;
                            }
                            let selected = selector
                                .take()
                                .is_some_and(|t| (msg.lParam as u32).wrapping_sub(t) < 60000);
                            if h == last {
                                if selected {
                                    switches = Default::default();
                                }
                                continue;
                            }
                            restore.cancel();
                            anim.cancel();
                            if panel.owns(h) {
                                last = h;
                                switches = Default::default();
                                continue;
                            }
                            if !focus::candidate(h) {
                                continue;
                            }
                            last = h;
                            target = h;
                            if enabled && selected {
                                switches = Default::default();
                                restore.request(h, &mut anim, &config);
                                continue;
                            }
                        }
                        if enabled
                            && switches.accept(config.trigger, msg.wParam, msg.lParam as u32, ended)
                            && h == last
                            && h == GetForegroundWindow()
                        {
                            restore.request(h, &mut anim, &config);
                        }
                    }
                    OPEN => panel.open(),
                    SHOW_PREVIEW => {
                        restore.cancel();
                        if let Some(c) = ipc::draft() {
                            anim.start(msg.wParam as HWND, &c);
                        }
                    }
                    MENU => {
                        restore.cancel();
                        anim.cancel();
                        match tray.menu(enabled) {
                            1 => {
                                enabled = !enabled;
                                selector = None;
                                switches = Default::default();
                                tray.update(enabled, false);
                            }
                            2 if anim.start(target, &config) => {}
                            2 | 3 => panel.open(),
                            4 => {
                                if let Err(e) = startup::set(!startup::enabled()) {
                                    error(&format!("开机自启更新失败\n{e}"))
                                }
                            }
                            5 => return Ok(()),
                            _ => {}
                        }
                    }
                    RESTORE_TRAY => {
                        tray.update(enabled, true);
                    }
                    _ => {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
        }
    }
}

pub fn error(s: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(s).as_ptr(),
            wide("FocusHighlight").as_ptr(),
            MB_ICONERROR,
        );
    }
}
