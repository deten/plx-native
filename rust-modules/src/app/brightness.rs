//! **The player's brightness nudge, run**: the level the playing title wants, turned into the
//! television's own picture setting while it plays, and the television's value put back as soon as
//! the title is left. The decisions are [`PictureMachine`]'s; this is its runner: it derives the
//! level wanted each frame from captured facts ([`Facts`]), runs the machine's jobs off the frame
//! thread through one [`PictureIo`], and hands their results back.
//!
//! **When a level applies.** While the player page is on top, the app is in the foreground, and a
//! film (not Live TV, not a trailer preview) is loading, playing, paused or seeking. Pause, seek and
//! the player's menus keep it. It is put back when the page leaves (BACK, Stop), the stream ends or
//! fails, the queue moves to a title with a different level, or the app goes to the background
//! (Home, an input change, a relaunch); it is applied again when the app comes back to the title.
//! While the next title of a queue resolves, the level held is kept, so two episodes of one show
//! do not flicker through Normal.
//!
//! **The safety rules** ([`apply`], [`restore`]): the value the television held is saved durably
//! (the session's `picture_restore`) BEFORE the first change, with the input, picture mode and
//! dynamic range it belongs to; a restore writes it back only while the television still holds what
//! the app set (a different value is the owner's own and is kept, and the saved value dropped); only
//! the one key ([`picture::KEY`]) is ever written, in the active picture mode. A run that finds a
//! saved value at boot owes it, and puts it back on its first frame (a crash between applying and
//! restoring). A failed job turns the nudge off for the run, once, with one log line.
use super::brightness_machine::{Halt, PictureEffect, PictureEvent, PictureMachine};
use plx_media::route::BrightnessTitle;
use plx_os::tv::picture::{self, Dimension, Failure, Key, Reading};
use plx_plex::plex::session::prefs::PictureRestore;
use plx_plex::plex::ServerId;
use std::sync::mpsc;
use std::sync::Arc;

/// The television's settings service and the app's own durable record, as the jobs reach them.
/// Blocking: called only from a job's worker.
pub(crate) trait PictureIo: Send + Sync {
    fn read(&self, key: Key, dimension: Option<&Dimension>) -> Result<Reading, Failure>;
    fn write(&self, key: Key, value: u8, dimension: Option<&Dimension>) -> Result<(), Failure>;
    /// Save `record` as the value owed (`None`: nothing is owed), durably; `false` when it is not saved.
    fn save(&self, record: Option<&PictureRestore>) -> bool;
}

/// The platform's picture service and the session file.
struct LiveIo;

impl PictureIo for LiveIo {
    fn read(&self, key: Key, dimension: Option<&Dimension>) -> Result<Reading, Failure> {
        picture::read(key, dimension)
    }
    fn write(&self, key: Key, value: u8, dimension: Option<&Dimension>) -> Result<(), Failure> {
        picture::write(key, value, dimension)
    }
    fn save(&self, record: Option<&PictureRestore>) -> bool {
        let mut unchanged = false;
        let write = plx_plex::plex::session::update_with_outcome(|current| {
            if current.picture_restore() == record {
                unchanged = true;
                return None;
            }
            Some(current.with_picture_restore(record.cloned()))
        });
        unchanged || write.is_some_and(|write| write.outcome.persisted())
    }
}

/// Where the playing title stands, as the frame read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    /// No title wants a level: the player page is not on top, nothing plays, the stream ended or
    /// failed, or what plays is Live TV or a preview.
    Off,
    /// The next title is resolving: keep what is held.
    Hold,
    /// A film is loading, playing, paused or seeking.
    Title,
}

/// The playing item's parts a title is made from, borrowed from the frame's playback session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TitleParts<'a> {
    pub sid: ServerId,
    pub rating_key: &'a str,
    pub show_rk: &'a str,
    pub episode: bool,
}

/// One frame's facts.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Facts<'a> {
    pub phase: Phase,
    pub title: TitleParts<'a>,
}

/// The parts last seen, owned, so a frame notices a new title by comparing borrowed strings.
#[derive(Clone, Debug, PartialEq, Eq)]
struct SeenParts {
    sid: ServerId,
    rating_key: String,
    show_rk: String,
    episode: bool,
}

impl SeenParts {
    fn is(&self, t: &TitleParts<'_>) -> bool {
        self.sid == t.sid && self.rating_key == t.rating_key && self.show_rk == t.show_rk && self.episode == t.episode
    }
}

/// How a title is named and its level recalled: the media route's memory door in the app, a table
/// in tests.
#[derive(Clone, Copy)]
pub(crate) struct Memory {
    pub title: fn(&TitleParts<'_>) -> Option<BrightnessTitle>,
    pub recall: fn(&BrightnessTitle) -> i8,
    pub remember: fn(&BrightnessTitle, i8),
}

impl Memory {
    pub(crate) const ROUTE: Memory = Memory {
        title: |t| plx_media::route::brightness_title_for(t.sid, t.rating_key, t.show_rk, t.episode),
        recall: plx_media::route::remembered_brightness,
        remember: plx_media::route::persist_brightness,
    };
}

/// What the player's Brightness row shows ([`Brightness::offer`]): no row where the platform has no
/// picture service or no film plays, the level, or the row dim with the reason once a job failed.
pub(crate) use plx_appkit::brightness_capsule::Offer;

/// The runner. One per App.
pub(crate) struct Brightness {
    machine: PictureMachine,
    io: Arc<dyn PictureIo>,
    memory: Memory,
    /// Whether this platform has a picture service at all (`picture::offered`).
    offered: bool,
    /// Run each job on the calling thread (tests), not a worker.
    inline: bool,
    tx: mpsc::Sender<PictureEvent>,
    rx: mpsc::Receiver<PictureEvent>,
    foreground: bool,
    /// The title playing and its level (the slider's, else the recalled one).
    title: Option<(SeenParts, Option<BrightnessTitle>, i8)>,
    /// The phase of the last frame, for the row.
    phase: Phase,
}

impl Brightness {
    /// The app's runner: the platform's picture service, the session file, and `owed`, the value the
    /// last run left on the television (`Session::picture_restore` as boot read it).
    pub(crate) fn live(owed: Option<PictureRestore>) -> Brightness {
        Self::with(Arc::new(LiveIo), Memory::ROUTE, owed, picture::offered(), false)
    }

    /// A runner that never touches a picture setting: a controlled run, and the host test rigs.
    pub(crate) fn without_service() -> Brightness {
        Self::with(Arc::new(LiveIo), Memory::ROUTE, None, false, false)
    }

    pub(crate) fn with(io: Arc<dyn PictureIo>, memory: Memory, owed: Option<PictureRestore>, offered: bool, inline: bool) -> Brightness {
        let (tx, rx) = mpsc::channel();
        // Nothing is owed and no service: the machine never runs a job, so a host without a
        // picture service makes no call at all.
        let owed = owed.filter(|_| offered);
        Brightness {
            machine: PictureMachine::new(owed),
            io,
            memory,
            offered,
            inline,
            tx,
            rx,
            foreground: true,
            title: None,
            phase: Phase::Off,
        }
    }

    /// The app left the foreground: put the value back now, not on the next frame.
    pub(crate) fn background(&mut self) {
        self.foreground = false;
        self.drive(Some(0));
    }

    /// The app is back: the next frame applies the title's level again.
    pub(crate) fn foreground(&mut self) {
        self.foreground = true;
    }

    /// **One frame**: land the jobs that finished, then ask for the level the frame's facts want.
    pub(crate) fn tick(&mut self, facts: Facts<'_>) {
        self.phase = facts.phase;
        let want = match facts.phase {
            Phase::Off => Some(0),
            Phase::Hold => None,
            Phase::Title => Some(self.title_level(&facts.title)),
        };
        self.drive(want.map(|level| if self.foreground { level } else { 0 }));
    }

    /// **The slider moved**: `level` is the playing title's from now on, remembered for the
    /// profile, and applied at once.
    pub(crate) fn set_level(&mut self, level: i8) {
        let level = level.clamp(*plx_plex::plex::session::prefs::BRIGHTNESS_LEVELS.start(), *plx_plex::plex::session::prefs::BRIGHTNESS_LEVELS.end());
        let Some((_, title, held)) = self.title.as_mut() else { return };
        *held = level;
        if let Some(title) = title {
            (self.memory.remember)(title, level);
        }
        if self.phase == Phase::Title && self.foreground {
            self.drive(Some(level));
        }
    }

    /// What the player's Brightness row shows this frame.
    pub(crate) fn offer(&self) -> Offer {
        if !self.offered || self.phase == Phase::Off {
            return Offer::Hidden;
        }
        if self.machine.halted().is_some() {
            return Offer::Unavailable;
        }
        Offer::Available { level: self.title.as_ref().map_or(0, |(_, _, level)| *level) }
    }

    fn title_level(&mut self, parts: &TitleParts<'_>) -> i8 {
        if let Some((seen, _, level)) = &self.title {
            if seen.is(parts) {
                return *level;
            }
        }
        let title = (self.memory.title)(parts);
        let level = title.as_ref().map_or(0, |t| (self.memory.recall)(t));
        let seen = SeenParts { sid: parts.sid, rating_key: parts.rating_key.to_owned(), show_rk: parts.show_rk.to_owned(), episode: parts.episode };
        self.title = Some((seen, title, level));
        level
    }

    /// Land what finished, then ask for `want` (`None`: keep what is held).
    fn drive(&mut self, want: Option<i8>) {
        let mut effects = Vec::new();
        while let Ok(event) = self.rx.try_recv() {
            self.machine.step(event, &mut effects);
        }
        if let Some(level) = want.filter(|_| self.offered) {
            self.machine.step(PictureEvent::Want(level), &mut effects);
        }
        self.run(effects);
    }

    fn run(&mut self, effects: Vec<PictureEffect>) {
        let mut queue = std::collections::VecDeque::from(effects);
        while let Some(effect) = queue.pop_front() {
            let job = match effect {
                PictureEffect::Halted(why) => {
                    plx_base::eventlog::log(&format!(
                        "brightness: off for this run ({}); the row says the TV did not allow a picture change",
                        match why {
                            Halt::Refused => "the television refused the change",
                            Halt::Failed => "a picture call or the saved value failed",
                        }
                    ));
                    continue;
                }
                job @ (PictureEffect::Apply { .. } | PictureEffect::Restore { .. }) => job,
            };
            let io = Arc::clone(&self.io);
            if self.inline {
                let event = perform(io.as_ref(), job);
                let mut more = Vec::new();
                self.machine.step(event, &mut more);
                queue.extend(more);
                continue;
            }
            let tx = self.tx.clone();
            let failed = failure_of(&job);
            let started = plx_base::task::spawn_small("picture", move || {
                let _ = tx.send(perform(io.as_ref(), job));
                plx_machine::present::wake_from_worker();
            });
            if !started {
                let mut more = Vec::new();
                self.machine.step(failed, &mut more);
                queue.extend(more);
            }
        }
    }
}

/// The result a job that never started reports: the work did not happen.
fn failure_of(job: &PictureEffect) -> PictureEvent {
    match job {
        PictureEffect::Apply { owed, .. } => PictureEvent::ApplyFailed { halt: Halt::Failed, owed: owed.clone() },
        PictureEffect::Restore { owed } => PictureEvent::RestoreFailed { halt: Some(Halt::Failed), owed: owed.clone() },
        PictureEffect::Halted(_) => PictureEvent::Restored,
    }
}

/// Run one job. Blocks.
fn perform(io: &dyn PictureIo, job: PictureEffect) -> PictureEvent {
    match job {
        PictureEffect::Apply { level, owed } => apply(io, level, owed),
        PictureEffect::Restore { owed } => restore(io, owed),
        PictureEffect::Halted(_) => PictureEvent::Restored,
    }
}

fn halt_of(failure: &Failure) -> Halt {
    if failure.refused() { Halt::Refused } else { Halt::Failed }
}

fn log_failure(what: &str, failure: &Failure) {
    plx_base::eventlog::log(&format!("brightness: {what} failed: {failure:?}"));
}

/// Is `owed` about the copy of the key the television shows now? A side the reply did not name is
/// not held against it.
fn same_copy(owed: &PictureRestore, active: &Reading) -> bool {
    owed.dimension == Dimension::default() || active.dimension == Dimension::default() || owed.dimension.agrees(&active.dimension)
}

/// The value `level` sets from `original`: [`picture::STEP`] points a step, within the key's range.
pub(crate) fn target(original: u8, level: i8) -> u8 {
    (i16::from(original) + i16::from(level) * i16::from(picture::STEP)).clamp(0, i16::from(picture::TOP)) as u8
}

/// **Apply `level`.** Read the active value; take the original from `owed` while the television
/// still holds what the app set (else the value on the set is the owner's and becomes the original);
/// save the record; then write. A value owed in another picture mode than the active one is put
/// back first. On a failed write the saved record goes back to what the set holds.
pub(crate) fn apply(io: &dyn PictureIo, level: i8, owed: Option<PictureRestore>) -> PictureEvent {
    let mut owed = owed;
    if let Some(record) = owed.clone().filter(|r| r.key != picture::KEY) {
        // A value a build with the other key left: put that key back before moving this one.
        match restore(io, record) {
            PictureEvent::Restored => owed = None,
            PictureEvent::RestoreFailed { owed: still, .. } => return PictureEvent::ApplyFailed { halt: Halt::Failed, owed: Some(still) },
            other @ (PictureEvent::Want(_) | PictureEvent::Applied { .. } | PictureEvent::ApplyFailed { .. }) => return other,
        }
    }
    let active = match io.read(picture::KEY, None) {
        Ok(reading) => reading,
        Err(failure) => {
            log_failure("reading the picture value", &failure);
            return PictureEvent::ApplyFailed { halt: halt_of(&failure), owed };
        }
    };
    if let Some(record) = owed.clone().filter(|r| !same_copy(r, &active)) {
        plx_base::eventlog::log("brightness: the picture mode changed under an applied level; putting the earlier one back first");
        match restore(io, record) {
            PictureEvent::Restored => owed = None,
            PictureEvent::RestoreFailed { owed: still, .. } => return PictureEvent::ApplyFailed { halt: Halt::Failed, owed: Some(still) },
            other @ (PictureEvent::Want(_) | PictureEvent::Applied { .. } | PictureEvent::ApplyFailed { .. }) => return other,
        }
    }
    // What the set holds of the app's own, if anything: the owner may have moved it by hand.
    let still_owed = owed.filter(|r| r.applied == active.value);
    let original = match &still_owed {
        Some(record) => record.original,
        None => active.value,
    };
    let dimension = if active.dimension == Dimension::default() {
        still_owed.as_ref().map(|r| r.dimension.clone()).unwrap_or_default()
    } else {
        active.dimension.clone()
    };
    let record = PictureRestore { key: picture::KEY, original, applied: target(original, level), dimension };
    if !io.save(Some(&record)) {
        plx_base::eventlog::log("brightness: the television's value could not be saved; nothing changed");
        return PictureEvent::ApplyFailed { halt: Halt::Failed, owed: still_owed };
    }
    if record.applied != active.value {
        if let Err(failure) = io.write(picture::KEY, record.applied, None) {
            log_failure("setting the picture value", &failure);
            let _ = io.save(still_owed.as_ref());
            return PictureEvent::ApplyFailed { halt: halt_of(&failure), owed: still_owed };
        }
    }
    plx_base::eventlog::log(&format!(
        "brightness: level {level:+} applied, {} {} -> {} ({}/{}/{})",
        picture::KEY.name(), record.original, record.applied,
        record.dimension.input, record.dimension.picture_mode, record.dimension.dynamic_range
    ));
    PictureEvent::Applied { record, level }
}

/// **Put `owed.original` back**, in the copy it was set in, only while the television still holds
/// `owed.applied`; a different value is the owner's, kept, and the saved value dropped. A copy the
/// television will not answer about is parked (`RestoreFailed` with no halt).
pub(crate) fn restore(io: &dyn PictureIo, owed: PictureRestore) -> PictureEvent {
    let active = match io.read(owed.key, None) {
        Ok(reading) => reading,
        Err(failure) => {
            log_failure("reading the picture value", &failure);
            return PictureEvent::RestoreFailed { halt: Some(halt_of(&failure)), owed };
        }
    };
    let (current, named) = if same_copy(&owed, &active) {
        (active, None)
    } else if !owed.dimension.complete() {
        plx_base::eventlog::log("brightness: the value owed belongs to another picture mode; kept for later");
        return PictureEvent::RestoreFailed { halt: None, owed };
    } else {
        match io.read(owed.key, Some(&owed.dimension)) {
            Ok(reading) if reading.dimension.agrees(&owed.dimension) => (reading, Some(owed.dimension.clone())),
            Ok(_) | Err(Failure::OtherDimension) => {
                plx_base::eventlog::log("brightness: the value owed belongs to another picture mode; kept for later");
                return PictureEvent::RestoreFailed { halt: None, owed };
            }
            Err(failure) => {
                log_failure("reading the picture value", &failure);
                return PictureEvent::RestoreFailed { halt: Some(halt_of(&failure)), owed };
            }
        }
    };
    if current.value != owed.applied {
        plx_base::eventlog::log(&format!(
            "brightness: {} is {} on the set, not the {} the app set: the owner's value is kept",
            owed.key.name(), current.value, owed.applied
        ));
        let _ = io.save(None);
        return PictureEvent::Restored;
    }
    if owed.original != current.value {
        if let Err(failure) = io.write(owed.key, owed.original, named.as_ref()) {
            log_failure("putting the picture value back", &failure);
            return PictureEvent::RestoreFailed { halt: Some(halt_of(&failure)), owed };
        }
    }
    let _ = io.save(None);
    plx_base::eventlog::log(&format!("brightness: {} put back to {}", owed.key.name(), owed.original));
    PictureEvent::Restored
}

#[cfg(test)]
#[path = "brightness_tests.rs"]
mod tests;
