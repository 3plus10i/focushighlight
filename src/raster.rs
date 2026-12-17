use crate::config::Config;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub w: i32,
    pub h: i32,
    pub corner: i32,
    pub width: i32,
    pub glow: i32,
    pub pad: i32,
    pub rgb: [u8; 3],
}

impl Shape {
    pub fn new(w: i32, h: i32, inside: bool, c: &Config) -> Self {
        let glow = if c.glow { c.radius } else { 0 };
        let corner = if inside {
            0
        } else {
            c.corner.min(w.min(h) / 2)
        };
        Self {
            w,
            h,
            corner,
            width: c.width,
            glow,
            pad: if inside { 0 } else { glow },
            rgb: c.rgb(),
        }
    }
    // 上下两条包含完整圆角，两侧填补中间区间。小窗口也不重复混合。
    pub fn tiles(self) -> [Tile; 4] {
        let p = self.pad;
        let (w, h) = (self.w + 2 * p, self.h + 2 * p);
        let band = p + (self.width + self.glow).max(self.corner) + 1;
        let t = band.min((h + 1) / 2);
        let b = band.min(h - t);
        let l = (p + self.width + self.glow).min((w + 1) / 2);
        let r = (p + self.width + self.glow).min(w - l);
        [
            Tile {
                x: -p,
                y: -p,
                w,
                h: t,
            },
            Tile {
                x: -p,
                y: h - b - p,
                w,
                h: b,
            },
            Tile {
                x: -p,
                y: t - p,
                w: l,
                h: h - t - b,
            },
            Tile {
                x: w - r - p,
                y: t - p,
                w: r,
                h: h - t - b,
            },
        ]
    }
    pub fn paint(self, t: Tile, pixels: &mut [u32]) {
        // 用圆角矩形的有符号距离计算覆盖率。直边部分复用同一条梯度。
        let pixel = |d: f32| {
            let gap = (-d).max(d - self.width as f32);
            let edge = (0.5 - gap).clamp(0., 1.);
            let halo = if self.glow > 0 && gap > 0. {
                0.52 * (1. - gap / self.glow as f32).max(0.).powi(3)
            } else {
                0.
            };
            let a = ((edge + (1. - edge) * halo) * 255.).round() as u32;
            let [r, g, b] = self.rgb.map(|v| (v as u32 * a + 127) / 255);
            (a << 24) | (r << 16) | (g << 8) | b
        };
        let r = self.corner;
        let shade = |x: i32, y: i32| {
            let dx = x.min(self.w - 1 - x);
            let dy = y.min(self.h - 1 - y);
            let d = if dx < r && dy < r {
                let a = (r - dx) as f32 - 0.5;
                let b = (r - dy) as f32 - 0.5;
                r as f32 - (a * a + b * b).sqrt()
            } else {
                dx.min(dy) as f32 + 0.5
            };
            pixel(d)
        };
        let n = t.w as usize;
        if t.h == 0 || n == 0 {
            return;
        }
        if t.y > 0 && t.y + t.h < self.h {
            for (i, v) in pixels[..n].iter_mut().enumerate() {
                *v = shade(t.x + i as i32, t.y);
            }
            for j in 1..t.h as usize {
                pixels.copy_within(0..n, j * n);
            }
        } else {
            for (j, row) in pixels.chunks_exact_mut(n).enumerate() {
                let y = t.y + j as i32;
                let a = (self.pad + r.max(self.width + self.glow)).min(t.w / 2) as usize;
                row[a..n - a].fill(shade(self.w / 2, y));
                for i in 0..a {
                    let c = shade(t.x + i as i32, y);
                    row[i] = c;
                    row[n - 1 - i] = c;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inside_edges_are_symmetric() {
        for glow in [true, false] {
            let config = Config {
                glow,
                ..Default::default()
            };
            let shape = Shape::new(1920, 1040, true, &config);
            for (i, t) in shape.tiles().into_iter().enumerate() {
                let mut px = vec![0; (t.w * t.h) as usize];
                shape.paint(t, &mut px);
                let at = |d: i32| {
                    px[match i {
                        0 => d * t.w + t.w / 2,
                        1 => (t.h - 1 - d) * t.w + t.w / 2,
                        2 => t.h / 2 * t.w + d,
                        _ => t.h / 2 * t.w + t.w - 1 - d,
                    } as usize]
                        >> 24
                };
                assert_eq!(at(0), 255);
                assert_eq!(at(4), 255);
                if glow {
                    assert!(at(5) < 128 && at(5) > 0);
                    assert_eq!(at(14), 0);
                }
            }
        }
    }
    #[test]
    fn no_overlap() {
        for (w, h) in [(1, 1), (14, 18), (91, 73), (500, 360)] {
            let s = Shape::new(
                w,
                h,
                false,
                &Config {
                    corner: 12,
                    ..Default::default()
                },
            );
            let mut cells = std::collections::HashMap::new();
            for t in s.tiles() {
                let mut px = vec![0; (t.w * t.h) as usize];
                s.paint(t, &mut px);
                for y in 0..t.h {
                    for x in 0..t.w {
                        let c = px[(y * t.w + x) as usize];
                        assert!(cells.insert((x + t.x, y + t.y), c).is_none());
                        assert!(c & 255 <= c >> 24);
                    }
                }
            }
            // 窄窗口顶部可能落在圆弧的抗锯齿范围内。
            assert!(cells[&(w / 2, 0)] >> 24 >= 245);
            if w > 100 {
                assert!(!cells.contains_key(&(w / 2, h / 2)));
                assert_eq!(cells[&(w / 2, 5)] >> 24, cells[&(w / 2, -1)] >> 24);
            }
        }
    }
}
