use super::*;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::System::Registry::*;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APP: &str = "FocusHighlight";
pub fn enabled() -> bool {
    let mut n = 0;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(RUN).as_ptr(),
            wide(APP).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut n,
        ) == ERROR_SUCCESS
    }
}

// 自启状态仅由当前用户的 Run 值表示，载入 TOML 时不写注册表。
pub fn set(on: bool) -> io::Result<()> {
    let key = wide(RUN);
    let name = wide(APP);
    let status = unsafe {
        if on {
            let path = std::env::current_exe()?;
            let cmd: Vec<u16> = std::iter::once(34)
                .chain(path.as_os_str().encode_wide())
                .chain([34, 0])
                .collect();
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                name.as_ptr(),
                REG_SZ,
                cmd.as_ptr().cast(),
                (cmd.len() * 2) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr())
        }
    };
    if status == ERROR_SUCCESS || (!on && status == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(status as i32))
    }
}
