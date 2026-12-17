use crate::config::Config;

impl Config {
    pub fn duration(&self) -> i32 {
        self.fade_in + self.hold + self.fade_out
    }
    // 首次取样预留桌面合成时间。保持段只在终点唤醒，渐出从该点重新对齐。
    pub fn next_sample(&self, ms: f32) -> f32 {
        let step = 1000. / 60.;
        let peak = self.fade_in as f32;
        let fade = peak + self.hold as f32;
        if ms < peak {
            let first = 5.;
            if ms < first {
                first.min(peak)
            } else {
                (first + (((ms - first) / step).floor() + 1.) * step).min(peak)
            }
        } else if ms < fade {
            fade
        } else {
            (fade + (((ms - fade) / step).floor() + 1.) * step).min(self.duration() as f32)
        }
    }

    // 从绝对经过时间取样，即使消息阻塞也不会累积漂移。
    pub fn alpha(&self, ms: f32) -> u8 {
        let t = (ms - self.fade_in as f32 - self.hold as f32).max(0.) / self.fade_out as f32;
        let weight = if ms < self.fade_in as f32 {
            1. - (1. - ms / self.fade_in as f32).powi(2)
        } else if t >= 1. {
            0.
        } else {
            1. - t * t * (3. - 2. * t)
        };
        (255. * weight * self.opacity as f32 / 100.).round() as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schedule() {
        let c = Config::default();
        assert_eq!(c.next_sample(0.), 5.);
        assert_eq!(c.next_sample(29.), 30.);
        assert_eq!(c.next_sample(31.), 100.);
        assert_eq!(c.next_sample(599.9), 600.);
        for i in 0..6000 {
            let ms = i as f32 / 10.;
            assert!(c.next_sample(ms) > ms);
        }
    }
    #[test]
    fn timing() {
        let mut c = Config::default();
        assert_eq!(c.duration(), 600);
        assert_eq!(
            [0, 30, 100, 350, 600].map(|t| c.alpha(t as f32)),
            [0, 230, 230, 115, 0]
        );
        c.fade_in = 0;
        c.hold = 0;
        {
            assert_eq!(c.alpha(0.), 230);
            assert!((1..=500).all(|i| c.alpha(i as f32) <= c.alpha((i - 1) as f32)));
            assert_eq!(c.alpha(500.), 0);
        }
    }
}
