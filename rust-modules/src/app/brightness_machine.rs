#![deny(clippy::wildcard_enum_match_arm)]
//! **The brightness nudge's decisions**: which picture job runs next, given the level the playing
//! title wants and what the television holds. Sans-IO: it starts nothing and reads nothing; the
//! runner (`app::brightness`) runs each [`PictureEffect`] off the frame thread and hands its result
//! back as a [`PictureEvent`].
//!
//! * One job at a time. A level asked while a job is out is kept, and only the LATEST one is acted on
//!   when the job lands, so a slider swept from -5 to +5 costs one job per landing, not eleven.
//! * Nothing is called at Normal with nothing owed: the television is never asked anything by a
//!   playback that has no level.
//! * A record the last run left (a crash between applying and restoring) starts as owed, so the
//!   first Normal want puts it back.
//! * A failed job turns the nudge off for the run (no retry loop): a write the television refused, a
//!   bus that did not carry the call, or a record the app could not save before changing anything.
//!   Before going off, a value the set still holds from an earlier level is put back.
//! * A restore that could not reach the copy it owes (the television answers about another picture
//!   mode than the one the value was set in) is parked: tried once per title start and once per run
//!   start, never every frame.
use plx_plex::plex::session::prefs::PictureRestore;

/// Why the nudge is off for the rest of the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Halt {
    /// The television answered and said no.
    Refused,
    /// The call did not complete (no bus, a timeout, an unreadable answer) or the owed value could
    /// not be saved before the change.
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum PictureState {
    /// Nothing applied and nothing owed.
    Clear,
    /// The television holds `record.applied` at `level` (`None`: a value an earlier run left).
    /// `restore_tried` is a restore that could not reach its copy, which is not tried again on its own.
    Held { record: PictureRestore, level: Option<i8>, restore_tried: bool },
    /// One job is out. `owed` is what the set held before it, `want` the latest level asked, and
    /// `halt_after` a halt waiting on the restore that is out.
    Busy { owed: Option<PictureRestore>, want: i8, halt_after: Option<Halt> },
    /// Off for this run. A value still owed stays saved for the next start.
    Off { why: Halt },
}

/// What the machine is told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PictureEvent {
    /// The level the playing title wants now; 0 outside a title (or with the app in the background).
    Want(i8),
    /// The set holds `record.applied`, for `level`.
    Applied { record: PictureRestore, level: i8 },
    /// An apply did not happen. `owed` is what the set still holds from before it, if anything.
    ApplyFailed { halt: Halt, owed: Option<PictureRestore> },
    /// The owed value is back, or the owner had changed it by hand and theirs was kept.
    Restored,
    /// A restore did not happen; `owed` is still owed. `halt` is `None` when the copy could not be
    /// reached (parked), else why the nudge goes off.
    RestoreFailed { halt: Option<Halt>, owed: PictureRestore },
}

/// What the runner is asked to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PictureEffect {
    /// Set the picture key for `level`, from what `owed` says the set already holds.
    Apply { level: i8, owed: Option<PictureRestore> },
    /// Put `owed.original` back, if the set still holds `owed.applied`.
    Restore { owed: PictureRestore },
    /// The nudge went off: log it once and show the row as unavailable.
    Halted(Halt),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PictureMachine {
    state: PictureState,
}

impl PictureMachine {
    /// A machine for this run, owing `owed` when the last run left a value on the set.
    pub(crate) fn new(owed: Option<PictureRestore>) -> PictureMachine {
        PictureMachine {
            state: match owed {
                Some(record) => PictureState::Held { record, level: None, restore_tried: false },
                None => PictureState::Clear,
            },
        }
    }

    pub(crate) fn step(&mut self, event: PictureEvent, effects: &mut Vec<PictureEffect>) {
        self.transition(event, effects);
    }

    /// Why the nudge is off, if it is.
    pub(crate) fn halted(&self) -> Option<Halt> {
        match &self.state {
            PictureState::Off { why } => Some(*why),
            PictureState::Clear | PictureState::Held { .. } | PictureState::Busy { .. } => None,
        }
    }

    fn transition(&mut self, event: PictureEvent, effects: &mut Vec<PictureEffect>) {
        let before = self.state.clone();
        // The level asked while a job was out, acted on once its result is in.
        let (pending, halt_after) = match &before {
            PictureState::Busy { want, halt_after, .. } => (Some(*want), *halt_after),
            PictureState::Clear | PictureState::Held { .. } | PictureState::Off { .. } => (None, None),
        };
        match event {
            PictureEvent::Want(level) => match before {
                PictureState::Off { .. } => {}
                PictureState::Busy { owed, halt_after, .. } => {
                    self.state = PictureState::Busy { owed, want: level, halt_after };
                }
                PictureState::Clear => {
                    if level != 0 {
                        effects.push(PictureEffect::Apply { level, owed: None });
                        self.state = PictureState::Busy { owed: None, want: level, halt_after: None };
                    }
                }
                PictureState::Held { record, level: held, restore_tried } => {
                    if held == Some(level) || (level == 0 && restore_tried) {
                        return;
                    }
                    let owed = record;
                    if level == 0 {
                        effects.push(PictureEffect::Restore { owed: owed.clone() });
                    } else {
                        effects.push(PictureEffect::Apply { level, owed: Some(owed.clone()) });
                    }
                    self.state = PictureState::Busy { owed: Some(owed), want: level, halt_after: None };
                }
            },
            PictureEvent::Applied { record, level } => {
                self.state = PictureState::Held { record, level: Some(level), restore_tried: false };
                if let Some(want) = pending.filter(|w| *w != level) {
                    self.transition(PictureEvent::Want(want), effects);
                }
            }
            PictureEvent::ApplyFailed { halt, owed } => match owed {
                Some(owed) => {
                    effects.push(PictureEffect::Restore { owed: owed.clone() });
                    self.state = PictureState::Busy { owed: Some(owed), want: 0, halt_after: Some(halt) };
                }
                None => {
                    effects.push(PictureEffect::Halted(halt));
                    self.state = PictureState::Off { why: halt };
                }
            },
            PictureEvent::Restored => match halt_after {
                Some(why) => {
                    effects.push(PictureEffect::Halted(why));
                    self.state = PictureState::Off { why };
                }
                None => {
                    self.state = PictureState::Clear;
                    if let Some(want) = pending.filter(|w| *w != 0) {
                        self.transition(PictureEvent::Want(want), effects);
                    }
                }
            },
            PictureEvent::RestoreFailed { halt, owed } => match halt_after.or(halt) {
                Some(why) => {
                    effects.push(PictureEffect::Halted(why));
                    self.state = PictureState::Off { why };
                }
                None => {
                    self.state = PictureState::Held { record: owed, level: None, restore_tried: true };
                    if let Some(want) = pending.filter(|w| *w != 0) {
                        self.transition(PictureEvent::Want(want), effects);
                    }
                }
            },
        }
    }
}

#[cfg(test)]
#[path = "brightness_machine_tests.rs"]
mod tests;
