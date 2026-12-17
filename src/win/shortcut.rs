use super::*;
use crate::trigger::Shortcut;
use windows_sys::Win32::UI::Input::{KeyboardAndMouse::*, *};

pub struct Listener;
impl Listener {
    // 后台接收系统原始输入，不替换、不拦截系统快捷键。
    pub fn install(host: HWND) -> Option<Self> {
        let d = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 6,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: host,
        };
        (unsafe { RegisterRawInputDevices(&d, 1, size_of::<RAWINPUTDEVICE>() as u32) } != 0)
            .then_some(Self)
    }
    pub fn event(&self, l: isize) -> Option<Shortcut> {
        unsafe {
            let mut data: RAWINPUT = zeroed();
            let mut size = size_of::<RAWINPUT>() as u32;
            if GetRawInputData(
                l as HRAWINPUT,
                RID_INPUT,
                (&mut data as *mut RAWINPUT).cast(),
                &mut size,
                size_of::<RAWINPUTHEADER>() as u32,
            ) == u32::MAX
                || data.header.dwType != RIM_TYPEKEYBOARD
            {
                return None;
            }
            let k = data.data.keyboard;
            let down = (k.Flags as u32 & RI_KEY_BREAK) == 0;
            // 其他键直接丢弃，不转换为字符，也不保留输入内容。
            match k.VKey {
                VK_MENU | VK_LMENU | VK_RMENU => Some(if down {
                    Shortcut::AltDown
                } else {
                    Shortcut::AltUp
                }),
                VK_TAB if down => Some(Shortcut::Tab),
                VK_ESCAPE if down => Some(Shortcut::Cancel),
                _ => None,
            }
        }
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        let d = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 6,
            dwFlags: RIDEV_REMOVE,
            hwndTarget: null_mut(),
        };
        unsafe {
            RegisterRawInputDevices(&d, 1, size_of::<RAWINPUTDEVICE>() as u32);
        }
    }
}
