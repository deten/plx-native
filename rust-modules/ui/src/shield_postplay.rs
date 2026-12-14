//! **The Shield layout's post-play page** (`layout.post_play`, the built-in Shield HUD's): what the Plex app on
//! Android TV shows when an episode with a successor ends. Geometry and paint over plain values the player fills;
//! what a key does on it is the player's (`screens::player::post_play`).
//!
//! A dark ground from a near-black top to a navy foot; *Just Played* with the ended episode's still and a replay
//! glyph; *Up Next* with its countdown in the heading, the next still and a play glyph; the next episode's title,
//! address and summary beside them; and *On Deck* below, a row of wide stills captioned like a grid's. The focused
//! card pops a little inside the layout's white ring. Every number is measured off the reference at 1920x1080, this
//! app's logical space.

use std::os::raw::c_int;

use crate::card_row::TileLabel;
use crate::consts::SCR_W;
use crate::icons::{self, Icon};
use crate::text_view::TextView;
use crate::widgets::Art;
use crate::{theme, Painter, Rect};
use plx_machine::machine::Measure;

/// The page's left edge, its headings (bold, their cap band centred at 89) and the two leading cards: 376x212 stills
/// at y 128, Just Played at 64 and Up Next at 472.
pub const X: f32 = 64.0;
pub const HEADING_SIZE: c_int = theme::size::HEADLINE;
pub const HEADING_CY: f32 = 89.0;
pub const CARD_W: f32 = 376.0;
pub const CARD_H: f32 = 212.0;
pub const CARD_Y: f32 = 128.0;
pub const NEXT_X: f32 = 472.0;
/// A focused card's pop (the Up Next still about 391 wide inside its ring).
pub const FOCUS_SCALE: f32 = 1.04;
pub const CARD_RADIUS: f32 = 12.0;
/// The glyph disc over a leading card's still.
pub const DISC: f32 = 64.0;
pub const DISC_GLYPH: f32 = 32.0;
/// The next episode's block beside the cards: its title (bold, centred at 138), its address (199) and its summary
/// (three lines at most on a 32 line) from x 872 to the right margin.
pub const INFO_X: f32 = 872.0;
pub const RIGHT: f32 = SCR_W - 72.0;
pub const INFO_W: f32 = RIGHT - INFO_X;
pub const INFO_TITLE_CY: f32 = 138.0;
pub const INFO_ADDRESS_CY: f32 = 199.0;
pub const SUMMARY_Y: f32 = 236.0;
pub const SUMMARY_SIZE: c_int = theme::size::LABEL;
pub const SUMMARY_LINE: f32 = 32.0;
pub const SUMMARY_LINES: usize = 3;
/// *On Deck*: its heading centred at 452 and 512x288 stills from y 492, 32 apart.
pub const DECK_HEADING_CY: f32 = 452.0;
pub const DECK_Y: f32 = 492.0;
pub const DECK_W: f32 = 512.0;
pub const DECK_H: f32 = 288.0;
pub const DECK_GAP: f32 = 32.0;
/// The furthest right a focused deck card may stand before the row slides.
pub const DECK_RIGHT: f32 = SCR_W - X;

/// Which card of the page holds focus.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PostFocus {
    JustPlayed,
    #[default]
    UpNext,
    Deck(usize),
}

/// One card: its still (a path on server `sid`) and its two caption lines.
#[derive(Clone, Copy, Debug)]
pub struct Card<'a> {
    pub sid: u16,
    pub thumb: &'a str,
    pub title: &'a str,
    pub caption: &'a str,
}

/// Everything [`draw`] draws from.
pub struct PostPlay<'a> {
    pub just_played_heading: &'a str,
    /// "Up Next", with the countdown's seconds after it while it runs.
    pub up_next_heading: &'a str,
    pub deck_heading: &'a str,
    pub just_played: Card<'a>,
    pub up_next: Card<'a>,
    pub next_title: &'a str,
    pub next_address: &'a str,
    pub next_summary: &'a str,
    pub deck: &'a [Card<'a>],
    pub deck_scroll: f32,
    pub focus: PostFocus,
}

/// The Just Played card's resting rect.
pub fn just_played_rect() -> Rect {
    Rect::new(X, CARD_Y, CARD_W, CARD_H)
}

/// The Up Next card's resting rect.
pub fn up_next_rect() -> Rect {
    Rect::new(NEXT_X, CARD_Y, CARD_W, CARD_H)
}

/// Deck card `i`'s resting rect, the row slid left by `scroll`.
pub fn deck_rect(i: usize, scroll: f32) -> Rect {
    Rect::new(X + i as f32 * (DECK_W + DECK_GAP) - scroll, DECK_Y, DECK_W, DECK_H)
}

/// The row's scroll that keeps deck card `i` inside [`X`]..[`DECK_RIGHT`], moving it as little as possible from
/// `current`.
pub fn deck_scroll_for(i: usize, current: f32) -> f32 {
    let r = deck_rect(i, 0.0);
    let mut s = current.max(0.0);
    if r.x + r.w - s > DECK_RIGHT {
        s = r.x + r.w - DECK_RIGHT;
    }
    if r.x - s < X {
        s = r.x - X;
    }
    s.max(0.0)
}

/// A card's DRAWN rect: its resting rect `r`, popped about its centre while focused.
pub fn drawn(r: Rect, focused: bool) -> Rect {
    let s = if focused { FOCUS_SCALE } else { 1.0 };
    Rect::new(r.cx() - r.w * s * 0.5, r.cy() - r.h * s * 0.5, r.w * s, r.h * s)
}

/// A card at resting rect `r`, popped and ringed while focused, captioned under it as a grid card is.
fn draw_card(p: Painter, r: Rect, card: &Card<'_>, res: (c_int, c_int), focused: bool, measure: &dyn Measure) {
    let s = if focused { FOCUS_SCALE } else { 1.0 };
    let d = drawn(r, focused);
    let rad = CARD_RADIUS * s;
    crate::widgets::card_flat(p, d, Art::Thumb { sid: card.sid, key: card.thumb, res }, rad, s, None);
    if focused {
        p.rring(crate::shield_rows::ring_rect(d), crate::shield_rows::ring_radius(rad), crate::shield_rows::RING_W, theme::SHIELD_RING);
    }
    let label = TileLabel::titled(card.title, card.caption);
    crate::shield_browse::draw_caption(p, d, s, &label, focused, measure);
}

/// The glyph disc over a leading card.
fn draw_disc(p: Painter, r: Rect, glyph: Icon) {
    let d = Rect::new(r.cx() - DISC * 0.5, r.cy() - DISC * 0.5, DISC, DISC);
    p.rect(d, DISC * 0.5, theme::SHIELD_POSTPLAY_GLYPH_DISC, theme::SHIELD_POSTPLAY_GLYPH_DISC, 0.0);
    let g = Rect::new(r.cx() - DISC_GLYPH * 0.5, r.cy() - DISC_GLYPH * 0.5, DISC_GLYPH, DISC_GLYPH);
    icons::draw(p, glyph, g, theme::SHIELD_POSTPLAY_HEADING);
}

/// A heading's one line at `cy` from `x`, cut to `w`.
fn draw_heading(p: Painter, text: &str, x: f32, cy: f32, w: f32, measure: &dyn Measure) {
    if text.is_empty() {
        return;
    }
    let line = measure.fit_line(text, w, HEADING_SIZE, true);
    let ty = plx_gfx::text::text_vcenter_y(HEADING_SIZE, 1, cy);
    p.text(line.as_ptr(), x, ty, HEADING_SIZE, theme::SHIELD_POSTPLAY_HEADING, 0, 1);
}

/// **The post-play page**, opaque over the whole screen.
pub fn draw(p: Painter, pp: &PostPlay<'_>, measure: &dyn Measure) {
    let ground = theme::SHIELD_POSTPLAY_GROUND.map(|c| [c[0], c[1], c[2]]);
    p.ambient(Rect::FULL, 1.0, ground, true);
    draw_heading(p, pp.just_played_heading, X, HEADING_CY, NEXT_X - X - 16.0, measure);
    draw_heading(p, pp.up_next_heading, NEXT_X, HEADING_CY, INFO_X - NEXT_X, measure);
    let still = (480, 270);
    let jp = just_played_rect();
    draw_card(p, jp, &pp.just_played, still, pp.focus == PostFocus::JustPlayed, measure);
    draw_disc(p, jp, Icon::Restart);
    let un = up_next_rect();
    draw_card(p, un, &pp.up_next, still, pp.focus == PostFocus::UpNext, measure);
    draw_disc(p, un, Icon::Play);
    draw_heading(p, pp.next_title, INFO_X, INFO_TITLE_CY, INFO_W, measure);
    draw_heading(p, pp.next_address, INFO_X, INFO_ADDRESS_CY, INFO_W, measure);
    if !pp.next_summary.is_empty() {
        TextView::new(pp.next_summary, SUMMARY_SIZE, theme::SHIELD_HERO_TEXT)
            .with_measure(measure)
            .leading(SUMMARY_LINE)
            .max_lines(SUMMARY_LINES)
            .draw(p, Rect::new(INFO_X, SUMMARY_Y, INFO_W, 0.0));
    }
    if pp.deck.is_empty() {
        return;
    }
    draw_heading(p, pp.deck_heading, X, DECK_HEADING_CY, INFO_W, measure);
    for (i, card) in pp.deck.iter().enumerate() {
        let r = deck_rect(i, pp.deck_scroll);
        if r.x > SCR_W || r.x + r.w < 0.0 {
            continue;
        }
        draw_card(p, r, card, (DECK_W as c_int, DECK_H as c_int), pp.focus == PostFocus::Deck(i), measure);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Just Played at 64,128 and Up Next at 472,128, 376x212 each; On Deck's 512x288 stills from 64,492 on a 544
    /// pitch, the row sliding only as far as a focused card needs to stay inside the margins.
    #[test]
    fn the_page_stands_where_it_was_measured() {
        assert_eq!(just_played_rect(), Rect::new(64.0, 128.0, 376.0, 212.0));
        assert_eq!(up_next_rect(), Rect::new(472.0, 128.0, 376.0, 212.0));
        assert_eq!(deck_rect(0, 0.0), Rect::new(64.0, 492.0, 512.0, 288.0));
        assert_eq!(deck_rect(1, 0.0).x, 608.0);
        assert_eq!(deck_rect(2, 0.0).x, 1152.0);
        assert_eq!(deck_scroll_for(2, 0.0), 0.0, "the third card ends at 1664, inside the margin");
        let s = deck_scroll_for(3, 0.0);
        assert_eq!(deck_rect(3, s).x + DECK_W, DECK_RIGHT);
        assert_eq!(deck_scroll_for(0, s), 0.0, "back to the first card, the row returns");
        let d = drawn(up_next_rect(), true);
        assert!((d.w - 391.04).abs() < 0.01 && (d.cx() - up_next_rect().cx()).abs() < 0.01, "the focused card pops about its centre");
    }
}
