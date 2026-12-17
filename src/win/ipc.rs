use super::*;
use std::{
    cell::RefCell,
    os::windows::ffi::OsStrExt,
    process::{Child, Command},
};
use windows_sys::Win32::{Storage::FileSystem::*, System::DataExchange::COPYDATASTRUCT};

pub const TITLE: &str = "FocusHighlight 设置";
const PREVIEW: usize = 0x464831;
thread_local! {static DRAFT:RefCell<Option<Config>>=const{RefCell::new(None)};}

pub(super) struct Instance(#[allow(dead_code)] Handle);
impl Instance {
    pub fn claim(panel: bool) -> io::Result<Option<Self>> {
        let name = if panel {
            r"Local\FocusHighlight.Settings"
        } else {
            r"Local\FocusHighlight.Host"
        };
        unsafe {
            let handle = CreateMutexW(null(), 0, wide(name).as_ptr());
            let e = GetLastError();
            if handle.is_null() {
                return Err(io::Error::from_raw_os_error(e as i32));
            }
            let guard = Self(Handle(handle));
            if e == ERROR_ALREADY_EXISTS {
                // 只在两个实例同时启动、首个窗口尚在创建时短暂等待。
                for _ in 0..80 {
                    if panel && raise_panel() {
                        break;
                    }
                    if !panel {
                        let host = find_host();
                        if !host.is_null() {
                            let mut pid = 0;
                            GetWindowThreadProcessId(host, &mut pid);
                            AllowSetForegroundWindow(pid);
                            PostMessageW(host, OPEN, 0, 0);
                            break;
                        }
                    }
                    Sleep(25);
                }
                return Ok(None);
            }
            Ok(Some(guard))
        }
    }
}
fn find_host() -> HWND {
    unsafe { FindWindowW(wide(HOST_NAME).as_ptr(), null()) }
}
fn panel_window() -> HWND {
    unsafe { FindWindowW(null(), wide(TITLE).as_ptr()) }
}
fn raise_panel() -> bool {
    unsafe {
        let h = panel_window();
        if h.is_null() {
            return false;
        }
        if IsIconic(h) != 0 {
            ShowWindowAsync(h, SW_RESTORE);
        }
        SetForegroundWindow(h);
        true
    }
}

#[derive(Default)]
pub struct Panel(Option<Child>);
impl Panel {
    pub fn handle(&self) -> HANDLE {
        use std::os::windows::io::AsRawHandle;
        self.0
            .as_ref()
            .map_or(null_mut(), |child| child.as_raw_handle())
    }
    pub fn reap(&mut self) {
        // 进程句柄变为有信号时立即关闭，不在空闲时轮询。
        self.0 = None;
    }
    pub fn open(&mut self) {
        if raise_panel() {
            return;
        }
        if let Some(p) = &mut self.0
            && matches!(p.try_wait(), Ok(None))
        {
            return;
        }
        match std::env::current_exe().and_then(|path| Command::new(path).arg("--settings").spawn())
        {
            Ok(child) => self.0 = Some(child),
            Err(e) => error(&format!("无法打开设置\n{e}")),
        }
    }
    pub fn owns(&self, h: HWND) -> bool {
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(h, &mut pid);
        }
        self.0.as_ref().is_some_and(|p| p.id() == pid)
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        let h = panel_window();
        if !h.is_null() && self.owns(h) {
            unsafe {
                PostMessageW(h, WM_CLOSE, 0, 0);
            }
        }
    }
}

// 仅显式预览时发送草稿，保存由文件系统通知触发。发送期间字节切片保持有效。
pub fn preview(c: &Config) -> bool {
    let host = find_host();
    if host.is_null() {
        return false;
    }
    let Ok(data) = toml::to_string(c) else {
        return false;
    };
    let msg = COPYDATASTRUCT {
        dwData: PREVIEW,
        cbData: data.len() as u32,
        lpData: data.as_ptr().cast_mut().cast(),
    };
    let mut result = 0;
    unsafe {
        SendMessageTimeoutW(
            host,
            WM_COPYDATA,
            GetForegroundWindow() as usize,
            &msg as *const _ as isize,
            SMTO_ABORTIFHUNG,
            500,
            &mut result,
        ) != 0
            && result == 1
    }
}

pub unsafe fn receive(host: HWND, w: usize, l: isize) -> isize {
    unsafe {
        if l == 0 || w == 0 || w != GetForegroundWindow() as usize {
            return 0;
        }
        let msg = &*(l as *const COPYDATASTRUCT);
        if msg.dwData != PREVIEW || msg.cbData > 4096 || msg.lpData.is_null() {
            return 0;
        }
        let bytes = std::slice::from_raw_parts(msg.lpData.cast(), msg.cbData as usize);
        let Some(c) = std::str::from_utf8(bytes).ok().and_then(Config::parse) else {
            return 0;
        };
        DRAFT.replace(Some(c));
        PostMessageW(host, SHOW_PREVIEW, w, 0) as isize
    }
}
pub fn draft() -> Option<Config> {
    DRAFT.take()
}

pub struct Watch(pub HANDLE);
impl Watch {
    pub fn new() -> io::Result<Self> {
        let dir = crate::config::folder()?;
        let path: Vec<u16> = dir.as_os_str().encode_wide().chain([0]).collect();
        let h = unsafe {
            FindFirstChangeNotificationW(
                path.as_ptr(),
                0,
                FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_LAST_WRITE
                    | FILE_NOTIFY_CHANGE_SIZE,
            )
        };
        if h == INVALID_HANDLE_VALUE {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(h))
        }
    }
    pub fn rearm(&self) -> io::Result<()> {
        if unsafe { FindNextChangeNotification(self.0) } == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            FindCloseChangeNotification(self.0);
        }
    }
}
