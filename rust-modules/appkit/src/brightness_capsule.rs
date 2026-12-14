//! **The player's Brightness slider**: the on-video control the Brightness row hands off to (the
//! Settings panel's and the More menu's, `more_menu::Action::Brightness`,
//! `screens::player::overlay::OverlayKind::Brightness`). It nudges the television's own picture
//! brightness for the title playing, in steps of one from [`LEVELS`]' darkest to its brightest with
//! Normal in the middle: LEFT is darker, RIGHT is brighter, each step applied as it is taken, and OK
//! or BACK closes it. The app runs the change and remembers it for the profile (`app::brightness`).
//!
//! Pure over plain values, like the Subtitle Timing capsule it stands where
//! (`appkit::timing_capsule`): the step, the limit shake and the read-out are host-tested without a
//! playback. The overlay screen owns the key's cadence gate and asks [`BrightnessCapsule::key`] only
//! for an admitted press.
use plx_machine::machine::Edge;
use plx_ui::consts::Key;
use plx_ui::icons::{self, Icon};
use plx_ui::label::{HAlign, Label};
use plx_ui::{theme, Painter, Rect, Spring};
use std::ffi::CString;

/// The levels a title can take, Normal (0) in the middle: the remembered value's own range.
pub use plx_plex::plex::session::prefs::BRIGHTNESS_LEVELS as LEVELS;

/// **What the player's Brightness row shows**, as the app publishes it each frame
/// (`ScreenInputs::brightness`): no row where the platform has no picture service or no film plays,
/// the row reading the title's level, or the row drawn dim with the reason when the television
/// refused a change (or a change failed) this run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Offer {
    #[default]
    Hidden,
    Available { level: i8 },
    Unavailable,
}

/// **A level as the row and the slider read it**: Normal at 0, else the signed step count ("+2",
/// "-1"), with an ASCII hyphen-minus, which the UI font is sure to carry.
pub fn level_readout(level: i8) -> String {
    if level == 0 {
        plx_os::i18n::msg::widgets_brightness_normal().to_string()
    } else {
        format!("{level:+}")
    }
}

/// The slider's heading with its read-out ("Brightness · +2").
fn caption(level: i8) -> String {
    format!("{} \u{b7} {}", plx_os::i18n::msg::widgets_brightness_title(), level_readout(level))
}

/// What a key did, for the overlay to act on: [`Step`](SliderOut::Step) asks the app for the new
/// level, [`Close`](SliderOut::Close) dismisses, and [`Bump`](SliderOut::Bump) is the limit shake
/// alone (the level did not move).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SliderOut {
    Step(i8),
    Close,
    Bump,
}

/// The shake at a limit: the Timing capsule's spring and kick.
const SHAKE_K: f32 = 900.0;
const SHAKE_ZETA: f32 = 0.22;
const SHAKE_KICK: f32 = 900.0;

/// The capsule's height: the heading, the tick rail, the two end words.
pub const CAPSULE_H: f32 = 140.0;
/// The width of the centred block the heading, the rail and the end words stand in.
/// `the_slider_text_fits_in_every_language` measures every shipped language against it.
pub const BLOCK_W: f32 = 560.0;
const PAD_X: f32 = 26.0;
const GAP: f32 = 22.0;
const CHEVRON_SZ: f32 = 30.0;
/// The rail's inset from the block's ends, so the end ticks' knob stays inside the block.
const RAIL_INSET: f32 = 24.0;
const KNOB: f32 = 24.0;

/// The slider's whole state.
pub struct BrightnessCapsule {
    level: i8,
    shake: Spring,
    caption: CString,
    darker: CString,
    brighter: CString,
}

impl BrightnessCapsule {
    pub fn new(level: i8) -> Self {
        let text = |s: &str| CString::new(s).unwrap_or_default();
        let mut c = Self {
            level: 0,
            shake: Spring::at(0.0),
            caption: CString::default(),
            darker: text(plx_os::i18n::msg::widgets_brightness_darker()),
            brighter: text(plx_os::i18n::msg::widgets_brightness_brighter()),
        };
        c.set_level(level.clamp(*LEVELS.start(), *LEVELS.end()));
        c
    }

    /// The one writer of `level`, so the heading never reads a stale value.
    fn set_level(&mut self, level: i8) {
        self.level = level;
        self.caption = CString::new(caption(level)).unwrap_or_default();
    }

    pub fn level(&self) -> i8 {
        self.level
    }

    /// One admitted key: `Down` for a fresh press, or a `Repeat` the overlay's gate already paced.
    pub fn key(&mut self, k: Key, edge: Edge) -> Option<SliderOut> {
        match k {
            Key::Left { .. } | Key::Right { .. } if edge != Edge::Up => {
                let dir: i8 = if matches!(k, Key::Left { .. }) { -1 } else { 1 };
                let next = self.level.saturating_add(dir);
                if !LEVELS.contains(&next) {
                    self.shake.vel = f32::from(dir) * SHAKE_KICK;
                    return Some(SliderOut::Bump);
                }
                self.set_level(next);
                Some(SliderOut::Step(next))
            }
            Key::Ok | Key::Back if edge == Edge::Down => Some(SliderOut::Close),
            _ => None,
        }
    }

    /// Advance the limit shake one frame.
    pub fn update(&mut self, dt: f32) {
        self.shake.step_zeta(0.0, SHAKE_K, SHAKE_ZETA, dt);
    }

    #[cfg(any(test, feature = "test-support"))]
    fn text(&self) -> &str {
        self.caption.to_str().unwrap_or_default()
    }

    fn geometry(cx: f32, bottom_y: f32) -> (Rect, f32, f32, f32) {
        let w = PAD_X * 2.0 + CHEVRON_SZ * 2.0 + GAP * 2.0 + BLOCK_W;
        let r = Rect::new(cx - w * 0.5, bottom_y - CAPSULE_H, w, CAPSULE_H);
        let left_x = r.x + PAD_X;
        let block_x = left_x + CHEVRON_SZ + GAP;
        let right_x = block_x + BLOCK_W + GAP;
        (r, left_x, block_x, right_x)
    }

    /// The x of the tick for `level` along the rail.
    fn tick_x(block_x: f32, level: i8) -> f32 {
        let (lo, hi) = (*LEVELS.start(), *LEVELS.end());
        let rail = BLOCK_W - RAIL_INSET * 2.0;
        block_x + RAIL_INSET + rail * f32::from(level - lo) / f32::from(hi - lo)
    }

    /// Paint the slider, its bottom edge at `bottom_y` (`player_hud::CAPSULE_BOTTOM_Y`), faded by
    /// the container's `appear` fraction.
    pub fn draw(&self, bottom_y: f32, appear: f32) {
        if appear <= 0.0 {
            return;
        }
        let p = Painter::root().alpha(appear);
        let cx = plx_ui::consts::SCR_W * 0.5 + self.shake.pos;
        let (r, left_x, block_x, right_x) = Self::geometry(cx, bottom_y);
        p.rect(r, 42.0, theme::PANEL_TOP, theme::PANEL_BOT, 0.0);
        Label::new(self.caption.as_ptr(), theme::size::TITLE, theme::TEXT_PRIMARY)
            .bold()
            .h(HAlign::Center)
            .draw(p, Rect::new(block_x, r.y + 12.0, BLOCK_W, 52.0));
        let rail_y = r.y + 84.0;
        let ink = |at_limit: bool| if at_limit { theme::INK_DISABLED } else { theme::TEXT_PRIMARY };
        let chevron_at = |x: f32| Rect::new(x, rail_y - CHEVRON_SZ * 0.5, CHEVRON_SZ, CHEVRON_SZ);
        icons::draw(p, Icon::ChevronLeft, chevron_at(left_x), ink(self.level <= *LEVELS.start()));
        icons::draw(p, Icon::Chevron, chevron_at(right_x), ink(self.level >= *LEVELS.end()));
        let (x0, x1) = (Self::tick_x(block_x, *LEVELS.start()), Self::tick_x(block_x, *LEVELS.end()));
        p.rrect(Rect::new(x0, rail_y - 2.0, x1 - x0, 4.0), 2.0, 2.0, theme::INK_DISABLED);
        for level in LEVELS {
            let tall = if level == 0 { 24.0 } else { 14.0 };
            let x = Self::tick_x(block_x, level);
            p.rrect(Rect::new(x - 2.0, rail_y - tall * 0.5, 4.0, tall), 2.0, 2.0, theme::TEXT_SECONDARY);
        }
        let kx = Self::tick_x(block_x, self.level);
        p.rrect(Rect::new(kx - KNOB * 0.5, rail_y - KNOB * 0.5, KNOB, KNOB), KNOB * 0.5, KNOB * 0.5, theme::TEXT_PRIMARY);
        let words_y = rail_y + 18.0;
        let half = BLOCK_W * 0.5;
        Label::new(self.darker.as_ptr(), theme::size::CAPTION, theme::TEXT_SECONDARY)
            .h(HAlign::Left)
            .draw(p, Rect::new(block_x, words_y, half, 30.0));
        Label::new(self.brighter.as_ptr(), theme::size::CAPTION, theme::TEXT_SECONDARY)
            .h(HAlign::Right)
            .draw(p, Rect::new(block_x + half, words_y, half, 30.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIGHT: Key = Key::Right { alt: false };
    const LEFT: Key = Key::Left { alt: false };

    #[test]
    fn right_is_brighter_and_left_is_darker_one_step_at_a_time() {
        let mut c = BrightnessCapsule::new(0);
        assert_eq!(c.key(RIGHT, Edge::Down), Some(SliderOut::Step(1)));
        assert_eq!(c.key(RIGHT, Edge::Repeat), Some(SliderOut::Step(2)));
        assert_eq!(c.key(LEFT, Edge::Down), Some(SliderOut::Step(1)));
        assert_eq!(c.key(LEFT, Edge::Down), Some(SliderOut::Step(0)));
        assert_eq!(c.key(LEFT, Edge::Down), Some(SliderOut::Step(-1)));
        assert_eq!(c.level(), -1);
    }

    #[test]
    fn the_ends_shake_and_hold_the_level() {
        let mut c = BrightnessCapsule::new(5);
        assert_eq!(c.key(RIGHT, Edge::Down), Some(SliderOut::Bump));
        assert_eq!(c.level(), 5);
        assert_ne!(c.shake.vel, 0.0);
        for _ in 0..600 {
            c.update(1.0 / 60.0);
        }
        assert!(c.shake.pos.abs() < 0.01);
        let mut c = BrightnessCapsule::new(-5);
        assert_eq!(c.key(LEFT, Edge::Repeat), Some(SliderOut::Bump));
        assert_eq!(c.level(), -5);
        // a level from outside the range opens at the nearest end
        assert_eq!(BrightnessCapsule::new(9).level(), 5);
        assert_eq!(BrightnessCapsule::new(-9).level(), -5);
    }

    #[test]
    fn ok_and_back_close_and_up_edges_and_other_keys_do_nothing() {
        let mut c = BrightnessCapsule::new(2);
        assert_eq!(c.key(Key::Ok, Edge::Down), Some(SliderOut::Close));
        assert_eq!(c.key(Key::Back, Edge::Down), Some(SliderOut::Close));
        assert_eq!(c.key(RIGHT, Edge::Up), None);
        assert_eq!(c.key(Key::Up, Edge::Down), None);
        assert_eq!(c.key(Key::Down, Edge::Down), None);
        assert_eq!(c.level(), 2);
    }

    #[test]
    fn the_read_out_is_normal_or_the_signed_step_count() {
        assert_eq!(level_readout(0), "Normal");
        assert_eq!(level_readout(2), "+2");
        assert_eq!(level_readout(-1), "-1");
        assert_eq!(BrightnessCapsule::new(0).text(), "Brightness \u{b7} Normal");
        assert_eq!(BrightnessCapsule::new(-3).text(), "Brightness \u{b7} -3");
    }

    #[test]
    fn the_ticks_span_the_rail_with_normal_in_the_middle() {
        let x = |l| BrightnessCapsule::tick_x(0.0, l);
        assert_eq!(x(-5), RAIL_INSET);
        assert_eq!(x(5), BLOCK_W - RAIL_INSET);
        assert_eq!(x(0), BLOCK_W * 0.5);
    }

    /// **The heading and the two end words fit in every shipped language**, at the widest read-out,
    /// measured with the device's whole-pixel advances in the faces `draw` uses.
    #[test]
    fn the_slider_text_fits_in_every_language() {
        use plx_base::fontcov::advances::ShippedMeasure;
        use plx_machine::machine::Measure;
        use plx_os::i18n::language_on_this_thread_for_test;
        use plx_ui::fit::HEADROOM;
        let mut out = Vec::new();
        for language in plx_os::i18n::SHIPPED {
            let _guard = language_on_this_thread_for_test(language);
            for level in [-5, 0, 5] {
                let t = caption(level);
                let w = ShippedMeasure.width_str(&t, theme::size::TITLE, true);
                if w > BLOCK_W * HEADROOM {
                    out.push(format!("{}: {t:?} is {w:.0}px in {BLOCK_W:.0}px", language.tag()));
                }
            }
            for word in [plx_os::i18n::msg::widgets_brightness_darker(), plx_os::i18n::msg::widgets_brightness_brighter()] {
                let w = ShippedMeasure.width_str(word, theme::size::CAPTION, false);
                if w > BLOCK_W * 0.5 * HEADROOM {
                    out.push(format!("{}: {word:?} is {w:.0}px in {:.0}px", language.tag(), BLOCK_W * 0.5));
                }
            }
        }
        assert!(out.is_empty(), "slider text the television would clip:\n  {}", out.join("\n  "));
    }
}
