// Modified by Oskar Moszczyński (BlazeCode) for BlazeStitch, an independent fork of ZigZag (Apache-2.0). See NOTICE and the Git history for what changed.
//! The connection to the Skitch, kept by a worker thread so the UI never
//! waits on Bluetooth. The worker connects, runs what the Machine panel
//! asks (send, trace, sew, move the needle), and between times asks the
//! machine how it's doing: every half second while it sews, less often
//! while it waits. The panel reads the latest [`Snapshot`].

use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use zigzag::design::Design;
use zigzag::formats::pen::PenData;
use zigzag::machine::protocol::{self, MachineInfo, PatternInfo, Progress, Status};
use zigzag::machine::session::{NotFound, NotPaired, Session, Transport};
use zigzag::machine::sim::Sim;
use zigzag::{
    i18n::{tr, trc},
    tr,
};

/// Where the connection is.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Link {
    #[default]
    Off,
    Searching,
    /// Nothing answered the scan.
    NotFound,
    /// It connected but said nothing: not paired with this computer.
    NotPaired,
    Failed(String),
    Connected,
    /// Was connected, isn't any more.
    Lost(String),
}

/// The machine as last heard from.
#[derive(Clone, Debug)]
pub struct Snapshot {
    pub link: Link,
    /// Talking to the simulated machine.
    pub sim: bool,
    pub outline_id: Option<[u8; 16]>,
    pub outline_done: bool,
    pub outline_pending: Option<Instant>,
    pub outline_failed: bool,
    // PP1 can keep reporting the previous completion across an upload.
    // Only a new waiting/running state arms cleanup for this request.
    outline_started: bool,
    pub info: Option<MachineInfo>,
    /// Stitches since the last service, and ever.
    pub counts: Option<(u32, u32)>,
    pub status: Option<Status>,
    pub error: u8,
    pub progress: Option<Progress>,
    pub pattern: Option<PatternInfo>,
    /// The id of the design on the machine.
    pub uuid: Option<[u8; 16]>,
    /// Sending a design: how far.
    pub upload: Option<f32>,
    /// A command in flight ("Sending", "Starting"…), in the language in use.
    pub doing: Option<&'static str>,
    /// The last command that didn't work.
    pub problem: Option<String>,
    /// After a thread error the needle went back this many stitches.
    pub rolled_back: Option<(u8, u16)>,
    /// The machine's settings bytes, each time they were read, with what
    /// was changed before (working out tension and speed).
    pub settings: Vec<(String, Vec<u8>)>,
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot {
            link: Link::Off,
            sim: false,
            outline_id: None,
            outline_done: false,
            outline_pending: None,
            outline_failed: false,
            outline_started: false,
            info: None,
            counts: None,
            status: None,
            error: protocol::NO_ERROR,
            progress: None,
            pattern: None,
            uuid: None,
            upload: None,
            doing: None,
            problem: None,
            rolled_back: None,
            settings: Vec::new(),
        }
    }
}

pub enum Cmd {
    /// Connect: to the simulated machine when given one, else over Bluetooth.
    Connect(Option<Sim>),
    Disconnect,
    /// Send a design, placed by the layout, under an id; then do the trial
    /// run if asked.
    Upload(Arc<PenData>, protocol::Layout, [u8; 16], bool),
    Trace,
    /// Native trace of a temporary pattern, never a sewing job.
    Outline { area: (i32, i32, i32, i32), frame: u8, replace: Option<[u8; 16]> },
    /// Take the design off the machine (ending the job).
    Delete,
    Sew,
    SetStitch(u16),
    /// Read the machine's settings bytes, noting what was changed before.
    /// (Nothing in the window asks for it for now: the Settings bytes
    /// section, for working out what the bytes mean, was taken out of
    /// Machine details. The reading itself is kept, and tested.)
    #[allow(dead_code)]
    ReadSettings(String),
}

/// What was last sent: kept to show the machine's progress on the design
/// as it was sent (even if it's edited since).
#[derive(Clone)]
pub struct Sent {
    pub pen: Arc<PenData>,
    pub design: Arc<Design>,
    pub uuid: [u8; 16],
    /// Sent to sew in the middle of the hoop (else where it sat in it).
    pub centered: bool,
    /// The design's bounds (units), worked out once rather than per frame.
    pub bounds: zigzag::geom::Bounds,
}

pub struct Machine {
    tx: Option<Sender<Cmd>>,
    pub shared: Arc<Mutex<Snapshot>>,
    pub sent: Option<Sent>,
    /// The simulated machine, when that's what's connected.
    pub sim: Option<Sim>,
    /// The person's "before you sew" checklist, ticked off for this job.
    pub checked: [bool; 5],
    /// Draw the machine's progress over the canvas.
    pub follow: bool,
    /// The Skitch window is showing.
    pub open: bool,
    /// Do the trial run as soon as the design is on the machine.
    pub trace_first: bool,
    /// Local navigation only. The device remains at MaskTraceComplete.
    pub repeat_trial: bool,
    pub outline_connecting: Option<((i32, i32, i32, i32), u8, Instant)>,
    /// Sew it in the middle of the hoop, rather than where it sits in the
    /// studio's hoop.
    pub centered: bool,
    /// What the trial run goes round, and how far outside the design.
    pub trial: protocol::TrialRun,
    /// A stitch picked on the window's timeline, not yet sent (dragging).
    pub picking: Option<usize>,
    /// Bring the window back when the machine needs you (a thread
    /// change, an error, done).
    pub auto_show: bool,
    /// The status last frame (to notice it changing).
    pub last_status: Option<protocol::Status>,
    /// What the status bar says only for a while (the connection's lost,
    /// or else the status it's in), and since when (egui's time).
    pub said: Option<((bool, Option<protocol::Status>), f64)>,
}

impl Default for Machine {
    fn default() -> Self {
        Machine {
            tx: None,
            shared: Default::default(),
            sent: None,
            sim: None,
            checked: [false; 5],
            follow: true,
            open: false,
            trace_first: true,
            repeat_trial: false,
            outline_connecting: None,
            centered: false,
            trial: Default::default(),
            picking: None,
            auto_show: true,
            last_status: None,
            said: None,
        }
    }
}

impl Machine {
    pub fn snapshot(&self) -> Snapshot {
        self.shared.lock().unwrap().clone()
    }

    /// Hand the worker a command (starting it the first time).
    pub fn ask(&mut self, cmd: Cmd, ctx: &eframe::egui::Context) {
        if self.tx.is_none() {
            let (tx, rx) = mpsc::channel();
            let shared = self.shared.clone();
            let ctx = ctx.clone();
            let _ = std::thread::Builder::new()
                .name("skitch".into())
                .spawn(move || worker(rx, shared, ctx));
            self.tx = Some(tx);
        }
        if let Some(tx) = &self.tx {
            let _ = tx.send(cmd);
        }
    }

    /// Connect (to the simulated machine when `sim`, else over Bluetooth).
    pub fn connect(&mut self, sim: bool, ctx: &eframe::egui::Context) {
        let sim = sim.then(|| {
            self.sim
                .get_or_insert_with(|| Sim::new(Default::default()))
                .clone()
        });
        if sim.is_none() {
            self.sim = None;
        }
        self.shared.lock().unwrap().link = Link::Searching;
        self.ask(Cmd::Connect(sim), ctx);
    }

    pub fn outline(&mut self, area: (i32, i32, i32, i32), frame: u8,
        replace: Option<[u8; 16]>, ctx: &eframe::egui::Context) {
        {
            let mut s = self.shared.lock().unwrap();
            if s.link != Link::Connected || s.sim || s.doing.is_some() || s.upload.is_some()
                || s.outline_pending.is_some() || s.uuid != replace || frame > 1 { return; }
            s.doing = Some(trc("task", "Sending"));
            s.problem = None;
            s.outline_done = false;
            s.outline_failed = false;
            s.outline_started = false;
        }
        self.ask(Cmd::Outline { area, frame, replace }, ctx);
    }

    /// Send `design` (already encoded as `pen`) to the machine.
    pub fn send(&mut self, design: &Design, pen: PenData, ctx: &eframe::egui::Context) {
        self.send_with(design, pen, ctx, self.trace_first);
    }

    /// [`Machine::send`], with the trial run done after it (or not).
    pub fn send_with(
        &mut self,
        design: &Design,
        pen: PenData,
        ctx: &eframe::egui::Context,
        trace: bool,
    ) {
        let pen = Arc::new(pen);
        let uuid = new_uuid();
        self.sent = Some(Sent {
            pen: pen.clone(),
            design: Arc::new(design.clone()),
            uuid,
            centered: self.centered,
            bounds: design.bounds(),
        });
        self.repeat_trial = false;
        self.checked = [false; 5];
        self.follow = true;
        {
            let mut s = self.shared.lock().unwrap();
            s.upload = Some(0.0);
            s.problem = None;
        }
        let layout = if self.centered {
            protocol::Layout::centered(pen.bounds)
        } else {
            protocol::Layout::as_placed(pen.bounds)
        };
        // PP1 traces the entire field even with custom layout corners.
        let trace = trace && self.trial.kind == protocol::TrialKind::WholeHoop;
        self.ask(Cmd::Upload(pen, layout, uuid, trace), ctx);
    }

    /// What was sent is what's on the machine.
    pub fn ours<'a>(&'a self, s: &Snapshot) -> Option<&'a Sent> {
        self.sent.as_ref().filter(|x| s.uuid == Some(x.uuid))
    }
}

/// A random id for a sent design (no crate needed: the clock, hashed).
pub(crate) fn new_uuid() -> [u8; 16] {
    use std::hash::{BuildHasher, Hasher};
    let mut out = [0u8; 16];
    for half in out.chunks_mut(8) {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
        );
        half.copy_from_slice(&h.finish().to_le_bytes());
    }
    out
}

/// Where settings reads are kept: one line each, the label then the bytes.
pub fn settings_log_path() -> Option<std::path::PathBuf> {
    crate::dock::config_file("skitch-settings.log")
}

fn settings_log(label: &str, bytes: &[u8]) {
    use std::io::Write;
    let Some(path) = settings_log_path() else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(
            f,
            "{}\t{}",
            label.replace('\t', " "),
            zigzag::machine::capture::hex(bytes, &[])
        );
    }
}

/// How long to wait between questions, by what the machine is doing.
fn interval(status: Option<Status>) -> Duration {
    match status {
        Some(Status::Sewing | Status::MaskTracing | Status::ReceivingData) => {
            Duration::from_millis(500)
        }
        Some(
            Status::WaitingForColorChange
            | Status::WaitingForMaskTrace
            | Status::ReadyToSew
            | Status::Initial,
        ) => Duration::from_millis(1000),
        _ => Duration::from_millis(2000),
    }
}

/// Statuses in which the machine has a place in the design worth showing.
pub fn has_progress(st: Status) -> bool {
    matches!(
        st,
        Status::Sewing
            | Status::WaitingForColorChange
            | Status::Paused
            | Status::Stopped
            | Status::Interrupted
            | Status::ReadyToSew
            | Status::Complete
    )
}

/// Statuses in which the machine is partway through a job, its trial run
/// included: it can go on without BlazeStitch following it.
pub fn mid_job(st: Status) -> bool {
    matches!(
        st,
        Status::MaskTracing
            | Status::Sewing
            | Status::Interrupted
            | Status::WaitingForColorChange
            | Status::Paused
            | Status::Stopped
            | Status::HoopAvoidance
            | Status::HoopAvoidanceInProgress
    )
}

fn open(sim: Option<Sim>) -> anyhow::Result<Session> {
    let link: Box<dyn Transport> = match sim {
        Some(s) => Box::new(s),
        None => ble_link()?,
    };
    Session::open(link)
}

#[cfg(feature = "ble")]
fn ble_link() -> anyhow::Result<Box<dyn Transport>> {
    anyhow::ensure!(!crate::teach::rehearse::stops_at("a machine over Bluetooth"), "a lesson's rehearsal connects to no machine");
    Ok(Box::new(zigzag::machine::skitch::BleLink::connect(
        Duration::from_secs(12),
    )?))
}

#[cfg(not(feature = "ble"))]
fn ble_link() -> anyhow::Result<Box<dyn Transport>> {
    anyhow::bail!(
        "{}",
        tr("This build has no Bluetooth. Rebuild with --features gui,ble.")
    )
}

/// Status polls that may fail in a row before the machine is called lost
/// (and the link is tried again).
const POLL_FAILS: u32 = 3;

/// The Bluetooth log: what the link did, for working out why it dropped.
pub fn bluetooth_log_path() -> Option<std::path::PathBuf> {
    crate::dock::config_file("skitch-bluetooth.log")
}

/// Sentence that points to the log, for an error that needs it.
fn settings_dir_hint() -> String {
    bluetooth_log_path()
        .map(|p| format!("
{}", tr!("Bluetooth log: {path}", path = p.display().to_string())))
        .unwrap_or_default()
}

/// Add the session's notes to the Bluetooth log (kept short: it's cut to
/// its newest half when it passes 256 KB).
fn flush_events(s: &mut Session) {
    let events = s.take_events();
    if events.is_empty() {
        return;
    }
    use std::io::Write;
    let Some(path) = bluetooth_log_path() else { return };
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > 256 * 1024)
        && let Ok(old) = std::fs::read_to_string(&path)
    {
        let keep = old.len() / 2;
        let from = old.ceil_char_boundary(keep);
        let tail = old[from..].split_once('\n').map_or("", |(_, rest)| rest);
        let _ = std::fs::write(&path, tail);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "-- {}", chrono_free_stamp());
        for e in events {
            let _ = writeln!(f, "{e}");
        }
    }
}

/// Seconds since the epoch, as the log's time mark (no date crate needed).
fn chrono_free_stamp() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| format!("unix {}", d.as_secs()))
        .unwrap_or_default()
}

fn worker(rx: Receiver<Cmd>, shared: Arc<Mutex<Snapshot>>, ctx: eframe::egui::Context) {
    let mut session: Option<Session> = None;
    let mut last_counts = Instant::now();
    // The thread error the needle was already moved back for.
    let mut rolled_for: Option<u8> = None;
    // Status polls failed in a row.
    let mut fails = 0u32;
    let update = |f: &mut dyn FnMut(&mut Snapshot)| {
        f(&mut shared.lock().unwrap());
        ctx.request_repaint();
    };
    loop {
        if let Some(s) = session.as_mut() {
            flush_events(s);
        }
        let wait = {
            let snap = shared.lock().unwrap();
            if snap.outline_pending.is_some() { Duration::from_millis(400) }
            else { interval(snap.status) }
        };
        let cmd = match rx.recv_timeout(wait) {
            Ok(c) => Some(c),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        match cmd {
            Some(Cmd::Connect(sim)) => {
                if let Some(mut s) = session.take() {
                    s.close();
                }
                let is_sim = sim.is_some();
                update(&mut |s| {
                    *s = Snapshot {
                        link: Link::Searching,
                        sim: is_sim,
                        ..Snapshot::default()
                    }
                });
                match open(sim) {
                    Ok(mut s) => {
                        let info = s.info().ok();
                        let counts = s.service_count().ok();
                        update(&mut |snap| {
                            snap.link = Link::Connected;
                            snap.info = info.clone();
                            snap.counts = counts;
                        });
                        last_counts = Instant::now();
                        session = Some(s);
                    }
                    Err(e) => {
                        let link = if e.downcast_ref::<NotPaired>().is_some() {
                            Link::NotPaired
                        } else if e.downcast_ref::<NotFound>().is_some() {
                            Link::NotFound
                        } else {
                            Link::Failed(format!("{e:#}{}", settings_dir_hint()))
                        };
                        update(&mut |s| s.link = link.clone());
                    }
                }
            }
            Some(Cmd::Disconnect) => {
                if let Some(mut s) = session.take() {
                    s.close();
                }
                update(&mut |s| *s = Snapshot::default());
                continue;
            }
            Some(cmd) => {
                let Some(s) = session.as_mut() else {
                    update(&mut |snap| {
                        snap.doing = None;
                        snap.problem = Some(tr("Not connected to the machine.").into());
                        snap.upload = None;
                    });
                    continue;
                };
                let (doing, r) = match cmd {
                    Cmd::Upload(pen, layout, uuid, trace) => {
                        update(&mut |snap| {
                            snap.doing = Some(trc("task", "Sending"));
                            snap.upload = Some(0.0);
                            snap.outline_started = false;
                            snap.outline_id = None;
                            snap.outline_done = false;
                            snap.outline_pending = None;
                            snap.outline_failed = false;
                            snap.problem = None;
                        });
                        let mut last = 0.0;
                        let r = s.upload(&pen, layout, uuid, |f| {
                            if f - last >= 0.02 || f >= 1.0 {
                                last = f;
                                update(&mut |snap| snap.upload = Some(f));
                            }
                        });
                        if r.is_ok() {
                            let info = s.pattern_info().ok();
                            update(&mut |snap| {
                                snap.uuid = Some(uuid);
                                snap.pattern = info;
                                snap.progress = None;
                                snap.rolled_back = None;
                                snap.upload = None;
                            });
                        }
                        match r {
                            Ok(()) if trace => (trc("task", "Starting the trial run"), s.mask_trace()),
                            r => (trc("task", "Sending"), r),
                        }
                    }
                    Cmd::Outline { area, frame, replace } => {
                        update(&mut |snap| {
                            snap.doing = Some(trc("task", "Sending"));
                            snap.problem = None;
                            snap.outline_done = false;
                        });
                        let result = (|| -> anyhow::Result<()> {
                            s.note(format!("outline: preflight frame={frame} bounds={area:?} replace={}", replace.is_some()));
                            let info = s.info()?;
                            let half = protocol::FRAME_HALF[usize::from(frame)];
                            let (l, t, r, b) = area;
                            anyhow::ensure!(i32::from(info.max_width.min(info.max_height)) >= half * 2
                                && l >= -half && t >= -half && r <= half && b <= half,
                                "{}", tr("Too big for the hoop."));
                            let pen = zigzag::formats::pen::outline_only(area)
                                .ok_or_else(|| anyhow::anyhow!("{}", tr("Increase the outline margin.")))?;
                            let mut layout = protocol::Layout::as_placed(area);
                            layout.frame = frame;
                            let uuid = new_uuid();
                            let (state, err) = s.state()?;
                            s.note(format!("outline: before upload {state:?}, code {err:02x}"));
                            anyhow::ensure!(matches!(state, Status::Idle | Status::MaskTraceComplete)
                                && err == protocol::NO_ERROR,
                                "{} ({state:?}, 0x{err:02X})", tr("PP1 is not ready. Nothing was sent."));
                            let loaded = s.checked_pattern_uuid()?;
                            if loaded != replace {
                                update(&mut |snap| snap.uuid = loaded);
                                anyhow::bail!("{}", tr("The loaded pattern changed. Nothing was sent."));
                            }
                            s.note(format!("outline: sending {} PEN records", pen.stitches));
                            flush_events(s);
                            s.upload(&pen, layout, uuid, |fraction| {
                                update(&mut |snap| snap.upload = Some(fraction));
                            })?;
                            s.note("outline: upload acknowledged, waiting for the PP1 to register the pattern");
                            update(&mut |snap| {
                                snap.uuid = Some(uuid);
                                snap.outline_id = Some(uuid);
                                snap.upload = None;
                                snap.doing = Some(tr("Checking trial status on the machine…"));
                                snap.pattern = None;
                                snap.progress = None;
                            });
                            // PP1 can still report the previous pattern immediately after upload.
                            // Retry reads only. Never overwrite another job or retry a motion.
                            let deadline = Instant::now() + Duration::from_secs(5);
                            loop {
                                std::thread::sleep(Duration::from_millis(250));
                                let current = s.checked_pattern_uuid()?;
                                let (ready, code) = s.state()?;
                                let matched = current == Some(uuid);
                                s.note(format!("outline: stored={} matched={matched} status={ready:?} error={code:02x}", current.is_some()));
                                anyhow::ensure!(code == protocol::NO_ERROR
                                    && matches!(ready, Status::Idle | Status::ReceivingData | Status::MaskTraceComplete),
                                    "{} ({ready:?}, 0x{code:02X})", tr("Outline sent. PP1 is not ready for a trial."));
                                // Just like Trial Again, MASK_TRACE is allowed from either
                                // state. PP1 may never return to Idle after a previous trial.
                                if matched && matches!(ready, Status::Idle | Status::MaskTraceComplete) {
                                    break;
                                }
                                if Instant::now() >= deadline {
                                    update(&mut |snap| snap.uuid = current);
                                    anyhow::ensure!(matched, "{}", tr("PP1 did not confirm the new outline. No trial requested."));
                                    anyhow::bail!("{} ({ready:?})", tr("Outline sent. PP1 is not ready for a trial."));
                                }
                            }
                            s.note("outline: verified, requesting bounded trace 0x0710 once");
                            flush_events(s);
                            s.outline_mask_trace(layout)?;
                            update(&mut |snap| snap.outline_pending = Some(Instant::now()));
                            Ok(())
                        })();
                        if let Err(e) = &result {
                            s.note(format!("outline failed: {e:#}"));
                        }
                        flush_events(s);
                        (trc("task", "Starting the trial run"), result)
                    }
                    Cmd::Trace => (trc("task", "Starting the trial run"), s.mask_trace()),
                    Cmd::Sew if shared.lock().unwrap().outline_id.is_some() => {
                        (trc("task", "Starting"), Err(anyhow::anyhow!("{}", tr("Send the design"))))
                    }
                    Cmd::Sew => {
                        rolled_for = None;
                        (trc("task", "Starting"), s.start_sewing())
                    }
                    Cmd::SetStitch(k) => (trc("task", "Moving the needle"), s.set_stitch(k)),
                    Cmd::ReadSettings(label) => {
                        let r = s.settings();
                        if let Ok(bytes) = &r {
                            settings_log(&label, bytes);
                            let entry = (label, bytes.clone());
                            update(&mut |snap| snap.settings.push(entry.clone()));
                        }
                        (trc("task", "Reading the settings"), r.map(|_| ()))
                    }
                    Cmd::Delete => {
                        let r = s.delete_pattern();
                        if r.is_ok() {
                            update(&mut |snap| {
                                snap.uuid = None;
                                snap.pattern = None;
                                snap.progress = None;
                                snap.rolled_back = None;
                            });
                        }
                        (trc("task", "Ending the job"), r)
                    }
                    Cmd::Connect(_) | Cmd::Disconnect => unreachable!(),
                };
                update(&mut |snap| {
                    snap.doing = None;
                    snap.upload = None;
                    snap.problem = r
                        .as_ref()
                        .err()
                        .map(|e| {
                            tr!("{doing} didn't work: {error}", doing = doing, error = format!("{e:#}"))
                        });
                });
            }
            None => {}
        }
        // Then (and on every quiet interval) see how it's doing.
        let Some(s) = session.as_mut() else { continue };
        match s.state() {
            Ok((st, err)) => {
                fails = 0;
                let progress = if has_progress(st) {
                    s.progress().ok()
                } else {
                    None
                };
                let have = shared.lock().unwrap().clone();
                let uuid = if have.uuid.is_none() || st == Status::Idle {
                    s.pattern_uuid().ok().flatten()
                } else {
                    have.uuid
                };
                if have.outline_id.is_some() && (have.outline_pending.is_some() || have.outline_failed) {
                    let active = matches!(st, Status::WaitingForMaskTrace | Status::MaskTracing);
                    let timed_out = have.outline_pending.is_some_and(|t| t.elapsed() >= Duration::from_secs(8));
                    let unexpected = !active && !matches!(st, Status::Idle | Status::MaskTraceComplete);
                    if active || timed_out || (have.outline_pending.is_some() &&
                        (unexpected || err != protocol::NO_ERROR))
                    {
                        s.note(format!("outline: status {st:?}, error {err:02x}, active={active}, timeout={timed_out}"));
                        update(&mut |snap| {
                            snap.outline_pending = None;
                            snap.status = Some(st);
                            snap.error = err;
                            snap.outline_started = active && err == protocol::NO_ERROR;
                            snap.outline_failed = !active && err == protocol::NO_ERROR;
                        });
                    }
                }
                // A stale 0x22 alone must never remove the uploaded pattern.
                if st == Status::MaskTraceComplete && err == protocol::NO_ERROR
                    && have.outline_started && !have.outline_done && have.problem.is_none()
                    && let Some(id) = have.outline_id
                {
                    s.note("outline: completion after a new trial");
                    let result = (|| -> anyhow::Result<()> {
                        anyhow::ensure!(s.checked_pattern_uuid()? == Some(id)
                            && s.state()? == (Status::MaskTraceComplete, protocol::NO_ERROR),
                            "{}", tr("Check the machine before sending the outline."));
                        s.delete_pattern()
                    })();
                    update(&mut |snap| {
                        snap.outline_done = true;
                        snap.outline_started = false;
                        snap.outline_pending = None;
                        snap.outline_failed = false;
                        if let Err(e) = &result {
                            snap.problem = Some(format!("{e:#}"));
                        } else {
                            snap.uuid = None;
                            snap.outline_id = None;
                            snap.pattern = None;
                            snap.status = None;
                        }
                    });
                    continue;
                }
                let pattern =
                    if uuid.is_some() && have.pattern.is_none_or(|p| p.total_stitches == 0) {
                        s.pattern_info().ok()
                    } else {
                        have.pattern
                    };
                let counts = if last_counts.elapsed() > Duration::from_secs(10) {
                    last_counts = Instant::now();
                    s.service_count().ok().or(have.counts)
                } else {
                    have.counts
                };
                // A thread broke: go back over the gap it left (Artspira's
                // rule), once per break.
                let mut rolled = have.rolled_back;
                if matches!(st, Status::Interrupted | Status::Paused)
                    && rolled_for != Some(err)
                    && let Some(n) = protocol::error_help(err).and_then(|h| h.rollback)
                    && let Some(p) = progress
                {
                    rolled_for = Some(err);
                    let to = p.current_stitch.saturating_sub(n);
                    if s.set_stitch(to).is_ok() {
                        rolled = Some((err, n));
                    }
                }
                if st == Status::Sewing {
                    rolled_for = None;
                    rolled = None;
                }
                let progress = if rolled != have.rolled_back {
                    s.progress().ok().or(progress)
                } else {
                    progress
                };
                update(&mut |snap| {
                    snap.status = Some(st);
                    snap.error = err;
                    snap.progress = progress.or(if has_progress(st) {
                        snap.progress
                    } else {
                        None
                    });
                    snap.uuid = uuid;
                    snap.pattern = pattern;
                    snap.counts = counts;
                    snap.rolled_back = rolled;
                });
            }
            Err(e) => {
                // One poll that fails isn't a lost machine: Bluetooth drops
                // a read now and then. It's lost once it's failed a few
                // times in a row and the link couldn't be put right.
                fails += 1;
                s.note(format!("status poll failed ({fails}): {e:#}"));
                if fails >= POLL_FAILS || !s.connected() {
                    update(&mut |snap| snap.doing = Some(trc("task", "Reconnecting to the machine")));
                    let mut back = false;
                    for pause in [1u64, 2, 4] {
                        std::thread::sleep(Duration::from_secs(pause));
                        s.note("reconnecting");
                        if s.recover() && s.state().is_ok() {
                            back = true;
                            break;
                        }
                    }
                    if back {
                        fails = 0;
                        s.note("reconnected");
                        update(&mut |snap| snap.doing = None);
                    } else {
                        let log = settings_dir_hint();
                        if let Some(mut s) = session.take() {
                            flush_events(&mut s);
                            s.close();
                        }
                        let msg = format!("{e:#}{log}");
                        update(&mut |snap| {
                            snap.link = Link::Lost(msg.clone());
                            snap.outline_pending = None;
                            snap.doing = None;
                            snap.upload = None;
                        });
                    }
                }
            }
        }
    }
}
