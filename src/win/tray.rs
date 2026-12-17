use super::*;
use windows_sys::Win32::UI::Shell::*;

pub struct Tray {
    data: NOTIFYICONDATAW,
}
impl Tray {
    pub fn new(host: HWND) -> io::Result<Self> {
        unsafe {
            let mut data: NOTIFYICONDATAW = zeroed();
            data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            data.hWnd = host;
            data.uID = 1;
            data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
            data.uCallbackMessage = CALLBACK;
            let size = GetSystemMetrics(SM_CXSMICON);
            data.hIcon = LoadImageW(
                GetModuleHandleW(null()),
                std::ptr::without_provenance(1), // MAKEINTRESOURCEW(1)
                IMAGE_ICON,
                size,
                size,
                LR_DEFAULTCOLOR,
            );
            if data.hIcon.is_null() {
                return Err(io::Error::last_os_error());
            }
            let mut tray = Self { data };
            if !tray.update(true, true) {
                return Err(io::Error::other("无法创建托盘图标"));
            }
            Ok(tray)
        }
    }
    pub fn update(&mut self, enabled: bool, add: bool) -> bool {
        let tip = wide(if enabled {
            "FocusHighlight  已启用"
        } else {
            "FocusHighlight  已暂停"
        });
        self.data.szTip[..tip.len()].copy_from_slice(&tip);
        unsafe { Shell_NotifyIconW(if add { NIM_ADD } else { NIM_MODIFY }, &self.data) != 0 }
    }
    pub fn menu(&self, enabled: bool) -> i32 {
        unsafe {
            let h = self.data.hWnd;
            let m = CreatePopupMenu();
            if m.is_null() {
                return 0;
            }
            let checked = if startup::enabled() {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };
            for (id, text, flags) in [
                (1, if enabled { "暂停" } else { "启用" }, 0),
                (2, "预览效果", 0),
                (3, "设置", 0),
                (4, "开机自启", checked),
                (0, "", MF_SEPARATOR),
                (5, "退出", 0),
            ] {
                AppendMenuW(m, flags, id, wide(text).as_ptr());
            }
            SetMenuDefaultItem(m, 3, 0);
            let mut p: POINT = zeroed();
            GetCursorPos(&mut p);
            SetForegroundWindow(h);
            let id = TrackPopupMenu(
                m,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
                p.x,
                p.y,
                0,
                h,
                null(),
            );
            PostMessageW(h, WM_NULL, 0, 0);
            DestroyMenu(m);
            id
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.data);
            DestroyIcon(self.data.hIcon);
        }
    }
}
