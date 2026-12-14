//! The brightness runner against an in-memory television (`plx_os::tv::picture::fake::FakeTv`) and an
//! in-memory saved record: every exit path puts the value back, a crash is repaired at the next
//! start, the owner's own change is kept, a refusal turns the nudge off cleanly, episodes share their
//! show's level, and a playback with no level makes no call at all.
use super::*;
use plx_os::tv::picture::fake::FakeTv;
use plx_os::tv::picture::Method;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;

/// The television and the session's saved record.
struct FakeIo {
    tv: Mutex<FakeTv>,
    saved: Mutex<Option<PictureRestore>>,
    save_fails: Mutex<bool>,
}

impl FakeIo {
    fn new() -> Arc<FakeIo> {
        Arc::new(FakeIo { tv: Mutex::new(FakeTv::new()), saved: Mutex::new(None), save_fails: Mutex::new(false) })
    }
    fn value(&self) -> u8 {
        self.tv.lock().unwrap().value("brightness")
    }
    fn calls(&self) -> usize {
        self.tv.lock().unwrap().calls.len()
    }
    fn writes(&self) -> Vec<String> {
        self.tv.lock().unwrap().calls.iter().filter(|(m, _)| *m == Method::Set).map(|(_, p)| p.clone()).collect()
    }
    fn saved(&self) -> Option<PictureRestore> {
        self.saved.lock().unwrap().clone()
    }
}

impl PictureIo for FakeIo {
    fn read(&self, key: Key, dimension: Option<&Dimension>) -> Result<Reading, Failure> {
        let raw = self.tv.lock().unwrap().answer(Method::Get, &picture::get_payload(key, dimension));
        let reading = picture::parse_get(&raw, key)?;
        match dimension {
            Some(asked) if asked.complete() && reading.dimension.complete() && !asked.agrees(&reading.dimension) => Err(Failure::OtherDimension),
            _ => Ok(reading),
        }
    }
    fn write(&self, key: Key, value: u8, dimension: Option<&Dimension>) -> Result<(), Failure> {
        picture::grade_set(&self.tv.lock().unwrap().answer(Method::Set, &picture::set_payload(key, value, dimension)))
    }
    fn save(&self, record: Option<&PictureRestore>) -> bool {
        if *self.save_fails.lock().unwrap() {
            return false;
        }
        *self.saved.lock().unwrap() = record.cloned();
        true
    }
}

thread_local! {
    /// The profile's remembered levels, by the title's ratingKey.
    static LEVELS: RefCell<HashMap<String, i8>> = RefCell::new(HashMap::new());
}

const MEMORY: Memory = Memory {
    title: |t| {
        let rating_key = if t.episode && !t.show_rk.is_empty() { t.show_rk } else { t.rating_key };
        (!rating_key.is_empty()).then(|| BrightnessTitle { machine_id: "m".into(), rating_key: rating_key.into() })
    },
    recall: |t| LEVELS.with(|l| l.borrow().get(&t.rating_key).copied().unwrap_or(0)),
    remember: |t, level| {
        LEVELS.with(|l| {
            let mut l = l.borrow_mut();
            if level == 0 { l.remove(&t.rating_key); } else { l.insert(t.rating_key.clone(), level); }
        })
    },
};

fn remembered(rk: &str, level: i8) {
    LEVELS.with(|l| l.borrow_mut().insert(rk.to_owned(), level));
}

fn runner(io: &Arc<FakeIo>, owed: Option<PictureRestore>) -> Brightness {
    LEVELS.with(|l| l.borrow_mut().clear());
    Brightness::with(Arc::clone(io) as Arc<dyn PictureIo>, MEMORY, owed, true, true)
}

fn movie(rk: &str) -> TitleParts<'_> {
    TitleParts { sid: ServerId::UNSET, rating_key: rk, show_rk: "", episode: false }
}

fn episode<'a>(rk: &'a str, show: &'a str) -> TitleParts<'a> {
    TitleParts { sid: ServerId::UNSET, rating_key: rk, show_rk: show, episode: true }
}

fn frame(b: &mut Brightness, phase: Phase, title: TitleParts<'_>) {
    b.tick(Facts { phase, title });
}

fn off(b: &mut Brightness) {
    frame(b, Phase::Off, movie(""));
}

#[test]
fn a_playback_with_no_level_makes_no_call() {
    let io = FakeIo::new();
    let mut b = runner(&io, None);
    off(&mut b);
    for phase in [Phase::Title, Phase::Hold, Phase::Title, Phase::Off] {
        frame(&mut b, phase, movie("film"));
    }
    b.background();
    b.foreground();
    frame(&mut b, Phase::Title, movie("film"));
    assert_eq!(io.calls(), 0, "Normal with nothing owed asks the television nothing");
    assert_eq!(io.saved(), None);
    assert_eq!(b.offer(), Offer::Available { level: 0 });
}

#[test]
fn a_host_without_a_picture_service_offers_no_row_and_calls_nothing() {
    let io = FakeIo::new();
    remembered("film", 3);
    let mut b = Brightness::with(Arc::clone(&io) as Arc<dyn PictureIo>, MEMORY, None, false, true);
    remembered("film", 3);
    frame(&mut b, Phase::Title, movie("film"));
    b.set_level(4);
    assert_eq!(io.calls(), 0);
    assert_eq!(b.offer(), Offer::Hidden);
}

#[test]
fn a_level_applies_at_start_holds_through_pause_and_seek_and_goes_back_on_exit() {
    let io = FakeIo::new();
    let mut b = runner(&io, None);
    remembered("film", 3);
    frame(&mut b, Phase::Title, movie("film"));
    assert_eq!(io.value(), 56, "+3 is +6 points");
    let saved = io.saved().expect("the original is saved before the change");
    assert_eq!((saved.original, saved.applied, saved.key), (50, 56, Key::Brightness));
    assert_eq!(saved.dimension.picture_mode, "normal");
    let calls = io.calls();
    // Paused, seeking, a menu open: still the title's phase; a resolve holds.
    for phase in [Phase::Title, Phase::Hold, Phase::Title] {
        frame(&mut b, phase, movie("film"));
    }
    assert_eq!(io.calls(), calls, "a held level asks nothing more");
    assert_eq!(b.offer(), Offer::Available { level: 3 });
    // BACK, Stop, the end of the stream or a failure: all are the Off phase.
    off(&mut b);
    assert_eq!(io.value(), 50);
    assert_eq!(io.saved(), None, "nothing is owed once it is back");
    assert_eq!(b.offer(), Offer::Hidden);
}

#[test]
fn the_background_puts_it_back_at_once_and_the_return_applies_it_again() {
    let io = FakeIo::new();
    let mut b = runner(&io, None);
    remembered("film", -2);
    frame(&mut b, Phase::Title, movie("film"));
    assert_eq!(io.value(), 46);
    b.background();
    assert_eq!(io.value(), 50, "Home, an input change or a relaunch restores without waiting for a frame");
    frame(&mut b, Phase::Title, movie("film"));
    assert_eq!(io.value(), 50, "a frame in the background applies nothing");
    b.foreground();
    frame(&mut b, Phase::Title, movie("film"));
    assert_eq!(io.value(), 46);
}

#[test]
fn the_queue_moving_on_follows_the_next_titles_level() {
    let io = FakeIo::new();
    let mut b = runner(&io, None);
    remembered("show-a", 4);
    remembered("film-b", -1);
    frame(&mut b, Phase::Title, episode("e1", "show-a"));
    assert_eq!(io.value(), 58);
    let calls = io.calls();
    frame(&mut b, Phase::Hold, episode("e1", "show-a"));
    frame(&mut b, Phase::Title, episode("e2", "show-a"));
    assert_eq!(io.calls(), calls, "the next episode of the same show keeps the level, no call");
    frame(&mut b, Phase::Title, movie("film-b"));
    assert_eq!(io.value(), 48, "-1 from the ORIGINAL 50, not from the +4");
    assert_eq!(io.saved().map(|r| r.original), Some(50));
    frame(&mut b, Phase::Title, movie("film-c"));
    assert_eq!(io.value(), 50, "a title with no level puts the original back");
    assert_eq!(io.saved(), None);
}

#[test]
fn the_slider_applies_live_clamps_and_is_remembered_per_show() {
    let io = FakeIo::new();
    let mut b = runner(&io, None);
    frame(&mut b, Phase::Title, episode("e1", "show-a"));
    b.set_level(2);
    assert_eq!(io.value(), 54);
    b.set_level(9);
    assert_eq!(io.value(), 60, "clamped to +5");
    assert_eq!(b.offer(), Offer::Available { level: 5 });
    assert_eq!((MEMORY.recall)(&BrightnessTitle { machine_id: "m".into(), rating_key: "show-a".into() }), 5);
    b.set_level(0);
    assert_eq!(io.value(), 50);
    assert_eq!(io.saved(), None);
    assert_eq!((MEMORY.recall)(&BrightnessTitle { machine_id: "m".into(), rating_key: "show-a".into() }), 0, "Normal forgets it");
}

#[test]
fn a_value_left_by_a_crash_is_put_back_on_the_first_frame() {
    let io = FakeIo::new();
    io.tv.lock().unwrap().set_by_hand("brightness", 60);
    let owed = PictureRestore { key: Key::Brightness, original: 50, applied: 60, dimension: FakeTv::new().active };
    *io.saved.lock().unwrap() = Some(owed.clone());
    let mut b = runner(&io, Some(owed));
    off(&mut b);
    assert_eq!(io.value(), 50);
    assert_eq!(io.saved(), None, "repaired and cleared");
}

#[test]
fn a_value_the_owner_changed_by_hand_is_kept() {
    let io = FakeIo::new();
    let mut b = runner(&io, None);
    remembered("film", 3);
    frame(&mut b, Phase::Title, movie("film"));
    io.tv.lock().unwrap().set_by_hand("brightness", 70);
    off(&mut b);
    assert_eq!(io.value(), 70, "the owner's value stands");
    assert_eq!(io.saved(), None, "and the saved original is dropped");
    // The same at boot: the record says 60 was set, the set holds 40.
    let io = FakeIo::new();
    io.tv.lock().unwrap().set_by_hand("brightness", 40);
    let owed = PictureRestore { key: Key::Brightness, original: 50, applied: 60, dimension: FakeTv::new().active };
    *io.saved.lock().unwrap() = Some(owed.clone());
    let mut b = runner(&io, Some(owed));
    off(&mut b);
    assert_eq!((io.value(), io.saved()), (40, None));
    assert!(io.writes().is_empty());
}

#[test]
fn a_change_the_owner_made_during_the_title_becomes_the_new_original() {
    let io = FakeIo::new();
    let mut b = runner(&io, None);
    remembered("film", 1);
    frame(&mut b, Phase::Title, movie("film"));
    io.tv.lock().unwrap().set_by_hand("brightness", 30);
    b.set_level(2);
    assert_eq!(io.value(), 34, "from the owner's 30");
    off(&mut b);
    assert_eq!(io.value(), 30);
}

#[test]
fn a_refused_write_turns_the_nudge_off_cleanly_and_once() {
    let io = FakeIo::new();
    io.tv.lock().unwrap().refuse_writes = Some("Permission denied".into());
    let mut b = runner(&io, None);
    remembered("film", 3);
    frame(&mut b, Phase::Title, movie("film"));
    assert_eq!(io.value(), 50);
    assert_eq!(io.saved(), None, "nothing is left half-applied");
    assert_eq!(b.offer(), Offer::Unavailable);
    let calls = io.calls();
    for _ in 0..5 {
        frame(&mut b, Phase::Title, movie("film"));
    }
    b.set_level(4);
    off(&mut b);
    frame(&mut b, Phase::Title, movie("other"));
    assert_eq!(io.calls(), calls, "no retry loop");
}

#[test]
fn a_refusal_after_a_level_applied_puts_the_original_back_first() {
    let io = FakeIo::new();
    let mut b = runner(&io, None);
    remembered("film", 2);
    frame(&mut b, Phase::Title, movie("film"));
    assert_eq!(io.value(), 54);
    io.tv.lock().unwrap().refuse_writes = Some("Permission denied".into());
    b.set_level(3);
    assert_eq!(b.offer(), Offer::Unavailable);
    // The restore was refused too (the fake refuses every write): the record stays for the next start.
    assert_eq!(io.saved().map(|r| r.applied), Some(54));
    io.tv.lock().unwrap().refuse_writes = None;
    let owed = io.saved();
    let mut next = runner(&io, owed);
    off(&mut next);
    assert_eq!((io.value(), io.saved()), (50, None), "the next start repairs it");
}

#[test]
fn an_unsaved_original_changes_nothing() {
    let io = FakeIo::new();
    *io.save_fails.lock().unwrap() = true;
    let mut b = runner(&io, None);
    remembered("film", 3);
    frame(&mut b, Phase::Title, movie("film"));
    assert!(io.writes().is_empty(), "no change before the original is safe");
    assert_eq!(b.offer(), Offer::Unavailable);
}

#[test]
fn a_level_set_in_another_picture_mode_is_put_back_in_that_mode() {
    let io = FakeIo::new();
    let mut b = runner(&io, None);
    remembered("film", 3);
    frame(&mut b, Phase::Title, movie("film"));
    let sdr = io.tv.lock().unwrap().active.clone();
    // The next title plays in HDR: the set changes copy under the held level.
    let hdr = Dimension { dynamic_range: "hdr".into(), ..sdr.clone() };
    io.tv.lock().unwrap().active = hdr.clone();
    remembered("film-hdr", -1);
    frame(&mut b, Phase::Title, movie("film-hdr"));
    let tv = io.tv.lock().unwrap();
    assert_eq!(tv.value_in(&sdr, "brightness"), 50, "the SDR copy went back");
    assert_eq!(tv.value_in(&hdr, "brightness"), 48, "and the HDR copy took the new level from its own original");
    drop(tv);
    off(&mut b);
    let tv = io.tv.lock().unwrap();
    assert_eq!((tv.value_in(&sdr, "brightness"), tv.value_in(&hdr, "brightness")), (50, 50));
}

#[test]
fn only_the_one_key_is_ever_written() {
    let io = FakeIo::new();
    let mut b = runner(&io, None);
    remembered("film", -5);
    frame(&mut b, Phase::Title, movie("film"));
    b.set_level(5);
    off(&mut b);
    for payload in io.writes() {
        let v: serde_json::Value = serde_json::from_str(&payload).unwrap();
        assert_eq!(v["settings"].as_object().map(|o| o.keys().cloned().collect::<Vec<_>>()), Some(vec!["brightness".to_owned()]), "{payload}");
        assert_eq!(v["category"], "picture");
    }
}

#[test]
fn a_target_stays_within_the_keys_range() {
    assert_eq!(target(50, 5), 60);
    assert_eq!(target(50, -5), 40);
    assert_eq!(target(96, 5), 100);
    assert_eq!(target(3, -5), 0);
}
