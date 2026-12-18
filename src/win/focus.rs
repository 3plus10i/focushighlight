use super::*;
use crate::raster::Shape;
use windows_sys::Win32::{Graphics::Dwm::*, UI::Accessibility::*};

pub struct Hook(HWINEVENTHOOK);
thread_local! {static HOST:std::cell::Cell<HWND>=const{std::cell::Cell::new(null_mut())};}
unsafe extern "system" fn changed(
    _: HWINEVENTHOOK,
    event: u32,
    h: HWND,
    _: i32,
    _: i32,
    _: u32,
    time: u32,
) {
    // OUTOFCONTEXT 将回调派送到安装线程。只投递句柄，避免回调重入绘制逻辑。
    unsafe {
        let msg = if event == EVENT_SYSTEM_MINIMIZEEND {
            RESTORING
        } else if event == EVENT_SYSTEM_SWITCHEND {
            SWITCH_END
        } else if matches!(
            class_name(h).as_str(),
            "MultitaskingViewFrame" | "TaskSwitcherWnd"
        ) {
            SELECTOR
        } else {
            FOCUS
        };
        PostMessageW(HOST.get(), msg, h as usize, time as isize);
    }
}
impl Hook {
    pub fn new(h: HWND, event: u32) -> io::Result<Self> {
        HOST.set(h);
        let hook = unsafe {
            SetWinEventHook(
                event,
                event,
                null_mut(),
                Some(changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if hook.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(hook))
        }
    }
}
impl Drop for Hook {
    fn drop(&mut self) {
        unsafe {
            UnhookWinEvent(self.0);
        }
    }
}

fn attribute<T: Default>(h: HWND, key: i32) -> Option<T> {
    let mut value = T::default();
    let hr = unsafe {
        DwmGetWindowAttribute(
            h,
            key as u32,
            (&mut value as *mut T).cast(),
            size_of::<T>() as u32,
        )
    };
    (hr >= 0).then_some(value)
}
pub fn class_name(h: HWND) -> String {
    let mut name = [0u16; 128];
    let len = unsafe { GetClassNameW(h, name.as_mut_ptr(), 128) } as usize;
    String::from_utf16_lossy(&name[..len])
}
pub fn candidate(h: HWND) -> bool {
    unsafe {
        if h.is_null() || h == GetShellWindow() || h == GetDesktopWindow() {
            return false;
        }
        let class = class_name(h);
        if matches!(
            class.as_str(),
            "" | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Progman"
                | "WorkerW"
                | "ForegroundStaging"
                | "MultitaskingViewFrame"
                | "TaskSwitcherWnd"
                | "XamlExplorerHostIslandWindow"
                | "#32768"
                | "Windows.UI.Core.CoreWindow"
                | "FocusHighlight.Host"
                | "FocusHighlight.Edge"
        ) {
            return false;
        }
        true
    }
}

pub fn bounds(h: HWND, c: &Config) -> Option<(POINT, Shape)> {
    unsafe {
        if !candidate(h) || IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
            return None;
        }
        if attribute::<u32>(h, DWMWA_CLOAKED).unwrap_or(0) != 0 {
            return None;
        }
        let mut r: RECT = zeroed();
        if DwmGetWindowAttribute(
            h,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&mut r as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        ) < 0
            && GetWindowRect(h, &mut r) == 0
        {
            return None;
        }
        let mut m: MONITORINFO = zeroed();
        m.cbSize = size_of::<MONITORINFO>() as u32;
        let mut inside = IsZoomed(h) != 0;
        let monitor = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        if GetMonitorInfoW(monitor, &mut m) != 0 {
            let b = m.rcMonitor;
            inside |=
                r.left == b.left && r.top == b.top && r.right == b.right && r.bottom == b.bottom;
            if inside {
                r.left = r.left.max(b.left);
                r.top = r.top.max(b.top);
                r.right = r.right.min(b.right);
                r.bottom = r.bottom.min(b.bottom);
            }
        }
        let w = r.right.checked_sub(r.left)?;
        let height = r.bottom.checked_sub(r.top)?;
        if !(2..=65536).contains(&w) || !(2..=65536).contains(&height) {
            return None;
        }
        Some((
            POINT {
                x: r.left,
                y: r.top,
            },
            Shape::new(w, height, inside, c),
        ))
    }
}
