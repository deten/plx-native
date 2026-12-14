//! The brightness machine alone: which job runs next, and when nothing runs.
use super::*;
use plx_os::tv::picture::{Dimension, Key};

fn record(applied: u8) -> PictureRestore {
    PictureRestore { key: Key::Brightness, original: 50, applied, dimension: Dimension::default() }
}

fn step(m: &mut PictureMachine, event: PictureEvent) -> Vec<PictureEffect> {
    let mut out = Vec::new();
    m.step(event, &mut out);
    out
}

#[test]
fn normal_with_nothing_owed_runs_nothing() {
    let mut m = PictureMachine::new(None);
    for _ in 0..3 {
        assert!(step(&mut m, PictureEvent::Want(0)).is_empty());
    }
}

#[test]
fn a_value_owed_from_the_last_run_is_restored_on_the_first_normal_want() {
    let mut m = PictureMachine::new(Some(record(60)));
    assert_eq!(step(&mut m, PictureEvent::Want(0)), vec![PictureEffect::Restore { owed: record(60) }]);
    assert!(matches!(m.state, PictureState::Busy { .. }));
    assert!(step(&mut m, PictureEvent::Restored).is_empty());
    assert!(step(&mut m, PictureEvent::Want(0)).is_empty());
}

#[test]
fn levels_asked_while_a_job_is_out_coalesce_to_the_latest() {
    let mut m = PictureMachine::new(None);
    assert_eq!(step(&mut m, PictureEvent::Want(1)), vec![PictureEffect::Apply { level: 1, owed: None }]);
    for level in [2, 3, 4, 5] {
        assert!(step(&mut m, PictureEvent::Want(level)).is_empty(), "one job at a time");
    }
    assert_eq!(
        step(&mut m, PictureEvent::Applied { record: record(52), level: 1 }),
        vec![PictureEffect::Apply { level: 5, owed: Some(record(52)) }],
        "only the latest level is acted on"
    );
    assert!(step(&mut m, PictureEvent::Applied { record: record(60), level: 5 }).is_empty());
    assert!(matches!(m.state, PictureState::Held { level: Some(5), .. }));
    assert!(step(&mut m, PictureEvent::Want(5)).is_empty(), "the held level asks nothing");
}

#[test]
fn leaving_while_an_apply_is_out_restores_once_it_lands() {
    let mut m = PictureMachine::new(None);
    step(&mut m, PictureEvent::Want(2));
    assert!(step(&mut m, PictureEvent::Want(0)).is_empty());
    assert_eq!(step(&mut m, PictureEvent::Applied { record: record(54), level: 2 }), vec![PictureEffect::Restore { owed: record(54) }]);
}

#[test]
fn a_failed_apply_with_nothing_held_goes_off_once() {
    let mut m = PictureMachine::new(None);
    step(&mut m, PictureEvent::Want(2));
    assert_eq!(step(&mut m, PictureEvent::ApplyFailed { halt: Halt::Refused, owed: None }), vec![PictureEffect::Halted(Halt::Refused)]);
    assert_eq!(m.halted(), Some(Halt::Refused));
    for level in [3, 0, -2] {
        assert!(step(&mut m, PictureEvent::Want(level)).is_empty(), "off for the run");
    }
}

#[test]
fn a_failed_apply_over_a_held_level_restores_before_going_off() {
    let mut m = PictureMachine::new(None);
    step(&mut m, PictureEvent::Want(2));
    step(&mut m, PictureEvent::Applied { record: record(54), level: 2 });
    step(&mut m, PictureEvent::Want(3));
    assert_eq!(
        step(&mut m, PictureEvent::ApplyFailed { halt: Halt::Refused, owed: Some(record(54)) }),
        vec![PictureEffect::Restore { owed: record(54) }]
    );
    assert_eq!(m.halted(), None, "not off until the restore is in");
    assert_eq!(step(&mut m, PictureEvent::Restored), vec![PictureEffect::Halted(Halt::Refused)]);
    assert_eq!(m.halted(), Some(Halt::Refused));
}

#[test]
fn a_restore_that_cannot_reach_its_copy_is_parked_not_retried_every_frame() {
    let mut m = PictureMachine::new(Some(record(60)));
    step(&mut m, PictureEvent::Want(0));
    assert!(step(&mut m, PictureEvent::RestoreFailed { halt: None, owed: record(60) }).is_empty());
    assert_eq!(m.halted(), None);
    for _ in 0..3 {
        assert!(step(&mut m, PictureEvent::Want(0)).is_empty(), "parked");
    }
    assert_eq!(
        step(&mut m, PictureEvent::Want(2)),
        vec![PictureEffect::Apply { level: 2, owed: Some(record(60)) }],
        "the next title start tries again, through the apply"
    );
}

#[test]
fn a_failed_restore_goes_off() {
    let mut m = PictureMachine::new(Some(record(60)));
    step(&mut m, PictureEvent::Want(0));
    assert_eq!(
        step(&mut m, PictureEvent::RestoreFailed { halt: Some(Halt::Failed), owed: record(60) }),
        vec![PictureEffect::Halted(Halt::Failed)]
    );
    assert_eq!(m.halted(), Some(Halt::Failed));
}
