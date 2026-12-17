//! In-memory Present timing only. No frame capture or trace files.
use crate::{
    game::{Network, Session},
    model::wide,
};
use std::{
    collections::VecDeque,
    ptr::null,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{Foundation::ERROR_ALREADY_EXISTS, System::Diagnostics::Etw::*},
    core::GUID,
};

const D3D: GUID = GUID::from_u128(0x783aca0a_790e_4d7f_8451_aa850511c6b9);
const DXGI: GUID = GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);
#[derive(Default)]
struct Buffer {
    pid: u32,
    source: u32,
    events: VecDeque<i64>,
}
unsafe extern "system" fn present(p: *mut EVENT_RECORD) {
    unsafe {
        if p.is_null() {
            return;
        }
        let e = &*p;
        if e.UserContext.is_null() || e.UserData.is_null() {
            return;
        }
        let h = &e.EventHeader;
        let dx = h.ProviderId.data1 == DXGI.data1 && h.EventDescriptor.Id == 42;
        if !dx && !(h.ProviderId.data1 == D3D.data1 && h.EventDescriptor.Id == 1) {
            return;
        }
        if dx
            && e.UserDataLength >= 16
            && (std::ptr::read_unaligned(e.UserData.cast::<u8>().add(12).cast::<u32>()) & 1) != 0
        {
            return;
        }
        let lock = &*e.UserContext.cast::<Mutex<Buffer>>();
        if let Ok(mut b) = lock.lock() {
            if b.pid != h.ProcessId || b.source != 0 && b.source != h.ProviderId.data1 {
                return;
            }
            b.source = h.ProviderId.data1;
            if b.events.len() >= 8192 {
                b.events.pop_front();
            }
            b.events.push_back(h.TimeStamp)
        }
    }
}
#[repr(C)]
struct Props {
    header: EVENT_TRACE_PROPERTIES,
    strings: [u16; 256],
}
impl Props {
    fn new() -> Self {
        let mut p = Self {
            header: Default::default(),
            strings: [0; 256],
        };
        p.header.Wnode.BufferSize = size_of::<Self>() as u32;
        p.header.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        p.header.Wnode.ClientContext = 1;
        p.header.LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        p.header.BufferSize = 16;
        p.header.MinimumBuffers = 4;
        p.header.MaximumBuffers = 64;
        p.header.LogFileMode = EVENT_TRACE_REAL_TIME_MODE | EVENT_TRACE_NO_PER_PROCESSOR_BUFFERING;
        p.header.FlushTimer = 1;
        p
    }
}
pub struct Trace {
    handle: CONTROLTRACE_HANDLE,
    buffer: Arc<Mutex<Buffer>>,
}
impl Trace {
    pub fn start(pid: u32) -> Option<Self> {
        unsafe {
            let mut props = Props::new();
            // One fixed name. Windows keeps a session whose owner was ended from Task
            // Manager and allows only a few dozen, so take over our own leftover.
            let mut name = wide("MW2Control.Rust.Presents");
            let mut handle = CONTROLTRACE_HANDLE::default();
            let mut rc = StartTraceW(&mut handle, name.as_ptr(), &mut props.header);
            if rc == ERROR_ALREADY_EXISTS {
                let mut left = Props::new();
                ControlTraceW(
                    CONTROLTRACE_HANDLE::default(),
                    name.as_ptr(),
                    &mut left.header,
                    EVENT_TRACE_CONTROL_STOP,
                );
                props = Props::new();
                rc = StartTraceW(&mut handle, name.as_ptr(), &mut props.header);
            }
            if rc != 0 {
                return None;
            }
            let buffer = Arc::new(Mutex::new(Buffer {
                pid,
                ..Default::default()
            }));
            let trace = Self {
                handle,
                buffer: buffer.clone(),
            };
            let mut enabled = false;
            for (provider, id) in [(D3D, 1u16), (DXGI, 42u16)] {
                let filter = EVENT_FILTER_EVENT_ID {
                    FilterIn: true,
                    Reserved: 0,
                    Count: 1,
                    Events: [id],
                };
                let mut desc = [
                    EVENT_FILTER_DESCRIPTOR {
                        Ptr: std::ptr::from_ref(&pid) as u64,
                        Size: 4,
                        Type: EVENT_FILTER_TYPE_PID,
                    },
                    EVENT_FILTER_DESCRIPTOR {
                        Ptr: std::ptr::from_ref(&filter) as u64,
                        Size: size_of_val(&filter) as u32,
                        Type: EVENT_FILTER_TYPE_EVENT_ID,
                    },
                ];
                let params = ENABLE_TRACE_PARAMETERS {
                    Version: ENABLE_TRACE_PARAMETERS_VERSION_2,
                    FilterDescCount: 2,
                    EnableFilterDesc: desc.as_mut_ptr(),
                    ..Default::default()
                };
                enabled |= EnableTraceEx2(
                    handle,
                    &provider,
                    EVENT_CONTROL_CODE_ENABLE_PROVIDER,
                    5,
                    u64::MAX,
                    0,
                    1000,
                    &params,
                ) == 0;
            }
            if !enabled {
                return None;
            }
            let mut file = EVENT_TRACE_LOGFILEW {
                LoggerName: name.as_mut_ptr(),
                ..Default::default()
            };
            file.Anonymous1.ProcessTraceMode =
                PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
            file.Anonymous2.EventRecordCallback = Some(present);
            file.Context = Arc::as_ptr(&buffer).cast_mut().cast();
            let consumer = OpenTraceW(&mut file);
            if consumer.Value == u64::MAX {
                return None;
            }
            let th = std::thread::Builder::new()
                .name("MW2 presents".into())
                .spawn(move || {
                    ProcessTrace(&consumer, 1, null(), null());
                    CloseTrace(consumer);
                    drop(buffer);
                    drop(name);
                });
            // The thread owns all it reads and ends once the session stops.
            if th.is_ok() {
                Some(trace)
            } else {
                CloseTrace(consumer);
                None
            }
        }
    }
}
impl Drop for Trace {
    fn drop(&mut self) {
        unsafe {
            // Do not wait for the reader. It can take a second to drain, and the
            // same thread serves the tray and the shortcut.
            let mut p = Props::new();
            ControlTraceW(self.handle, null(), &mut p.header, EVENT_TRACE_CONTROL_STOP);
        }
    }
}
#[derive(Default)]
pub struct Metrics {
    times: VecDeque<i64>,
    cycles: VecDeque<(Instant, u32)>,
    pings: VecDeque<(Instant, u32)>,
    prev: Option<(u32, u32)>,
    score: Option<u32>,
    last: Option<Instant>,
    scratch: Vec<i64>,
    pub fps: Option<f32>,
    pub low: Option<f32>,
    pub ms: Option<f32>,
    pub ping: Option<f32>,
    pub scored: bool,
    pub jitter: Option<f32>,
    pub frames: VecDeque<f32>,
    pub net: VecDeque<f32>,
}
pub fn metric(v: Option<f32>, places: usize) -> String {
    v.map_or_else(|| "—".to_owned(), |n| format!("{n:.places$}"))
}
fn push(q: &mut VecDeque<f32>, n: f32) {
    if q.len() >= 60 {
        q.pop_front();
    }
    q.push_back(n)
}
impl Metrics {
    fn frame(&mut self, stamp: i64, now: Instant) {
        if self.times.back().is_some_and(|t| stamp <= *t) {
            return;
        }
        if self.times.back().is_some_and(|t| stamp - *t > 20_000_000) {
            self.times.clear();
            self.frames.clear()
        }
        while self.times.len() >= 8192
            || self.times.front().is_some_and(|t| stamp - *t > 50_000_000)
        {
            self.times.pop_front();
        }
        self.times.push_back(stamp);
        self.last = Some(now);
    }
    fn compute(&mut self, now: Instant, count: Option<u32>, network: Option<Network>) {
        self.fps = None;
        self.low = None;
        self.jitter = None;
        if self
            .last
            .is_some_and(|time| now.duration_since(time).as_millis() <= 1800)
            && self.times.len() >= 3
        {
            let t = *self.times.back().unwrap();
            let index = self.times.partition_point(|v| t - *v > 10_000_000);
            let span = t - self.times[index];
            if span >= 2_500_000 {
                self.fps = Some((self.times.len() - index - 1) as f32 * 1e7 / span as f32);
                if self.times.len() >= 101 {
                    self.scratch.clear();
                    self.scratch.extend(
                        self.times
                            .iter()
                            .zip(self.times.iter().skip(1))
                            .map(|(a, b)| b - a),
                    );
                    let n = self.scratch.len().div_ceil(100);
                    self.scratch.select_nth_unstable_by(n - 1, |a, b| b.cmp(a));
                    self.low = Some(n as f32 * 1e7 / self.scratch[..n].iter().sum::<i64>() as f32);
                }
            }
        }
        if let Some(value) = count {
            if self.cycles.back().is_some_and(|&(_, n)| value < n) {
                self.cycles.clear()
            }
            self.cycles.push_back((now, value));
            while self.cycles.len() > 64
                || self
                    .cycles
                    .front()
                    .is_some_and(|&(t, _)| now.duration_since(t).as_millis() > 1100)
            {
                self.cycles.pop_front();
            }
            if let Some(&(t, n)) = self.cycles.front()
                && self.fps.is_none()
                && value > n
                && now.duration_since(t).as_millis() >= 450
            {
                self.fps = Some((value - n) as f32 / now.duration_since(t).as_secs_f32());
            }
        }
        self.fps = self.fps.filter(|n| *n > 0. && *n <= 2000.);
        self.ms = self.fps.map(|n| 1000. / n);
        if self
            .pings
            .back()
            .is_some_and(|(t, _)| now.duration_since(*t) > Duration::from_secs(2))
        {
            self.pings.clear();
            self.net.clear();
        }
        // MW2 refreshes the scoreboard table only now and then, mostly while it is open.
        // Show its number, as the game does, but take graph and jitter from the delay
        // the client measures for every snapshot.
        if let Some(Network {
            clock: c,
            live: n,
            score,
        }) = network
            && (1..999).contains(&n)
            && self.prev.is_none_or(|old| c.0 != old.0 && c.1 != old.1)
        {
            if self.prev.is_some_and(|old| c.0 < old.0 || c.1 < old.1) {
                self.pings.clear();
                self.net.clear();
            }
            self.prev = Some(c);
            self.score = score;
            self.pings.push_back((now, n));
            while self.pings.len() > 60
                || self
                    .pings
                    .front()
                    .is_some_and(|(t, _)| now.duration_since(*t) > Duration::from_secs(10))
            {
                self.pings.pop_front();
            }
        }
        let live = self.pings.back().map(|(_, n)| *n as f32);
        self.scored = self.score.is_some();
        self.ping = live.map(|n| self.score.map_or(n, |s| s as f32));
        if self.pings.len() >= 3 {
            self.jitter = Some(
                self.pings
                    .iter()
                    .zip(self.pings.iter().skip(1))
                    .map(|(a, b)| a.1.abs_diff(b.1))
                    .sum::<u32>() as f32
                    / (self.pings.len() - 1) as f32,
            );
        }
        push(&mut self.frames, self.ms.unwrap_or(0.));
        push(&mut self.net, live.unwrap_or(0.))
    }
    pub fn sample(&mut self, s: &Session, trace: Option<&Trace>, fps: bool, ping: bool) {
        let now = Instant::now();
        if let Some(t) = trace
            && let Ok(mut b) = t.buffer.lock()
        {
            for ts in b.events.drain(..) {
                self.frame(ts, now);
            }
        }
        self.compute(
            now,
            if fps { s.frames() } else { None },
            if ping { s.network() } else { None },
        );
    }
}
#[cfg(test)]
mod test {
    use super::*;
    // Needs administrator rights, and would interrupt a running overlay. Run by hand.
    #[test]
    #[ignore]
    fn leftover_session_is_taken_over() {
        let me = std::process::id();
        let first = Trace::start(me).expect("tracing");
        // The old owner is gone without a word.
        std::mem::forget(first);
        let start = Instant::now();
        let second = Trace::start(me).expect("takeover");
        drop(second);
        assert!(start.elapsed() < Duration::from_millis(900));
        drop(Trace::start(me).expect("free again"));
    }
    #[test]
    fn bounded_and_reliable() {
        let mut m = Metrics::default();
        let now = Instant::now();
        for i in 0..10001 {
            m.frame(i * 40000, now)
        }
        let net = |a, b, live, score| {
            Some(Network {
                clock: (a, b),
                live,
                score,
            })
        };
        m.compute(now, None, net(30, 200, 51, None));
        assert_eq!((m.ping, m.scored), (Some(51.), false));
        assert!((m.fps.unwrap() - 250.).abs() < 0.1);
        assert_eq!(m.low, Some(250.));
        assert!(m.times.len() < 1300);
        m.compute(now, None, net(31, 205, 54, Some(40)));
        m.compute(now, None, net(32, 208, 53, Some(40)));
        // The table still says 40. The connection moved, and that is what counts here.
        assert_eq!((m.ping, m.scored), (Some(40.), true));
        assert_eq!(m.jitter, Some(2.));
        assert_eq!(m.net.back(), Some(&53.));
        m.compute(now, None, net(2, 3, 66, Some(40)));
        assert_eq!(m.jitter, None);
        m.compute(now + Duration::from_secs(3), None, None);
        assert_eq!(m.ping, None);
        assert_eq!(m.fps, None);
    }
}
