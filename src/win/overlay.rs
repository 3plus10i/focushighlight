use super::*;
use crate::raster::{Shape, Tile};

// 每条边独占一张预乘 BGRA 位图。释放前把原对象选回 DC。
struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    tile: Tile,
}
impl Surface {
    fn new(shape: Shape, tile: Tile) -> io::Result<Self> {
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(io::Error::last_os_error());
            }
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = tile.w;
            info.bmiHeader.biHeight = -tile.h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let mut data = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut data, null_mut(), 0);
            if bitmap.is_null() {
                let err = io::Error::last_os_error();
                DeleteDC(dc);
                return Err(err);
            }
            let old = SelectObject(dc, bitmap);
            let s = Self {
                dc,
                bitmap,
                old,
                tile,
            };
            if old.is_null() {
                return Err(io::Error::last_os_error());
            }
            shape.paint(
                tile,
                std::slice::from_raw_parts_mut(data.cast(), (tile.w * tile.h) as usize),
            );
            Ok(s)
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

unsafe extern "system" fn edge_proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_NCHITTEST => HTTRANSPARENT as isize,
        WM_MOUSEACTIVATE => MA_NOACTIVATE as isize,
        _ => unsafe { DefWindowProcW(h, m, w, l) },
    }
}

pub struct Overlay {
    edges: Vec<Window>,
    images: Vec<Surface>,
    cached: Option<Shape>,
    origin: POINT,
    last: Option<u8>,
}
impl Overlay {
    pub fn new() -> io::Result<Self> {
        register("FocusHighlight.Edge", Some(edge_proc))?;
        // 窗口和位图延迟到第一次有效切换再分配。
        Ok(Self {
            edges: vec![],
            images: vec![],
            cached: None,
            origin: POINT { x: 0, y: 0 },
            last: None,
        })
    }
    pub fn prepare(&mut self, origin: POINT, shape: Shape) -> io::Result<()> {
        self.origin = origin;
        if self.cached == Some(shape) {
            return Ok(());
        }
        self.cached = None;
        self.images.clear();
        for tile in shape.tiles().into_iter().filter(|t| t.w > 0 && t.h > 0) {
            if self.images.len() >= self.edges.len() {
                let flags = WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST;
                self.edges.push(Window::new("FocusHighlight.Edge", flags)?);
            }
            self.images.push(Surface::new(shape, tile)?);
        }
        self.cached = Some(shape);
        Ok(())
    }
    pub fn frame(&mut self, alpha: u8) -> bool {
        if self.last == Some(alpha) || (self.last.is_none() && alpha == 0) {
            return true;
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            for (hw, s) in self.edges.iter().zip(&self.images) {
                let t = s.tile;
                let pt = POINT {
                    x: self.origin.x + t.x,
                    y: self.origin.y + t.y,
                };
                let size = SIZE { cx: t.w, cy: t.h };
                if UpdateLayeredWindow(
                    hw.0,
                    null_mut(),
                    &pt,
                    &size,
                    s.dc,
                    &POINT { x: 0, y: 0 },
                    0,
                    &blend,
                    ULW_ALPHA,
                ) == 0
                {
                    return false;
                }
                if self.last.is_none() {
                    SetWindowPos(
                        hw.0,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
            }
        }
        self.last = Some(alpha);
        true
    }
    pub fn hide(&mut self) {
        for e in &self.edges {
            unsafe {
                ShowWindow(e.0, SW_HIDE);
            }
        }
        self.last = None;
    }
}
