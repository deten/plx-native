//! **The Shield layout's focused-item header, as a page holds it**: which item it describes, when it
//! changes, and what it says about it. The paint and the geometry are `plx_ui::shield_header`'s; this
//! is the half that reads the catalog row (`PmsMovie`), which is why it is here and not in `ui`.
//! Shared by every page that wears the header over poster rows (Home, and the Library's Recommended
//! page once it is dressed), so a sibling screen never has to name another for it.
//!
//! - **The subject follows focus once it has RESTED.** A card focus arrives on becomes the subject
//!   after [`SETTLE_MS`] of `Tick` time (the first subject at once), so a held key running along a
//!   row asks the server for no backdrop or logo it passes. Focus on something that is not a card (a
//!   linked heading, nothing) keeps the subject.
//! - **A republished row is the same subject.** The catalog hands a new copy of a card when its
//!   resume point moves; the header describes the new copy without a dissolve.
//! - **What is shown next is warmed.** While the subject has settled and the source is idle, the
//!   card one step along the row has its logo, then its backdrop, warmed, so the common single step
//!   finds both resident.
//!
//! Paint state: no focus, reveal or press decision reads it, so a page leaves it out of its
//! `LogicalState`, as Home's Standard billboard backdrop is.

use std::sync::Arc;

use plx_data::pms::{PmsMovie, KIND_COLLECTION};
use plx_machine::machine::{Measure, Tick};
use plx_ui::shield_header::{self as ui_header, HeaderFacts};
use plx_ui::{Painter, Spring};

/// How long focus must rest on a card before the header takes it as its subject, ms of `Tick`.
pub const SETTLE_MS: u32 = 200;
/// The header text's cross-fade into a new subject: the focus pop's rate, a quick dissolve.
const K_FADE: f32 = plx_ui::consts::K_SCALE;

/// What the header says about its subject, formatted once per subject rather than per frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub sid: u16,
    pub logo_rk: String,
    pub title: String,
    pub subtitle: String,
    pub facts: Vec<String>,
    pub rating: String,
    pub summary: String,
}

impl Facts {
    /// An episode or a season shows its SHOW's logo (falling back to the show's title) over its own
    /// name; anything else its own. The facts follow the measured rows: an episode's address, air
    /// date and runtime; a season's year; a collection's size; a film's or a show's year, runtime
    /// and genre.
    pub fn of(m: &PmsMovie) -> Self {
        let child = matches!(m.kind, 2 | 3) && !m.show_rk.is_empty();
        let (logo_rk, title, subtitle) = if child {
            let show = if m.show_title.is_empty() { &m.title } else { &m.show_title };
            (m.show_rk.clone(), show.clone(), m.title.clone())
        } else {
            (m.rk.clone(), m.title.clone(), String::new())
        };
        let (date, length) = crate::hero_layout::time_facts(i64::from(m.year), &m.aired, m.kind == 3, m.dur_ns / 1_000_000, m.resume_ms);
        let genre = m.genre.clone().filter(|g| !g.is_empty());
        let facts: Vec<String> = match m.kind {
            3 => [Some(plx_ui::fmt::episode_address(i64::from(m.season_index), i64::from(m.ep_index))),
                Some(date), length].into_iter().flatten().collect(),
            2 => [(m.year > 0).then(|| m.year.to_string())].into_iter().flatten().collect(),
            KIND_COLLECTION => vec![plx_ui::fmt::item_count(m.child_count)],
            _ => [Some(date), length, genre].into_iter().flatten().collect(),
        };
        Facts {
            sid: m.sid.raw(),
            logo_rk,
            title,
            subtitle,
            facts: facts.into_iter().filter(|f| !f.is_empty()).collect(),
            rating: m.rating.clone(),
            summary: m.summary.clone(),
        }
    }

    /// The plain values the ui header draws.
    pub fn view(&self) -> HeaderFacts<'_> {
        HeaderFacts {
            sid: self.sid,
            logo_rk: &self.logo_rk,
            title: &self.title,
            subtitle: &self.subtitle,
            facts: &self.facts,
            rating: &self.rating,
            notes: &[],
            summary: &self.summary,
        }
    }
}

/// **The focused-item header**: its subject, the settle that picks it, its formatted facts, the
/// text's cross-fade and the ground under it.
pub struct Header {
    subject: Option<Arc<PmsMovie>>,
    /// The card focus is on while it has not yet rested long enough to be the subject, and the `Tick`
    /// time it arrived at (an absolute clock, never an accumulated delta).
    pending: Option<(plx_plex::plex::ServerId, String, u32)>,
    fade: Spring,
    facts: Facts,
    ground: ui_header::Ground,
}

impl Default for Header {
    fn default() -> Self {
        Self::new()
    }
}

impl Header {
    pub fn new() -> Self {
        Self { subject: None, pending: None, fade: Spring::at(1.0), facts: Facts::default(), ground: ui_header::Ground::new() }
    }

    /// Forget the subject and the colours (a change of layout): the next card is the first again.
    pub fn reset(&mut self) {
        *self = Self::new();
    }

    /// The item the header describes.
    pub fn subject(&self) -> Option<&PmsMovie> {
        self.subject.as_deref()
    }

    /// What the header says about it.
    pub fn facts(&self) -> &Facts {
        &self.facts
    }

    /// Is a focused card still waiting out the settle?
    pub fn settling(&self) -> bool {
        self.pending.is_some()
    }

    /// One frame at `t` with `focused` the card focus is on (`None` on a heading or nothing: the
    /// subject stays). Returns whether the subject changed, for the caller to ask for a frame: the
    /// settle is a TIMER on the page's `Tick`, which runs whether or not a frame presents, and reports
    /// no motion of its own (the billboard countdown's rule).
    pub fn step(&mut self, focused: Option<&Arc<PmsMovie>>, t: Tick) -> bool {
        let dt = t.dt();
        let mut changed = false;
        if let Some(item) = focused.filter(|m| !m.rk.is_empty()) {
            let same = self.subject.as_ref().is_some_and(|s| s.sid == item.sid && s.rk == item.rk);
            if same {
                self.pending = None;
                // the catalog republished the row (a resume point moved): describe the new copy
                if !self.subject.as_ref().is_some_and(|s| Arc::ptr_eq(s, item)) {
                    self.facts = Facts::of(item);
                    self.subject = Some(Arc::clone(item));
                    changed = true;
                }
            } else {
                if !self.pending.as_ref().is_some_and(|(sid, rk, _)| *sid == item.sid && *rk == item.rk) {
                    self.pending = Some((item.sid, item.rk.clone(), t.ms));
                }
                let since = self.pending.as_ref().map_or(t.ms, |pending| pending.2);
                if self.subject.is_none() || t.ms.wrapping_sub(since) >= SETTLE_MS {
                    self.show(item);
                    changed = true;
                }
            }
        } else {
            self.pending = None;
        }
        self.ground.update(dt);
        // decorative: the header's dissolve must not hold the page-freeze snapshot
        plx_machine::motion::report::decorative(|| self.fade.step(1.0, K_FADE, dt));
        changed
    }

    /// [`Self::step`] for a page whose cards are held by value rather than shared (a library's hub
    /// rows): the focused item is copied only when it is not the subject already. A republished copy
    /// of the subject (a moved resume point) keeps the facts the subject was shown with.
    pub fn step_owned(&mut self, focused: Option<&PmsMovie>, t: Tick) -> bool {
        let shared = focused.map(|item| match &self.subject {
            Some(subject) if subject.sid == item.sid && subject.rk == item.rk => Arc::clone(subject),
            _ => Arc::new(item.clone()),
        });
        self.step(shared.as_ref(), t)
    }

    fn show(&mut self, item: &Arc<PmsMovie>) {
        let first = self.subject.is_none();
        self.facts = Facts::of(item);
        self.subject = Some(Arc::clone(item));
        self.pending = None;
        self.ground.subject(item.has_blur.then_some(item.blur), Some((item.sid.raw(), item.art.as_str())));
        if !first {
            self.fade.jump(0.0);
        }
    }

    /// While the subject has settled and the source is idle, warm `next`'s logo, then its backdrop:
    /// the card one step along the row, so the common single step finds both resident. One key a
    /// frame, the billboard's prefetch rule.
    pub fn warm(&self, next: Option<&PmsMovie>) {
        use plx_ui::tex::Warm;
        let Some(next) = next.filter(|m| !m.rk.is_empty() && !self.settling() && plx_ui::tex::source_idle()) else { return };
        let logo_rk = Facts::of(next).logo_rk;
        if plx_ui::tex::logo_warm(next.sid.raw(), &logo_rk) == Warm::Claimed {
            return;
        }
        plx_ui::tex::warm_on(next.sid.raw(), &next.art, 1280, 720, false, None);
    }

    /// The ground: the tinted wash and the subject's backdrop.
    pub fn draw_ground(&self, p: Painter) {
        self.ground.draw(p);
    }

    /// The rail's capsule filled with this ground: a row's last layer, so the cards it has slid off
    /// the left edge pass under the rail (`shield_nav::draw_rail_ground`).
    pub fn draw_rail_ground(&self, p: Painter) {
        plx_ui::shield_nav::draw_rail_ground(p, |x, y| self.ground.sample(x, y));
    }

    /// The header's column, at the subject cross-fade.
    pub fn draw_text(&self, p: Painter, measure: &dyn Measure) {
        if self.subject.is_some() {
            ui_header::draw(p.alpha(self.fade.pos), &self.facts.view(), measure);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(rk: &str, c: f32) -> Arc<PmsMovie> {
        Arc::new(PmsMovie { rk: rk.into(), title: rk.into(), has_blur: true, blur: [[c, 0.1, 0.1]; 4], ..Default::default() })
    }

    fn tick(ms: u32) -> Tick {
        Tick { ms, dt_us: 16_667 }
    }

    /// The first subject is taken at once; the next only once focus has rested on it for the settle,
    /// and a card merely passed through never.
    #[test]
    fn the_subject_follows_focus_once_it_has_rested() {
        let _guard = plx_base::testlock::serial();
        let (a, b, c) = (item("a", 0.5), item("b", 0.3), item("c", 0.2));
        let mut h = Header::new();
        assert!(h.step(Some(&a), tick(0)), "the first subject is immediate");
        assert_eq!(h.subject().map(|m| m.rk.as_str()), Some("a"));
        for ms in [100, 116, 132, 148] {
            assert!(!h.step(Some(&b), tick(ms)));
        }
        assert!(h.settling());
        for ms in [164, 180, 196, 212, 228] {
            assert!(!h.step(Some(&c), tick(ms)), "c has not rested yet");
        }
        assert_eq!(h.subject().map(|m| m.rk.as_str()), Some("a"), "b was passed through, never shown");
        let changed: Vec<bool> = (0..20).map(|i| h.step(Some(&c), tick(244 + i * 16))).collect();
        assert!(changed.iter().any(|&c| c));
        assert_eq!(h.subject().map(|m| m.rk.as_str()), Some("c"));
        assert!(!h.settling());
        // nothing focused (a heading): the subject stays
        assert!(!h.step(None, tick(1000)));
        assert_eq!(h.subject().map(|m| m.rk.as_str()), Some("c"));
    }

    /// A republished copy of the subject is described at once, without waiting or dissolving.
    #[test]
    fn a_republished_subject_is_described_at_once() {
        let _guard = plx_base::testlock::serial();
        let a = item("a", 0.5);
        let mut h = Header::new();
        h.step(Some(&a), tick(0));
        let copy = Arc::new(PmsMovie { summary: "new".into(), ..(*a).clone() });
        assert!(h.step(Some(&copy), tick(16)));
        assert_eq!(h.facts().summary, "new");
        assert!(!h.settling());
    }

    /// The facts follow the item's kind: a film's year, runtime and genre; an episode under its show's
    /// logo with its own name as the subtitle; a season under its show; a collection's size.
    #[test]
    fn the_facts_follow_the_kind() {
        let film = PmsMovie { rk: "1".into(), title: "A Film".into(), year: 2019, dur_ns: 7_440_000_000_000,
            genre: Some("Drama".into()), rating: "PG".into(), ..Default::default() };
        let f = Facts::of(&film);
        assert_eq!((f.logo_rk.as_str(), f.title.as_str(), f.subtitle.as_str()), ("1", "A Film", ""));
        assert_eq!(f.facts.first().map(String::as_str), Some("2019"));
        assert_eq!(f.facts.last().map(String::as_str), Some("Drama"));
        assert_eq!(f.facts.len(), 3, "{:?}", f.facts);
        assert_eq!(f.rating, "PG");
        let episode = PmsMovie { rk: "9".into(), kind: 3, show_rk: "5".into(), show_title: "A Show".into(),
            title: "Pilot".into(), season_index: 1, ep_index: 2, ..Default::default() };
        let e = Facts::of(&episode);
        assert_eq!((e.logo_rk.as_str(), e.title.as_str(), e.subtitle.as_str()), ("5", "A Show", "Pilot"));
        assert_eq!(e.facts.first(), Some(&plx_ui::fmt::episode_address(1, 2)));
        let season = PmsMovie { rk: "7".into(), kind: 2, show_rk: "5".into(), show_title: "A Show".into(),
            title: "Season 1".into(), year: 2020, ..Default::default() };
        let s = Facts::of(&season);
        assert_eq!((s.logo_rk.as_str(), s.subtitle.as_str()), ("5", "Season 1"));
        assert_eq!(s.facts, vec!["2020".to_string()]);
        let set = PmsMovie { rk: "3".into(), kind: KIND_COLLECTION, title: "A Set".into(), child_count: 4, ..Default::default() };
        assert_eq!(Facts::of(&set).facts, vec![plx_ui::fmt::item_count(4)]);
    }

    /// The header animates (the ui module guide's rule for anything that animates): a subject change's
    /// dissolve reports motion while it runs, a settled header reports none, and the settle TIMER
    /// itself is no motion.
    #[test]
    fn the_header_reports_while_it_dissolves_and_goes_quiet_at_rest() {
        let _guard = plx_base::testlock::serial();
        let (a, b) = (item("a", 0.6), item("b", 0.1));
        let mut h = Header::new();
        let mut ms = 0u32;
        let mut frame = |h: &mut Header, focused: &Arc<PmsMovie>| {
            ms += 16;
            plx_machine::motion::report::scoped_motion(|| h.step(Some(focused), tick(ms)))
        };
        for _ in 0..600 { frame(&mut h, &a); }
        assert_eq!(frame(&mut h, &a), (false, false), "a settled header asks for nothing");
        let waiting = (0..SETTLE_MS / 16 - 1).map(|_| frame(&mut h, &b)).collect::<Vec<_>>();
        assert!(waiting.iter().all(|&(changed, moving)| !changed && !moving), "the settle is a timer, not motion");
        let mut switched = false;
        let mut moved = 0;
        for _ in 0..30 {
            let (changed, moving) = frame(&mut h, &b);
            switched |= changed;
            moved += usize::from(switched && moving);
        }
        assert!(switched && moved > 5, "the dissolve into the new subject reports while it runs ({moved} frames)");
        for _ in 0..900 { frame(&mut h, &b); }
        assert_eq!(frame(&mut h, &b), (false, false), "and goes quiet once it has landed");
    }
}
