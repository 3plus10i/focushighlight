use crate::config::Trigger;

// 前台切换和系统切换器通知可能先后到达。每次只消费一对相同窗口的通知。
#[derive(Clone, Copy, Debug)]
pub enum Shortcut {
    AltDown,
    Tab,
    Cancel,
    AltUp,
}

#[derive(Default)]
pub struct Switch {
    pending: Option<(usize, u32, bool)>,
    alt: bool,
    tab: Option<u32>,
    released: Option<u32>,
}
impl Switch {
    // 一些切换器未报告结束事件。只保留组合键状态和短时间内的切换时间。
    pub fn shortcut(&mut self, key: Shortcut, time: u32) -> Option<usize> {
        match key {
            Shortcut::AltDown => {
                if !self.alt {
                    self.tab = None;
                    self.released = None;
                }
                self.alt = true;
            }
            Shortcut::Tab if self.alt => self.tab = Some(time),
            Shortcut::Cancel => {
                self.tab = None;
                self.released = None;
            }
            Shortcut::AltUp => {
                self.alt = false;
                if let Some(pressed) = self.tab.take() {
                    if let Some((window, at, false)) = self.pending
                        && at.wrapping_sub(pressed) <= time.wrapping_sub(pressed)
                        && time.wrapping_sub(at) <= 200
                    {
                        self.pending = None;
                        return Some(window);
                    }
                    self.released = Some(time);
                }
            }
            _ => {}
        }
        None
    }

    pub fn accept(&mut self, mode: Trigger, window: usize, time: u32, ended: bool) -> bool {
        if mode == Trigger::Always {
            return !ended;
        }
        if !ended
            && self.released.take().is_some_and(|release| {
                time.wrapping_sub(release).cast_signed().unsigned_abs() <= 200
            })
        {
            self.pending = None;
            return true;
        }
        if let Some((other, at, was_end)) = self.pending
            && was_end != ended
            && other == window
            && time.wrapping_sub(at).cast_signed().unsigned_abs() <= 500
        {
            self.pending = None;
            self.released = None;
            self.tab = None;
            return true;
        }
        self.pending = Some((window, time, ended));
        false
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_before_or_after_activation() {
        use Shortcut::*;
        let mut s = Switch::default();
        s.shortcut(AltDown, 1);
        s.shortcut(Tab, 3);
        assert_eq!(s.shortcut(AltUp, 1500), None);
        assert!(s.accept(Trigger::AltTab, 10, 1510, false));
        assert!(!s.accept(Trigger::AltTab, 10, 1515, true));
        s.shortcut(AltDown, 1700);
        s.shortcut(Tab, 1710);
        assert!(!s.accept(Trigger::AltTab, 11, 1720, false));
        assert_eq!(s.shortcut(AltUp, 1730), Some(11));
        assert!(!s.accept(Trigger::AltTab, 12, 1740, false));
    }
    #[test]
    fn cancel_or_old_shortcut() {
        use Shortcut::*;
        let mut s = Switch::default();
        for (key, time) in [(AltDown, 1), (Tab, 2), (Cancel, 3), (AltUp, 4)] {
            s.shortcut(key, time);
        }
        assert!(!s.accept(Trigger::AltTab, 1, 10, false));
        for (key, time) in [(AltDown, 20), (Tab, 21), (AltUp, 22)] {
            s.shortcut(key, time);
        }
        assert!(!s.accept(Trigger::AltTab, 2, 400, false));
    }
    #[test]
    fn both_orders_and_wrap() {
        for order in [false, true] {
            let mut s = Switch::default();
            assert!(!s.accept(Trigger::AltTab, 1, u32::MAX - 20, order));
            assert!(s.accept(Trigger::AltTab, 1, 5, !order));
            assert!(!s.accept(Trigger::AltTab, 1, 6, !order));
        }
    }
    #[test]
    fn normal_switches() {
        let mut s = Switch::default();
        assert!(!s.accept(Trigger::AltTab, 1, 100, false));
        assert!(!s.accept(Trigger::AltTab, 2, 120, false));
        assert!(!s.accept(Trigger::AltTab, 1, 140, true));
        assert!(!s.accept(Trigger::AltTab, 1, 700, false));
        assert!(s.accept(Trigger::Always, 2, 720, false));
        assert!(!s.accept(Trigger::Always, 2, 721, true));
    }
}
