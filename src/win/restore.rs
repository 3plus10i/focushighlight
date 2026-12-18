use super::*;
use windows_sys::Win32::System::SystemInformation::GetTickCount;

const RESTORE_MS: u32 = 200;
const RETRY_MS: u32 = 16;
const RETRY_LIMIT: u32 = 200;

fn animations_enabled() -> bool {
    unsafe {
        let mut info: ANIMATIONINFO = zeroed();
        info.cbSize = size_of::<ANIMATIONINFO>() as u32;
        SystemParametersInfoW(SPI_GETANIMATION, info.cbSize, (&raw mut info).cast(), 0) == 0
            || info.iMinAnimate != 0
    }
}

#[derive(Default)]
pub(super) struct Restore {
    recent: Option<(HWND, u32)>,
    pending: Option<(HWND, u32, u32)>,
    started: Option<(HWND, u32)>,
}

impl Restore {
    pub fn cancel(&mut self) {
        self.pending = None;
        self.started = None;
    }

    pub fn notice(&mut self, h: HWND, at: u32, anim: &mut Animation) {
        self.recent = Some((h, at));
        // 前台通知可能先于恢复通知。只重新安排已经通过触发条件的高亮。
        if self
            .started
            .is_some_and(|(w, t)| w == h && at.wrapping_sub(t).cast_signed().unsigned_abs() <= 100)
            && unsafe { GetForegroundWindow() == h }
            && animations_enabled()
        {
            anim.cancel();
            self.started = None;
            self.pending = Some((h, at, RESTORE_MS));
        }
    }

    fn remaining(&self, h: HWND, now: u32) -> Option<u32> {
        let (window, at) = self.recent?;
        (window == h).then_some(())?;
        RESTORE_MS.checked_sub(now.wrapping_sub(at))
    }

    pub fn request(&mut self, h: HWND, anim: &mut Animation, config: &Config) {
        self.cancel();
        let now = unsafe { GetTickCount() };
        let remaining = self.remaining(h, now);
        if remaining.is_some() || unsafe { IsIconic(h) != 0 } {
            let delay = if animations_enabled() {
                remaining.unwrap_or(RESTORE_MS)
            } else {
                0
            };
            self.pending = Some((h, now, delay));
        } else {
            self.started = Some((h, now));
            anim.start(h, config);
        }
    }

    // 复用消息循环的等待超时，空闲时不轮询。
    pub fn poll(&mut self, anim: &mut Animation, config: &Config) -> u32 {
        let Some((h, at, delay)) = self.pending else {
            return INFINITE;
        };
        if unsafe { GetForegroundWindow() != h } {
            self.cancel();
            return INFINITE;
        }
        let elapsed = unsafe { GetTickCount() }.wrapping_sub(at);
        if elapsed < delay {
            return delay - elapsed;
        }
        if !anim.start(h, config) && elapsed < delay + RETRY_LIMIT {
            return RETRY_MS;
        }
        self.cancel();
        INFINITE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restore_delay_is_scoped_and_cancellable() {
        let h = 1usize as HWND;
        let mut r = Restore {
            recent: Some((h, u32::MAX - 49)),
            pending: Some((h, 0, RESTORE_MS)),
            started: None,
        };
        assert_eq!(r.remaining(h, 50), Some(100));
        assert_eq!(r.remaining(null_mut(), 50), None);
        assert_eq!(r.remaining(h, 151), None);
        r.cancel();
        assert!(r.pending.is_none());
    }
}
