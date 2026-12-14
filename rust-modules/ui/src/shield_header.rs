//! **The Shield layout's focused-item header**: the fixed text column a Home-like page wears above
//! its rows, and the ground keyed from that item's artwork under it. Geometry and paint over plain
//! values ([`HeaderFacts`]); which item the header describes, and when, is the page's
//! (`appkit::shield_header` holds that choice and the formatting of the facts).
//!
//! Every number is measured off the Plex app on Android TV at 1920x1080, the same logical space this
//! app draws in, and pinned by this module's tests.
//!
//! - **The column** ([`draw`]): the item's clearLogo contained in [`LOGO_BOX`] (a shorter box and a
//!   subtitle line for an episode or a season), a facts row with a content-rating plate, and a
//!   two-line summary. No buttons and no pager: the rows under it are the page's controls.
//! - **The ground** ([`Ground`]): the item's UltraBlur corners as a four-corner wash
//!   ([`ground_target`]), its backdrop at [`ART`] dissolving into that wash to the left and below,
//!   both cross-fading when the subject changes. The backdrop is asked of the source only for the
//!   subject the page names ([`Ground::subject`]), so a page that waits for focus to rest before it
//!   names one asks for nothing on the cards a held key passes.

use std::ffi::CString;
use std::os::raw::c_int;

use crate::hero_logo::{HeroLogo, LogoRung};
use crate::hstack::{Flow, Item};
use crate::label::{HAlign, Label};
use crate::shield_rows::CONTENT_X;
use crate::text_view::TextView;
use crate::widgets::{AmbientWash, WashArt};
use crate::{theme, Painter, Rect, Spring};
use plx_machine::machine::Measure;

/// The clearLogo's box for a movie or a show: the logo is contained in it, left and top aligned.
pub const LOGO_BOX: Rect = Rect::new(CONTENT_X, 128.0, 720.0, 160.0);
/// The box's height for an episode or a season, whose subtitle line takes the rest.
pub const LOGO_BOX_SHORT_H: f32 = 100.0;
/// The episode's or the season's own name under the short box: a 48 line at y 240, so both variants
/// end at 288.
pub const SUBTITLE_Y: f32 = 240.0;
pub const SUBTITLE_H: f32 = 48.0;
pub const SUBTITLE_SIZE: c_int = theme::size::HEADLINE;
/// The facts row: 24-tall items 24 apart at y 302.
pub const META_Y: f32 = 302.0;
pub const META_H: f32 = 24.0;
pub const META_GAP: f32 = 24.0;
pub const META_SIZE: c_int = theme::size::CAPTION;
/// The content-rating plate: 32 tall at y 298 (centred on the facts row), the text padded 9 each
/// side, a 2px outline, radius 6.
pub const RATING_Y: f32 = 298.0;
pub const RATING_H: f32 = 32.0;
pub const RATING_PAD: f32 = 9.0;
pub const RATING_EDGE_W: f32 = 2.0;
pub const RATING_RADIUS: f32 = 6.0;
/// The summary: two 32px lines, 820 wide, at y 352, the second ending in an ellipsis.
pub const SUMMARY_Y: f32 = 352.0;
pub const SUMMARY_W: f32 = 820.0;
pub const SUMMARY_LINE: f32 = 32.0;
pub const SUMMARY_LINES: usize = 2;
pub const SUMMARY_SIZE: c_int = theme::size::LABEL;
/// Where the column's last line ends: the rows' cut stands below it.
pub const COLUMN_BOTTOM: f32 = SUMMARY_Y + SUMMARY_LINE * SUMMARY_LINES as f32;
/// The item's backdrop: the right two thirds of the screen, 16:9, top-aligned...
pub const ART: Rect = Rect::new(640.0, 0.0, 1280.0, 720.0);
/// ...dissolving into the ground over its first 360px from the left and its last 240px at the foot.
pub const ART_FADE_W: f32 = 360.0;
pub const ART_FADE_Y: f32 = 480.0;
/// How far the ground leans from the app surface toward the artwork's (luma-capped) corners. The
/// measured app paints the server's colours nearly straight; a hair under that keeps the brightest
/// capped corner under the header's inks (`the_ground_keeps_the_header_readable`).
pub const GROUND_W: f32 = 0.84;

/// What the header says about its item: plain values the page fills from its catalog row.
#[derive(Clone, Copy, Default)]
pub struct HeaderFacts<'a> {
    /// The server `logo_rk` is a key on.
    pub sid: u16,
    /// Whose clearLogo the box shows: an episode's or a season's SHOW.
    pub logo_rk: &'a str,
    /// The run drawn in the box while there is no logo.
    pub title: &'a str,
    /// An episode's or a season's own name: present, the logo box is the short one.
    pub subtitle: &'a str,
    /// The facts, in order ("S5 · E1", a date, "21m", a genre).
    pub facts: &'a [String],
    /// The content rating's plate text, or empty for none.
    pub rating: &'a str,
    /// What follows the plate on the row, in order: a Detail page's play-mode clause ("Converts on
    /// server"), as the Standard facts line ends with it.
    pub notes: &'a [String],
    pub summary: &'a str,
}

/// The logo box for `facts`: the tall one, or the short one over a subtitle.
pub fn logo_box(facts: &HeaderFacts<'_>) -> Rect {
    if facts.subtitle.is_empty() {
        LOGO_BOX
    } else {
        Rect::new(LOGO_BOX.x, LOGO_BOX.y, LOGO_BOX.w, LOGO_BOX_SHORT_H)
    }
}

/// The plate around a content rating `text_w` wide, its left edge at `x`.
pub fn rating_rect(x: f32, text_w: f32) -> Rect {
    Rect::new(x, RATING_Y, text_w + 2.0 * RATING_PAD, RATING_H)
}

/// The summary's first cap top inside its 32px line: the cap band centred on the line box.
pub fn summary_cap_top(measure: &dyn Measure) -> f32 {
    SUMMARY_Y + (SUMMARY_LINE - measure.cap_h(SUMMARY_SIZE)) * 0.5
}

/// **The header**, through `p` (its alpha is the subject cross-fade). Every run is server text and
/// elides; the facts row drops what no longer fits the summary's width: the notes after the plate
/// first, then the plate, then the facts from the last.
pub fn draw(p: Painter, facts: &HeaderFacts<'_>, measure: &dyn Measure) {
    let short = !facts.subtitle.is_empty();
    let rung = if short { LogoRung::Compact } else { LogoRung::Hero };
    HeroLogo::new(facts.sid, facts.logo_rk, facts.title, rung).draw_boxed(p, logo_box(facts), measure);
    if short {
        let line = plx_gfx::text::elide_by(facts.subtitle, LOGO_BOX.w, false,
            |t| measure.width_str(t, SUBTITLE_SIZE, true));
        if let Ok(c) = CString::new(line) {
            Label::new(c.as_ptr(), SUBTITLE_SIZE, theme::SHIELD_HERO_SUBTITLE).bold()
                .draw(p, Rect::new(CONTENT_X, SUBTITLE_Y, LOGO_BOX.w, SUBTITLE_H));
        }
    }
    let right = CONTENT_X + SUMMARY_W;
    let mut row = Flow::new(CONTENT_X, META_GAP);
    for fact in facts.facts.iter().filter(|f| !f.is_empty()) {
        let w = measure.width_str(fact, META_SIZE, false);
        if row.next_x() + w > right {
            break;
        }
        let Some(span) = row.push(Item::new(w)) else { continue };
        if let Ok(c) = CString::new(fact.as_str()) {
            Label::new(c.as_ptr(), META_SIZE, theme::SHIELD_HERO_TEXT).draw(p, Rect::new(span.x, META_Y, span.w, META_H));
        }
    }
    let mut plated = facts.rating.is_empty();
    if !facts.rating.is_empty() {
        let w = measure.width_str(facts.rating, META_SIZE, false);
        let plate = rating_rect(row.next_x(), w);
        if plate.x + plate.w <= right {
            p.rect(plate, RATING_RADIUS, theme::SHIELD_RATING_FILL, theme::SHIELD_RATING_FILL, 0.0);
            p.rring(plate, RATING_RADIUS, RATING_EDGE_W, theme::SHIELD_RATING_EDGE);
            if let Ok(c) = CString::new(facts.rating) {
                Label::new(c.as_ptr(), META_SIZE, theme::SHIELD_RATING_INK).h(HAlign::Center).draw(p, plate);
            }
            row.push(Item::new(plate.w));
            plated = true;
        }
    }
    for note in facts.notes.iter().filter(|n| !n.is_empty() && plated) {
        let w = measure.width_str(note, META_SIZE, false);
        if row.next_x() + w > right {
            break;
        }
        let Some(span) = row.push(Item::new(w)) else { continue };
        if let Ok(c) = CString::new(note.as_str()) {
            Label::new(c.as_ptr(), META_SIZE, theme::SHIELD_HERO_TEXT).draw(p, Rect::new(span.x, META_Y, span.w, META_H));
        }
    }
    if !facts.summary.is_empty() {
        TextView::new(facts.summary, SUMMARY_SIZE, theme::SHIELD_HERO_TEXT)
            .with_measure(measure)
            .leading(SUMMARY_LINE)
            .max_lines(SUMMARY_LINES)
            .draw(p, Rect::new(CONTENT_X, summary_cap_top(measure), SUMMARY_W, 0.0));
    }
}

/// The four corners a page's ground dissolves toward for an item: its server-computed UltraBlur
/// colours (`blur`, corner-major TL, TR, BR, BL, as the catalog carries them), luma-capped and leaned
/// by [`GROUND_W`].
pub fn ground_target(blur: [[f32; 3]; 4]) -> [[f32; 4]; 4] {
    AmbientWash::keyed(blur, [GROUND_W; 4])
}

/// **The header's ground**: the tinted wash and the subject's backdrop over it, each cross-fading
/// when the subject changes. It opens on the measured neutral diagonal and is keyed by the first
/// subject that carries colours; a subject with none HOLDS the ground where it is (the
/// `PageGround` rule), so one artless poster does not flash the page grey on the way past.
pub struct Ground {
    wash: AmbientWash,
    /// The last target keyed from artwork, held for a subject with no colours.
    target: [[f32; 4]; 4],
    /// Has a subject keyed the wash yet? The first one is jumped to, not dissolved from grey.
    keyed: bool,
    /// The subject's backdrop `(server, path)`, and how far it has faded in.
    art: Option<(u16, String)>,
    art_a: Spring,
    /// The previous subject's backdrop, fading out over the incoming one.
    prev: Option<(u16, String)>,
    prev_a: Spring,
}

impl Default for Ground {
    fn default() -> Self {
        Self::new()
    }
}

impl Ground {
    pub fn new() -> Self {
        Self {
            wash: AmbientWash::flat(theme::SURFACE_APP),
            target: theme::SHIELD_GROUND_NEUTRAL,
            keyed: false,
            art: None,
            art_a: Spring::at(0.0),
            prev: None,
            prev_a: Spring::at(0.0),
        }
    }

    /// The page's subject changed: `blur` its colours (or `None`), `art` its backdrop (`None` for an
    /// item with none). The backdrop becomes the incoming layer and the one on screen fades out over
    /// it; the same backdrop again changes nothing.
    pub fn subject(&mut self, blur: Option<[[f32; 3]; 4]>, art: Option<(u16, &str)>) {
        if let Some(blur) = blur {
            self.target = ground_target(blur);
        }
        let art = art.filter(|(_, path)| !path.is_empty());
        let same = match (&self.art, art) {
            (Some((s, a)), Some((t, b))) => *s == t && a == b,
            (None, None) => true,
            _ => false,
        };
        if same {
            return;
        }
        if self.art.is_some() && self.art_a.pos > self.prev_a.pos {
            self.prev = self.art.take();
            self.prev_a.jump(self.art_a.pos);
        }
        self.art = art.map(|(s, p)| (s, p.to_owned()));
        self.art_a.jump(0.0);
    }

    /// One frame: dissolve the wash toward the target (jumped to the first time), fade the subject's
    /// backdrop in once its texture is resident and the previous one out.
    pub fn update(&mut self, dt: f32) {
        if !self.keyed {
            self.wash.jump(self.target);
            self.keyed = true;
        }
        let resident = resolve(self.art.as_ref()).0 != 0;
        // decorative atmosphere: none of it may hold the page-freeze snapshot (`idle::decorative`)
        plx_machine::motion::report::decorative(|| {
            self.wash.step(self.target, AmbientWash::K, dt);
            if resident {
                self.art_a.step(1.0, AmbientWash::K, dt);
            }
            if self.prev.is_some() {
                self.prev_a.step(0.0, AmbientWash::K, dt);
            }
        });
        if self.prev.is_some() && self.prev_a.pos < 0.01 {
            self.prev = None;
            self.prev_a.jump(0.0);
        }
    }

    /// The target the wash is dissolving toward.
    pub fn target(&self) -> [[f32; 4]; 4] {
        self.target
    }

    /// The colour the ground puts at `(x, y)`.
    pub fn sample(&self, x: f32, y: f32) -> [f32; 3] {
        self.wash.sample(Rect::FULL, x, y)
    }

    /// The backdrop the ground shows, and the one fading out under it.
    pub fn art(&self) -> (Option<&str>, Option<&str>) {
        (self.art.as_ref().map(|(_, a)| a.as_str()), self.prev.as_ref().map(|(_, a)| a.as_str()))
    }

    /// Paint the ground over the whole screen: the wash with the subject's backdrop in one pass, the
    /// outgoing backdrop over it, then the two dissolves of the art's edges into the wash.
    pub fn draw(&self, p: Painter) {
        let cur = resolve(self.art.as_ref());
        if let Some((_, path)) = self.art.as_ref().filter(|_| cur.0 == 0) {
            crate::placeholder::note(p, crate::placeholder::Reason::HomeBackdrop, path);
        }
        let a = if cur.0 != 0 { self.art_a.pos } else { 0.0 };
        let art = (a > 0.01).then(|| WashArt {
            tex: cur.0,
            rect: ART,
            uv: ART.cover_uv(cur.1, cur.2, crate::Crop::Centre),
            tint: theme::with_a(theme::TINT_WHITE, a),
        });
        self.wash.draw_ground(p, Rect::FULL, art, None, None);
        let prev = resolve(self.prev.as_ref());
        let pa = if prev.0 != 0 { self.prev_a.pos } else { 0.0 };
        if pa > 0.01 {
            p.tex_uv(prev.0, ART.cover_uv(prev.1, prev.2, crate::Crop::Centre), ART, 0.0,
                theme::with_a(theme::TINT_WHITE, pa));
        }
        if a > 0.01 || pa > 0.01 {
            self.draw_fades(p);
        }
    }

    /// The art's left and bottom edges dissolving into the wash: the wash's own colour laid over the
    /// art at a falling alpha (`AmbientWash::sample`'s one job). Each strip keeps ONE colour along its
    /// alpha axis, so the straight-alpha gradient interpolates exactly.
    fn draw_fades(&self, p: Painter) {
        let ink = |c: [f32; 3], a: f32| [c[0], c[1], c[2], a];
        let (top, foot) = (self.sample(ART.x, ART.y), self.sample(ART.x, ART.y + ART.h));
        p.grad4(Rect::new(ART.x, ART.y, ART_FADE_W, ART.h),
            [ink(top, 1.0), ink(top, 0.0), ink(foot, 0.0), ink(foot, 1.0)]);
        let (left, right) = (foot, self.sample(ART.x + ART.w, ART.y + ART.h));
        p.grad4(Rect::new(ART.x, ART_FADE_Y, ART.w, ART.y + ART.h - ART_FADE_Y),
            [ink(left, 0.0), ink(right, 0.0), ink(right, 1.0), ink(left, 1.0)]);
    }
}

/// A backdrop's texture at the hero request size: the Standard hero's own key, so the two layouts
/// share one cached picture per item.
fn resolve(art: Option<&(u16, String)>) -> (u32, f32, f32) {
    art.map_or((0, 0.0, 0.0), |(sid, path)| crate::widgets::resolve_tex_wh_on(*sid, path, 1280, 720, 0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shield_rows::{HEADING_Y, ROWS_CLIP_TOP};

    /// The measured column: logo box 720x160 at 127,128 (720x100 over a subtitle at 240, so both end
    /// at 288), facts at 302 with the plate centred on them, the summary 820 wide on two 32 lines at
    /// 352 ending above the rows' cut; the art the right two thirds, 16:9.
    #[test]
    fn the_header_column_is_the_measured_one() {
        let movie = HeaderFacts::default();
        assert_eq!(logo_box(&movie), Rect::new(127.0, 128.0, 720.0, 160.0));
        let episode = HeaderFacts { subtitle: "Pilot", ..Default::default() };
        let short = logo_box(&episode);
        assert_eq!(short, Rect::new(127.0, 128.0, 720.0, 100.0));
        assert_eq!(short.y + short.h + 12.0, SUBTITLE_Y);
        assert_eq!(SUBTITLE_Y + SUBTITLE_H, LOGO_BOX.y + LOGO_BOX.h, "both variants end at 288");
        assert_eq!(rating_rect(412.0, 53.0), Rect::new(412.0, 298.0, 71.0, 32.0), "a five-letter plate is 71 wide");
        assert_eq!(RATING_Y + RATING_H * 0.5, META_Y + META_H * 0.5, "the plate centres on the facts row");
        assert_eq!((SUMMARY_Y, SUMMARY_W, SUMMARY_LINE * SUMMARY_LINES as f32), (352.0, 820.0, 64.0));
        assert!(COLUMN_BOTTOM <= ROWS_CLIP_TOP && ROWS_CLIP_TOP < HEADING_Y);
        assert_eq!(ART, Rect::new(640.0, 0.0, 1280.0, 720.0));
        assert_eq!(ART.x + ART.w, crate::consts::SCR_W);
        assert!(ART_FADE_Y < ART.y + ART.h);
    }

    /// A logo box contains its logo: a wide mark is held by the box's width, a tall one by its height,
    /// and a degenerate source draws nothing.
    #[test]
    fn a_logo_is_contained_in_its_box() {
        use crate::hero_logo::fit_box;
        assert_eq!(fit_box(1000.0, 100.0, 720.0, 160.0), (720.0, 72.0));
        assert_eq!(fit_box(200.0, 200.0, 720.0, 160.0), (160.0, 160.0));
        assert_eq!(fit_box(0.0, 100.0, 720.0, 160.0), (0.0, 0.0));
        assert_eq!(fit_box(f32::NAN, 100.0, 720.0, 160.0), (0.0, 0.0));
    }

    /// The ground keeps the header readable on the brightest artwork: a heading's ink over the
    /// brightest capped corner stays above 4.5:1, and the header's dimmer inks (all at least
    /// `size::CAPTION`, large text) above the 3:1 large-text floor `AmbientWash` holds its grounds to.
    #[test]
    fn the_ground_keeps_the_header_readable() {
        fn over(ink: [f32; 4], g: [f32; 4]) -> [f32; 4] {
            std::array::from_fn(|i| if i == 3 { 1.0 } else { ink[i] * ink[3] + g[i] * (1.0 - ink[3]) })
        }
        let ratio = crate::widgets::contrast;
        for src in [[1.0, 1.0, 1.0], [0.2, 1.0, 0.2], [1.0, 0.9, 0.2], [0.4, 0.6, 1.0]] {
            let g = ground_target([src; 4])[0];
            let heading = ratio(over(theme::TEXT_HEADING, g), g);
            let text = ratio(over(theme::SHIELD_HERO_TEXT, g), g);
            assert!(heading >= 4.5, "{src:?}: a heading at {heading:.2}:1");
            assert!(text >= 3.0, "{src:?}: the summary at {text:.2}:1");
        }
    }

    /// A new subject fades in over the old one; the same subject again changes nothing; a subject
    /// with no colours holds the ground, and the first keyed subject is jumped to.
    #[test]
    fn a_subject_change_cross_fades_and_a_repeat_is_inert() {
        let mut g = Ground::new();
        assert_eq!(g.target(), theme::SHIELD_GROUND_NEUTRAL, "the page opens on the neutral diagonal");
        let red = [[0.6, 0.1, 0.1]; 4];
        g.subject(Some(red), Some((0, "/a")));
        g.update(1.0 / 60.0);
        let keyed = ground_target(red);
        assert!((g.sample(0.0, 0.0)[0] - keyed[0][0]).abs() < 1e-3, "the first subject is jumped to");
        g.art_a.jump(1.0);
        g.subject(Some(red), Some((0, "/a")));
        assert_eq!(g.art_a.pos, 1.0, "the same backdrop again changes nothing");
        g.subject(None, Some((0, "/b")));
        assert_eq!(g.target(), keyed, "a subject with no colours holds the ground");
        assert_eq!(g.art(), (Some("/b"), Some("/a")), "the old backdrop fades out over the new");
        assert_eq!((g.prev_a.pos, g.art_a.pos), (1.0, 0.0));
        g.subject(None, None);
        assert_eq!(g.art().0, None);
    }

    /// The ground animates (the ui module guide's rule for anything that animates): a colour change
    /// reports motion while it dissolves, and a settled ground reports none.
    #[test]
    fn the_ground_reports_while_it_dissolves_and_goes_quiet_at_rest() {
        let _guard = plx_base::testlock::serial();
        let mut g = Ground::new();
        g.subject(Some([[0.6, 0.1, 0.1]; 4]), None);
        for _ in 0..600 { g.update(1.0 / 60.0); }
        let (_, moving) = plx_machine::motion::report::scoped_motion(|| g.update(1.0 / 60.0));
        assert!(!moving, "a settled ground asks for nothing");
        g.subject(Some([[0.1, 0.1, 0.6]; 4]), None);
        let (_, moving) = plx_machine::motion::report::scoped_motion(|| g.update(1.0 / 60.0));
        assert!(moving, "a new subject's colours dissolve in");
        for _ in 0..900 { g.update(1.0 / 60.0); }
        let (_, moving) = plx_machine::motion::report::scoped_motion(|| g.update(1.0 / 60.0));
        assert!(!moving, "and the ground goes quiet once it lands");
    }
}
