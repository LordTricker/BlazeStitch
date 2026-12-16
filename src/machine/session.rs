// Modified by Oskar Moszczyński (BlazeCode) for BlazeStitch, an independent fork of ZigZag (Apache-2.0). See NOTICE and the Git history for what changed.
//! A conversation with a Skitch over any link: Bluetooth (`skitch.rs`) or
//! the simulated machine (`sim.rs`). Blocking calls, made from a worker
//! thread; the command sequences follow Artspira's, as Respira's
//! BrotherPP1Service does (https://github.com/jhbruhn/respira, Apache-2.0).

use super::protocol::{self, Layout, MachineInfo, PatternInfo, Progress, Status, cmd};
use crate::formats::pen::PenData;
use anyhow::{Result, anyhow, bail};
use std::time::Duration;

/// Sends commands and reads replies.
pub trait Transport: Send {
    /// Write a framed command and read the reply (`[cmd_hi, cmd_lo, …]`).
    fn request(&mut self, command: u16, payload: &[u8]) -> Result<Vec<u8>>;
    /// Write a framed command without reading a reply (the upload's chunks).
    fn send(&mut self, command: u16, payload: &[u8]) -> Result<()>;
    /// Read the reply characteristic again, without writing (for a reply
    /// that wasn't ready the first time).
    fn read(&mut self) -> Result<Vec<u8>> {
        Ok(Vec::new())
    }
    /// After a command went unanswered or the link dropped: get the link
    /// working again (connecting again if need be). `false` when it can't
    /// be, or the link has no way to.
    fn recover(&mut self) -> bool {
        false
    }
    /// Still connected.
    fn connected(&mut self) -> bool;
    fn close(&mut self);
    /// How long to let the machine take in streamed chunks.
    fn settle(&self) -> Duration {
        Duration::from_millis(500)
    }
}

/// The machine answered with nothing: it isn't paired with this computer.
#[derive(Debug)]
pub struct NotPaired;

impl std::fmt::Display for NotPaired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("The machine didn't answer, so it isn't paired with this computer yet.")
    }
}

impl std::error::Error for NotPaired {}

/// No machine turned up while scanning.
#[derive(Debug)]
pub struct NotFound;

impl std::fmt::Display for NotFound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("No Skitch found nearby.")
    }
}

impl std::error::Error for NotFound {}

/// The machine, or this computer's Bluetooth, took too long to answer.
#[derive(Debug)]
pub struct NoAnswer;

impl std::fmt::Display for NoAnswer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no answer in time")
    }
}

impl std::error::Error for NoAnswer {}

/// How many times a command is tried before its failure is reported.
const ATTEMPTS: usize = 3;

/// How long to wait between tries (grows with each), and between a failed
/// chunk's.
const RETRY_PAUSE_MS: u64 = 400;

/// The most events a session keeps for diagnosing a failure.
const EVENTS_KEPT: usize = 200;

/// The machine answered, but not to what was asked (the answer before
/// still sitting in the reply characteristic).
#[derive(Debug)]
pub struct StaleReply {
    pub asked: u16,
    pub got: u16,
}

impl std::fmt::Display for StaleReply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the reply was to {}, not to {}",
            cmd_name(self.got),
            cmd_name(self.asked)
        )
    }
}

impl std::error::Error for StaleReply {}

fn cmd_name(c: u16) -> String {
    cmd::name(c)
        .map(String::from)
        .unwrap_or_else(|| format!("0x{c:04x}"))
}

/// Whether trying a command again can help: the machine was slow or the
/// link hiccuped, rather than the machine saying no.
fn worth_retrying(e: &anyhow::Error) -> bool {
    e.downcast_ref::<NoAnswer>().is_some()
        || e.downcast_ref::<StaleReply>().is_some()
        || e.downcast_ref::<EmptyReply>().is_some()
}

/// A reply with nothing (or less than a status) in it.
#[derive(Debug)]
pub struct EmptyReply {
    pub to: u16,
    pub len: usize,
}

impl std::fmt::Display for EmptyReply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the machine sent an empty reply to {} ({} bytes)",
            cmd_name(self.to),
            self.len
        )
    }
}

impl std::error::Error for EmptyReply {}

pub struct Session {
    link: Box<dyn Transport>,
    /// What went wrong and was put right, or not (newest last), for
    /// diagnosing a link that keeps dropping. Taken by
    /// [`Session::take_events`].
    events: Vec<String>,
    started: std::time::Instant,
}

impl Session {
    /// Start talking over `link`, checking the machine answers (an
    /// unpaired one connects but replies with nothing).
    pub fn open(link: Box<dyn Transport>) -> Result<Session> {
        let mut s = Session {
            link,
            events: Vec::new(),
            started: std::time::Instant::now(),
        };
        match s.link.request(cmd::MACHINE_STATE, &[]) {
            Ok(r) if r.len() >= 3 => Ok(s),
            Ok(_) => {
                s.link.close();
                Err(NotPaired.into())
            }
            Err(e) => {
                s.link.close();
                // (Too slow to answer says nothing of whether it's paired.)
                if e.downcast_ref::<NoAnswer>().is_some() {
                    Err(e)
                } else {
                    Err(e.context(NotPaired))
                }
            }
        }
    }

    /// Note something for the diagnostics.
    pub fn note(&mut self, what: impl AsRef<str>) {
        if self.events.len() >= EVENTS_KEPT {
            self.events.remove(0);
        }
        let t = self.started.elapsed().as_secs_f32();
        self.events.push(format!("[{t:8.2}s] {}", what.as_ref()));
    }

    /// What was noted since last asked (oldest first).
    pub fn take_events(&mut self) -> Vec<String> {
        std::mem::take(&mut self.events)
    }

    /// One try at a command whose reply we read: it must have one, and
    /// it must be the reply to this command. A machine still busy (just
    /// after an upload, say) can answer late, so read again before giving
    /// up.
    fn request_once(&mut self, command: u16, payload: &[u8]) -> Result<Vec<u8>> {
        let mut r = self.link.request(command, payload)?;
        let ours = |r: &[u8]| r.len() >= 3 && r[..2] == command.to_be_bytes();
        for wait in [150, 400, 800] {
            if ours(&r) {
                return Ok(r);
            }
            std::thread::sleep(Duration::from_millis(wait));
            r = self.link.read()?;
        }
        if ours(&r) {
            return Ok(r);
        }
        if r.len() >= 3 {
            return Err(StaleReply {
                asked: command,
                got: u16::from_be_bytes([r[0], r[1]]),
            }
            .into());
        }
        Err(EmptyReply {
            to: command,
            len: r.len(),
        }
        .into())
    }

    /// A command whose reply we read. Tried again (up to [`ATTEMPTS`]
    /// times, the link put right in between) when the machine was slow or
    /// the answer was another's: those are commands that can be asked twice.
    fn request(&mut self, command: u16, payload: &[u8]) -> Result<Vec<u8>> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            let began = std::time::Instant::now();
            match self.request_once(command, payload) {
                Ok(r) => {
                    if attempt > 1 {
                        self.note(format!(
                            "{} answered on try {attempt} after {:.1}s",
                            cmd_name(command),
                            began.elapsed().as_secs_f32()
                        ));
                    }
                    return Ok(r);
                }
                Err(e) if attempt < ATTEMPTS && worth_retrying(&e) => {
                    self.note(format!("{}: {e:#}; trying again", cmd_name(command)));
                    std::thread::sleep(Duration::from_millis(RETRY_PAUSE_MS * attempt as u64));
                    if !self.link.recover() {
                        self.note("the link couldn't be put right");
                        return Err(e.context(format!(
                            "{} (the link wouldn't come back)",
                            cmd_name(command)
                        )));
                    }
                }
                Err(e) => {
                    self.note(format!(
                        "{}: {e:#} (after {attempt} {})",
                        cmd_name(command),
                        if attempt == 1 { "try" } else { "tries" }
                    ));
                    return Err(e);
                }
            }
        }
    }

    /// A command whose reply we don't need: a short one is fine (as
    /// Artspira and Respira treat them; the delete and the layout can
    /// answer with less than a status byte).
    fn tell(&mut self, command: u16, payload: &[u8]) -> Result<()> {
        match self.link.request(command, payload) {
            Ok(_) => Ok(()),
            Err(e) if e.downcast_ref::<NoAnswer>().is_some() => {
                // (Once more, if the link can be put right: these are
                // commands that are safe to say twice.)
                self.note(format!("{}: {e:#}; trying again", cmd_name(command)));
                if self.link.recover() {
                    self.link.request(command, payload).map(|_| ())
                } else {
                    Err(e)
                }
            }
            Err(e) => Err(e),
        }
    }

    /// Put a chunk of the design on the link, again if the link hiccups:
    /// a chunk says where it goes, so sending it twice is harmless.
    fn send_chunk(&mut self, command: u16, chunk: &[u8]) -> Result<()> {
        let mut attempt = 0;
        loop {
            attempt += 1;
            match self.link.send(command, chunk) {
                Ok(()) => return Ok(()),
                Err(e) if attempt < ATTEMPTS && worth_retrying(&e) => {
                    self.note(format!("a chunk wasn't taken ({e:#}); sending it again"));
                    std::thread::sleep(Duration::from_millis(RETRY_PAUSE_MS * attempt as u64));
                    if !self.link.recover() {
                        return Err(e.context("the link wouldn't come back during the upload"));
                    }
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// Put the link right after it went quiet or dropped: connect again if
    /// it's gone. `false` when that wasn't possible.
    pub fn recover(&mut self) -> bool {
        let ok = self.link.recover();
        self.note(if ok { "link recovered" } else { "link not recovered" });
        ok
    }

    pub fn connected(&mut self) -> bool {
        self.link.connected()
    }

    pub fn close(&mut self) {
        self.link.close();
    }

    pub fn info(&mut self) -> Result<MachineInfo> {
        let r = self.request(cmd::MACHINE_INFO, &[])?;
        protocol::parse_machine_info(&r)
            .ok_or_else(|| anyhow!("short MACHINE_INFO reply ({} bytes)", r.len()))
    }

    /// Stitches since the last service, and ever.
    pub fn service_count(&mut self) -> Result<(u32, u32)> {
        let r = self.request(cmd::SERVICE_COUNT, &[])?;
        protocol::parse_service_count(&r).ok_or_else(|| anyhow!("short SERVICE_COUNT reply"))
    }

    /// What it's doing, and its error byte ([`protocol::NO_ERROR`] if none).
    pub fn state(&mut self) -> Result<(Status, u8)> {
        let r = self.request(cmd::MACHINE_STATE, &[])?;
        Ok((
            Status::from_byte(r[2]),
            r.get(4).copied().unwrap_or(protocol::NO_ERROR),
        ))
    }

    pub fn progress(&mut self) -> Result<Progress> {
        let r = self.request(cmd::PATTERN_SEWING_INFO, &[])?;
        protocol::parse_progress(&r).ok_or_else(|| anyhow!("short progress reply"))
    }

    pub fn pattern_info(&mut self) -> Result<PatternInfo> {
        let r = self.request(cmd::EMB_SEWING_INFO_REQUEST, &[])?;
        protocol::parse_pattern_info(&r).ok_or_else(|| anyhow!("short pattern info reply"))
    }

    /// The id of the pattern on the machine (`None`: no pattern).
    pub fn pattern_uuid(&mut self) -> Result<Option<[u8; 16]>> {
        let r = self.request(cmd::PATTERN_UUID_REQUEST, &[])?;
        let Some(id) = r.get(2..18) else {
            return Ok(None);
        };
        let id: [u8; 16] = id.try_into()?;
        Ok((id != [0; 16]).then_some(id))
    }

    /// A short reply must never be treated as permission to replace a job.
    pub fn checked_pattern_uuid(&mut self) -> Result<Option<[u8; 16]>> {
        let r = self.request(cmd::PATTERN_UUID_REQUEST, &[])?;
        let id: [u8; 16] = r.get(2..18).ok_or_else(|| anyhow!("short pattern UUID reply"))?.try_into()?;
        Ok((id != [0; 16]).then_some(id))
    }

    /// Never replay a physical trial when its acknowledgement is lost.
    pub fn outline_mask_trace(&mut self, layout: Layout) -> Result<()> {
        self.tell(cmd::MACHINE_SETTING_INFO, &[])?;
        // The PP1 can return an empty characteristic after a successful write.
        // Never repeat this command. Subsequent reads of MACHINE_STATE decide.
        // 0x0710 uses only the last three XY pairs of the uploaded layout:
        // top left, bottom right and centre, signed LE in 0.1 mm.
        let payload = layout.payload();
        self.note(format!("outline 0x0710 bounds {:02x?}", &payload[12..]));
        match self.link.request(cmd::MASK_TRACE_1, &payload[12..]) {
            Ok(r) if r.starts_with(&cmd::MASK_TRACE_1.to_be_bytes()) && r.len() >= 3 => {
                self.note(format!("outline MASK_TRACE_1 reply 0x{:02x}", r[2]));
                if r[2] != 0 {
                    bail!("MASK_TRACE_1: 0x{:02x}", r[2]);
                }
            }
            Ok(r) => self.note(format!("outline MASK_TRACE_1 unconfirmed ({} bytes), checking state", r.len())),
            Err(e) => self.note(format!("outline MASK_TRACE_1 link error: {e:#}, checking state")),
        }
        Ok(())
    }

    pub fn delete_pattern(&mut self) -> Result<()> {
        self.tell(cmd::EMB_SEWING_DATA_DELETE, &[])
    }

    /// Upload a pattern, placed by `layout` (see [`Layout::centered`] and
    /// [`Layout::as_placed`]), under the id `uuid`.
    pub fn upload(
        &mut self,
        pen: &PenData,
        layout: Layout,
        uuid: [u8; 16],
        mut on_progress: impl FnMut(f32),
    ) -> Result<()> {
        self.delete_pattern()?;
        let r = self.request(cmd::SEND_DATA_INFO, &protocol::data_info(&pen.bytes))?;
        if r[2] != 0 {
            bail!(
                "the machine turned the design down (size check 0x{:02x})",
                r[2]
            );
        }
        let chunks = protocol::data_chunks(&pen.bytes);
        let total = chunks.len().max(1);
        for (i, chunk) in chunks.iter().enumerate() {
            self.send_chunk(cmd::SEND_DATA, chunk)?;
            on_progress((i + 1) as f32 / total as f32);
        }
        std::thread::sleep(self.link.settle());
        self.tell(cmd::LAYOUT_SEND, &layout.payload())?;
        let r = self.request(cmd::EMB_UUID_SEND, &uuid)?;
        if r[2] != 0 {
            bail!("the machine turned the design down (0x{:02x})", r[2]);
        }
        Ok(())
    }

    /// Trace the design's outline with the hoop (after the machine's Accept).
    pub fn mask_trace(&mut self) -> Result<()> {
        self.tell(cmd::MACHINE_SETTING_INFO, &[])?;
        self.tell(cmd::MASK_TRACE, &[0x00])
    }

    /// Ready the machine to sew (or to sew on): its Start button then starts it.
    pub fn start_sewing(&mut self) -> Result<()> {
        self.tell(cmd::START_SEWING, &[])
    }

    /// The machine's settings, as it reports them (the reply after its
    /// command id). What each byte means isn't known yet (see `capture.rs`).
    pub fn settings(&mut self) -> Result<Vec<u8>> {
        let r = self.request(cmd::MACHINE_SETTING_INFO, &[])?;
        Ok(r[2..].to_vec())
    }

    /// Move to stitch `index` (while paused), to sew on from there.
    pub fn set_stitch(&mut self, index: u16) -> Result<()> {
        self.tell(cmd::NEEDLE_MODE_INSTRUCTIONS, &index.to_le_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A link whose every answer is `0` (an error, when it's one).
    struct Answers(fn() -> Result<Vec<u8>>);

    impl Transport for Answers {
        fn request(&mut self, _: u16, _: &[u8]) -> Result<Vec<u8>> {
            (self.0)()
        }
        fn send(&mut self, _: u16, _: &[u8]) -> Result<()> {
            Ok(())
        }
        fn connected(&mut self) -> bool {
            true
        }
        fn close(&mut self) {}
    }

    #[test]
    fn a_machine_too_slow_to_answer_isnt_called_unpaired() {
        let open = |f| Session::open(Box::new(Answers(f))).map(|_| ());
        assert!(open(|| Ok(vec![0, 1, 0])).is_ok());
        for unpaired in [|| Ok(vec![]), || Err(anyhow!("refused"))] {
            let e = open(unpaired).unwrap_err();
            assert!(e.downcast_ref::<NotPaired>().is_some(), "{e:#}");
        }
        let e = open(|| Err(anyhow::Error::new(NoAnswer).context("waiting"))).unwrap_err();
        assert!(e.downcast_ref::<NotPaired>().is_none(), "{e:#}");
        assert!(e.downcast_ref::<NoAnswer>().is_some(), "{e:#}");
        assert_eq!(format!("{e:#}"), "waiting: no answer in time");
    }

    /// A link that answers from a script, one entry per request: `None` is
    /// silence (a [`NoAnswer`]); bytes are the reply. Counts its recoveries.
    struct Script {
        replies: std::collections::VecDeque<Option<Vec<u8>>>,
        recovered: std::sync::Arc<std::sync::atomic::AtomicUsize>,
        requests: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl Transport for Script {
        fn request(&mut self, _: u16, _: &[u8]) -> Result<Vec<u8>> {
            self.requests.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            match self.replies.pop_front().flatten() {
                Some(r) => Ok(r),
                None => Err(anyhow::Error::new(NoAnswer).context("waiting for the Skitch")),
            }
        }
        fn send(&mut self, _: u16, _: &[u8]) -> Result<()> {
            Ok(())
        }
        fn read(&mut self) -> Result<Vec<u8>> {
            Ok(self.replies.pop_front().flatten().unwrap_or_default())
        }
        fn recover(&mut self) -> bool {
            self.recovered.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            true
        }
        fn connected(&mut self) -> bool {
            true
        }
        fn close(&mut self) {}
    }

    fn scripted(
        replies: Vec<Option<Vec<u8>>>,
    ) -> (
        Session,
        std::sync::Arc<std::sync::atomic::AtomicUsize>,
        std::sync::Arc<std::sync::atomic::AtomicUsize>,
    ) {
        let recovered = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let requests = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let link = Script {
            replies: replies.into(),
            recovered: recovered.clone(),
            requests: requests.clone(),
        };
        (
            Session {
                link: Box::new(link),
                events: Vec::new(),
                started: std::time::Instant::now(),
            },
            recovered,
            requests,
        )
    }

    const STATE_OK: [u8; 5] = [0x00, 0x01, 0x10, 0x00, 0xdd];

    #[test]
    fn a_silent_machine_is_asked_again_after_the_link_is_put_right() {
        let (mut s, recovered, requests) = scripted(vec![None, None, Some(STATE_OK.to_vec())]);
        let (st, err) = s.state().unwrap();
        assert_eq!((st, err), (Status::Idle, protocol::NO_ERROR));
        assert_eq!(requests.load(std::sync::atomic::Ordering::SeqCst), 3);
        assert_eq!(recovered.load(std::sync::atomic::Ordering::SeqCst), 2);
        let events = s.take_events().join("
");
        assert!(events.contains("MACHINE_STATE") && events.contains("try 3"), "{events}");
    }

    #[test]
    fn the_reply_to_another_command_is_never_taken_for_the_answer() {
        // The progress reply is still in the characteristic: not a state.
        let stale = vec![0x07, 0x07, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let (mut s, _, _) = scripted(vec![
            Some(stale.clone()),
            Some(stale.clone()),
            Some(stale.clone()),
            Some(stale.clone()),
            Some(stale.clone()),
            Some(stale.clone()),
            Some(stale.clone()),
            Some(stale.clone()),
            Some(stale.clone()),
            Some(stale.clone()),
            Some(stale.clone()),
            Some(stale),
        ]);
        let e = s.state().unwrap_err();
        assert!(e.downcast_ref::<StaleReply>().is_some(), "{e:#}");
        assert!(format!("{e:#}").contains("PATTERN_SEWING_INFO"), "{e:#}");
        // A reply that arrives late (on a read) is the answer.
        let (mut s, _, _) = scripted(vec![Some(stale_state()), Some(STATE_OK.to_vec())]);
        assert!(s.state().is_ok());
    }

    fn stale_state() -> Vec<u8> {
        vec![0x07, 0x07, 0]
    }

    #[test]
    fn a_machine_that_keeps_quiet_is_given_up_on_after_three_tries() {
        let (mut s, _, requests) = scripted(vec![None, None, None, None]);
        let e = s.state().unwrap_err();
        assert!(e.downcast_ref::<NoAnswer>().is_some(), "{e:#}");
        assert_eq!(requests.load(std::sync::atomic::Ordering::SeqCst), ATTEMPTS);
    }
}
