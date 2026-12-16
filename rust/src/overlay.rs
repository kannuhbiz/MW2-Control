//! One non-activating layered window, present only during focused gameplay.
use crate::{
    game::{self, Phase, Watcher},
    metrics::{Metrics, Trace, metric},
    model::*,
};
use std::{
    collections::VecDeque,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{RegisterHotKey, UnregisterHotKey},
        WindowsAndMessaging::*,
    },
};
pub const COLORS: [u32; 5] = [0xffc257, 0x55e1bf, 0x83b9ff, 0xeea0fb, 0xffffff];
fn colorref(n: u32) -> u32 {
    (n & 255) << 16 | (n & 0xff00) | (n >> 16)
}
fn locate(r: RECT, w: i32, h: i32, corner: u8, pad: i32) -> POINT {
    POINT {
        x: if corner.is_multiple_of(2) {
            r.left + pad
        } else {
            r.right - w - pad
        }
        .clamp(r.left, r.right - w),
        y: if corner < 2 {
            r.top + pad
        } else {
            r.bottom - h - pad
        }
        .clamp(r.top, r.bottom - h),
    }
}
struct Canvas {
    window: HWND,
    dc: HDC,
    bmp: HBITMAP,
    orig: HGDIOBJ,
    pix: *mut u32,
    w: i32,
    h: i32,
    factor: f32,
    fonts: [HFONT; 3],
}
impl Canvas {
    fn new(w: i32, h: i32, factor: f32) -> Option<Self> {
        unsafe {
            let window = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOPMOST
                    | WS_EX_TOOLWINDOW,
                wide("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                w,
                h,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            if window.is_null() {
                return None;
            }
            let dc = CreateCompatibleDC(null_mut());
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut ptr = null_mut();
            let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, null_mut(), 0);
            if dc.is_null() || bmp.is_null() || ptr.is_null() {
                DeleteObject(bmp);
                DeleteDC(dc);
                DestroyWindow(window);
                return None;
            }
            let orig = SelectObject(dc, bmp);
            SetBkMode(dc, TRANSPARENT as i32);
            let fonts = [21., 14., 11.].map(|n| {
                CreateFontW(
                    -((n * factor).round() as i32),
                    0,
                    0,
                    0,
                    600,
                    0,
                    0,
                    0,
                    1,
                    0,
                    0,
                    ANTIALIASED_QUALITY as u32,
                    0,
                    wide("Segoe UI").as_ptr(),
                )
            });
            Some(Self {
                window,
                dc,
                bmp,
                orig,
                pix: ptr.cast(),
                w,
                h,
                factor,
                fonts,
            })
        }
    }
    fn s(&self, v: i32) -> i32 {
        (v as f32 * self.factor).round() as i32
    }
    fn label(&self, x: i32, y: i32, size: usize, c: u32, v: &str) {
        unsafe {
            let str = wide(v);
            let old = SelectObject(self.dc, self.fonts[size]);
            SetTextColor(self.dc, colorref(c));
            TextOutW(
                self.dc,
                self.s(x),
                self.s(y),
                str.as_ptr(),
                (str.len() - 1) as i32,
            );
            SelectObject(self.dc, old);
        }
    }
    fn plot(&self, values: &VecDeque<f32>, y: i32, c: u32) {
        unsafe {
            let max = values.iter().copied().fold(1f32, f32::max);
            let pen = CreatePen(PS_SOLID, self.s(1).max(1), colorref(c));
            let old = SelectObject(self.dc, pen);
            let mut first = true;
            for (i, v) in values.iter().enumerate() {
                if *v == 0. {
                    first = true;
                    continue;
                }
                let px = self.s(10 + (60 - values.len() + i) as i32 * 220 / 59);
                let py = self.s(y + 18 - (v / max * 17.) as i32);
                if first {
                    MoveToEx(self.dc, px, py, null_mut());
                    first = false;
                } else {
                    LineTo(self.dc, px, py);
                }
            }
            SelectObject(self.dc, old);
            DeleteObject(pen);
        }
    }
    fn render(&self, pos: POINT, o: &Overlay, m: &Metrics, fps: bool, net: bool) {
        unsafe {
            let count = (self.w * self.h) as usize;
            self.pix.write_bytes(0, count);
            let accent = COLORS[o.color as usize];
            let gray = 0xcbd9df;
            let mut y = 5;
            if fps {
                self.label(10, y, 0, accent, &metric(m.fps, 0));
                self.label(63, y + 8, 2, gray, "FPS");
                if !o.minimal {
                    if o.low {
                        self.label(101, y, 2, gray, "1% LOW");
                        self.label(101, y + 12, 1, 0xffffff, &metric(m.low, 0));
                    }
                    if o.time {
                        self.label(167, y, 2, gray, "FRAME ms");
                        self.label(167, y + 12, 1, 0xffffff, &metric(m.ms, 2));
                    }
                    if o.frame_plot {
                        self.plot(&m.frames, y + 31, accent);
                        y += 22;
                    }
                    y += 36;
                }
            }
            if net {
                self.label(10, y, 0, 0x58e0bd, &metric(m.ping, 0));
                self.label(
                    61,
                    y + 8,
                    2,
                    gray,
                    if m.ping.is_some() {
                        "ms    PING"
                    } else {
                        "WAITING"
                    },
                );
                if o.jitter {
                    self.label(167, y, 2, gray, "JITTER ms");
                    self.label(167, y + 12, 1, 0xffffff, &metric(m.jitter, 1))
                }
                if o.net_plot {
                    self.plot(&m.net, y + 31, 0x58e0bd)
                }
            }
            GdiFlush();
            let bg = o.bg() as u32;
            let opacity = o.opacity as u32;
            let back = (255 * bg / 100) << 24
                | (14 * bg / 100) << 16
                | (21 * bg / 100) << 8
                | (30 * bg / 100);
            for pixel in std::slice::from_raw_parts_mut(self.pix, count) {
                let n = *pixel;
                *pixel = if n == 0 {
                    back
                } else {
                    (255 * opacity / 100) << 24
                        | (((n >> 16) & 255) * opacity / 100) << 16
                        | (((n >> 8) & 255) * opacity / 100) << 8
                        | ((n & 255) * opacity / 100)
                };
            }
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            if UpdateLayeredWindow(
                self.window,
                null_mut(),
                &pos,
                &SIZE {
                    cx: self.w,
                    cy: self.h,
                },
                self.dc,
                &POINT { x: 0, y: 0 },
                0,
                &blend,
                ULW_ALPHA,
            ) != 0
                && IsWindowVisible(self.window) == 0
            {
                ShowWindow(self.window, SW_SHOWNOACTIVATE);
            }
        }
    }
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.window);
            SelectObject(self.dc, self.orig);
            DeleteObject(self.bmp);
            for f in self.fonts {
                DeleteObject(f);
            }
            DeleteDC(self.dc);
        }
    }
}
#[derive(Default)]
pub struct Runner {
    screen: Option<Canvas>,
    metrics: Metrics,
    trace: Option<Trace>,
    tried: bool,
    last: Option<Instant>,
    hidden: bool,
    key: u8,
    pid: u32,
}
impl Runner {
    fn reset(&mut self) {
        self.trace = None;
        self.tried = false;
        self.screen = None;
        self.metrics = Metrics::default();
        self.last = None;
    }
    pub fn toggle(&mut self) {
        self.hidden = !self.hidden;
        self.reset()
    }
    fn shortcut(&mut self, owner: HWND, key: u8) {
        if self.key != key {
            unsafe {
                if self.key != 0 {
                    UnregisterHotKey(owner, 77);
                }
                self.key = key;
                if key != 0 && RegisterHotKey(owner, 77, 0x4006, 0x6f + key as u32) == 0 {
                    log("Overlay shortcut unavailable");
                }
            }
        }
    }
    pub fn stop(&mut self, owner: HWND) {
        self.shortcut(owner, 0);
        if self.last.is_some() || self.tried {
            self.reset()
        }
    }
    pub fn update(&mut self, owner: HWND, watch: &Watcher, p: &Prefs) -> bool {
        let fps = p.current().on(FPS);
        let o = &p.overlay;
        let net = p.current().on(NET) && !(fps && o.minimal);
        if !p.enabled || (!fps && !net) || !matches!(watch.phase, Phase::Applied | Phase::Partial) {
            self.stop(owner);
            return false;
        }
        let Some(s) = &watch.session else {
            self.stop(owner);
            return false;
        };
        if self.pid != s.pid {
            self.stop(owner);
            self.hidden = false;
            self.pid = s.pid;
        }
        let Some(rc) = game::area(s.pid) else {
            self.stop(owner);
            return false;
        };
        self.shortcut(owner, o.shortcut);
        if self.hidden {
            return false;
        }
        if self
            .last
            .is_some_and(|l| l.elapsed() < Duration::from_millis(185))
        {
            return true;
        }
        if !fps {
            self.trace = None;
            self.tried = false;
        }
        if fps && !self.tried {
            self.trace = Trace::start(s.pid);
            self.tried = true;
        }
        self.metrics.sample(s, self.trace.as_ref(), fps, net);
        self.last = Some(Instant::now());
        let (dw, dh) = if o.minimal && fps {
            (100, 34)
        } else {
            (
                240,
                8 + if fps {
                    36 + 22 * o.frame_plot as i32
                } else {
                    0
                } + if net { 36 + 22 * o.net_plot as i32 } else { 0 },
            )
        };
        let dpi = unsafe { GetDpiForWindow(GetForegroundWindow()) }.clamp(96, 384) as f32 / 96.;
        let scale = (dpi * o.scale as f32 / 100.)
            .min((rc.right - rc.left) as f32 / dw as f32)
            .min((rc.bottom - rc.top) as f32 / dh as f32);
        let w = (dw as f32 * scale).round() as i32;
        let h = (dh as f32 * scale).round() as i32;
        if self.screen.as_ref().is_none_or(|c| c.w != w || c.h != h) {
            self.screen = Canvas::new(w, h, scale)
        }
        if let Some(c) = &self.screen {
            c.render(
                locate(rc, w, h, o.corner, (o.inset as f32 * dpi) as i32),
                o,
                &self.metrics,
                fps,
                net,
            )
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges() {
        let r = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1080,
        };
        let p = locate(r, 240, 94, 3, 24);
        assert_eq!((p.x, p.y), (-264, 962));
        let p = locate(r, 240, 94, 0, 0);
        assert_eq!(p.x, -1920);
    }
}
