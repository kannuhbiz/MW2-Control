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
fn premultiplied(c: u32, a: u32) -> u32 {
    let part = |shift: u32| (((c >> shift) & 255) * a / 255) << shift;
    a << 24 | part(16) | part(8) | part(0)
}
fn over(top: u32, under: u32) -> u32 {
    let rest = 255 - (top >> 24);
    [24, 16, 8, 0]
        .iter()
        .map(|&s| (((top >> s) & 255) + ((under >> s) & 255) * rest / 255).min(255) << s)
        .sum()
}
// Put the panel color under the drawing. Where the panel is clear, a soft shadow
// keeps the readings legible over a bright sky. Walk backwards, so the pixel a
// shadow comes from still holds only the drawing.
fn compose(pixels: &mut [u32], w: usize, offset: usize, bg: u32) {
    let back = premultiplied(0x0e151e, 255 * bg / 100);
    for i in (0..pixels.len()).rev() {
        let cast = if i % w >= offset && i >= offset * w {
            pixels[i - offset * w - offset] >> 24
        } else {
            0
        };
        let shadow = (cast * 7 / 10 * (100 - bg) / 100) << 24;
        pixels[i] = over(pixels[i], over(shadow, back));
    }
}
// The same headroom as the previous client. A range from zero hid every change.
fn bounds(values: &VecDeque<f32>) -> Option<(f32, f32)> {
    let seen = || values.iter().copied().filter(|v| *v > 0.);
    let low = seen().reduce(f32::min)? * 0.82;
    Some((low, (seen().fold(0., f32::max) * 1.06).max(low + 1.)))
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
    opacity: u32,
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
                opacity: 100,
            })
        }
    }
    fn s(&self, v: i32) -> i32 {
        (v as f32 * self.factor).round() as i32
    }
    fn label(&self, x: i32, y: i32, size: usize, c: u32, v: &str) {
        unsafe {
            let str = wide(v);
            let len = (str.len() - 1) as i32;
            let old = SelectObject(self.dc, self.fonts[size]);
            SetTextColor(self.dc, 0xffffff);
            let mut area = SIZE::default();
            GetTextExtentPoint32W(self.dc, str.as_ptr(), len, &mut area);
            TextOutW(self.dc, self.s(x), self.s(y), str.as_ptr(), len);
            SelectObject(self.dc, old);
            self.tint(self.s(x), self.s(y), area.cx, area.cy, c);
        }
    }
    // GDI draws in white and leaves alpha at zero, so the brightness of a pixel
    // without alpha is how much of it the glyph or line covers. Turn that into
    // premultiplied color. Edges then fade out instead of ending in dark pixels.
    fn tint(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        unsafe {
            GdiFlush();
            for py in (y - 2).max(0)..(y + h + 2).min(self.h) {
                for px in (x - 2).max(0)..(x + w + 2).min(self.w) {
                    let pixel = &mut *self.pix.add((py * self.w + px) as usize);
                    if *pixel != 0 && *pixel >> 24 == 0 {
                        let a = ((*pixel >> 8) & 255) * self.opacity / 100;
                        *pixel = premultiplied(c, a);
                    }
                }
            }
        }
    }
    fn plot(&self, values: &VecDeque<f32>, y: i32, c: u32) {
        unsafe {
            let Some((min, max)) = bounds(values) else {
                return;
            };
            let pen = CreatePen(PS_SOLID, self.s(1).max(1), 0xffffff);
            let old = SelectObject(self.dc, pen);
            let mut first = true;
            for (i, v) in values.iter().enumerate() {
                if *v == 0. {
                    first = true;
                    continue;
                }
                let px = self.s(10 + (60 - values.len() + i) as i32 * 220 / 59);
                let py = ((y as f32 + 18. - (v - min) / (max - min) * 17.) * self.factor) as i32;
                if first {
                    MoveToEx(self.dc, px, py, null_mut());
                    first = false;
                } else {
                    LineTo(self.dc, px, py);
                }
            }
            SelectObject(self.dc, old);
            DeleteObject(pen);
            self.tint(self.s(10), self.s(y), self.s(220), self.s(19), c);
        }
    }
    fn draw(&mut self, o: &Overlay, m: &Metrics, fps: bool, net: bool, timed: bool) {
        unsafe {
            let count = (self.w * self.h) as usize;
            self.pix.write_bytes(0, count);
            self.opacity = o.opacity as u32;
            let accent = COLORS[o.color as usize];
            let gray = 0xcbd9df;
            let mut y = 5;
            if fps {
                self.label(10, y, 0, accent, &metric(m.fps, 0));
                self.label(63, y + 8, 2, gray, "FPS");
                if !o.minimal {
                    // Without Windows tracing there are no single frame times to rank.
                    if o.low && timed {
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
                    if m.ping.is_none() {
                        "WAITING"
                    } else if m.scored {
                        "ms    PING"
                    } else {
                        "ms    LIVE"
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
            compose(
                std::slice::from_raw_parts_mut(self.pix, count),
                self.w as usize,
                self.s(1).max(1) as usize,
                o.bg() as u32,
            );
        }
    }
    fn render(&mut self, pos: POINT, o: &Overlay, m: &Metrics, fps: bool, net: bool, timed: bool) {
        self.draw(o, m, fps, net, timed);
        unsafe {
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
    untimed: u32,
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
        // Reading and drawing need no stable play. Only changes to the game do. Stay up
        // through a lag spike, the scoreboard and a map change.
        let ready = matches!(
            watch.phase,
            Phase::Applied | Phase::Partial | Phase::Loading | Phase::Background
        );
        if !p.enabled || (!fps && !net) || !ready {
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
        // Without a shortcut nothing could bring a hidden overlay back.
        if o.shortcut == 0 {
            self.hidden = false;
        }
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
            if self.trace.is_none() && self.untimed != s.pid {
                self.untimed = s.pid;
                log("Frame timing unavailable, 1% low hidden");
            }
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
        if let Some(c) = &mut self.screen {
            c.render(
                locate(rc, w, h, o.corner, (o.inset as f32 * dpi) as i32),
                o,
                &self.metrics,
                fps,
                net,
                self.trace.is_some(),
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
    fn reading() -> Metrics {
        let mut m = Metrics::default();
        (m.fps, m.low, m.ms) = (Some(332.), Some(241.), Some(3.01));
        (m.ping, m.jitter, m.scored) = (Some(48.), Some(3.2), true);
        for i in 0..60 {
            m.frames.push_back(3. + (i as f32 * 0.7).sin() * 0.2);
            m.net
                .push_back(60. + (i % 9) as f32 + if i == 40 { 90. } else { 0. });
        }
        m
    }
    #[test]
    fn readings_stay_clean_at_every_opacity() {
        // Off-screen. The window is created hidden and never shown.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("run-test");
        std::fs::create_dir_all(&dir).unwrap();
        for (bg, opacity, scale) in [(0, 75, 1.125), (0, 100, 2.), (85, 85, 1.), (100, 15, 1.5)] {
            let o = Overlay {
                background_opacity: Some(bg),
                opacity,
                ..Default::default()
            };
            let (w, h) = ((240. * scale) as i32, (124. * scale) as i32);
            let mut c = Canvas::new(w, h, scale).unwrap();
            c.draw(&o, &reading(), true, true, true);
            let pixels = unsafe { std::slice::from_raw_parts(c.pix, (w * h) as usize) }.to_vec();
            for p in &pixels {
                let a = p >> 24;
                assert!([16, 8, 0].iter().all(|s| (p >> s) & 255 <= a), "{p:08x}");
                assert!(a + 2 >= 255 * bg as u32 / 100);
            }
            let bright = pixels.iter().filter(|p| (*p >> 8) & 255 > 25).count();
            assert!(bright > 300, "{bright} bright pixels at {bg}/{opacity}");
            if bg == 0 {
                assert!(pixels.contains(&0));
            }
            let picture = image::RgbaImage::from_fn(w as u32, h as u32, |x, y| {
                // Half dark wall, half bright sky.
                let scene = if x < w as u32 / 2 {
                    0xff3a3f38
                } else {
                    0xffb9cfe2
                };
                let p = over(pixels[(y * w as u32 + x) as usize], scene);
                image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255])
            });
            picture
                .save(dir.join(format!("overlay-{bg}-{opacity}.png")))
                .unwrap();
        }
    }
    #[test]
    fn graph_uses_the_seen_range() {
        assert!(bounds(&VecDeque::from([0., 0.])).is_none());
        let (low, high) = bounds(&VecDeque::from([0., 50., 100.])).unwrap();
        assert!((low - 41.).abs() < 0.01 && (high - 106.).abs() < 0.01);
        let (low, high) = bounds(&VecDeque::from([3., 3.])).unwrap();
        assert!(high - low >= 1.);
    }
}
