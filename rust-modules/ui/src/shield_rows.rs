//! **The Shield layout's poster rows**: where the rows sit, the fixed slot their focus rests in, and
//! the ring card they are drawn with. Geometry and paint only. The page decides when the Shield
//! layout is on and which row holds focus; this module reads no setting.
//!
//! Every number is measured off the Plex app on Android TV at 1920x1080, the same logical space this
//! app draws in, so they transfer 1:1 and are pinned by this module's tests rather than derived from
//! the Standard layout's tokens.
//!
//! - **A fixed slot.** The focused row's heading box is always at [`HEADING_Y`] and its cards at
//!   [`ROW_CARD_Y`]; the other rows sit [`ROW_PITCH`] apart around it, and a row that slides up past
//!   the slot fades out ([`row_alpha`]) before it is cut under the header ([`ROWS_CLIP_TOP`]). Inside
//!   a row the focused card always rests in the first slot at [`CONTENT_X`]
//!   ([`RowScroll::FixedLeft`](crate::card_row::RowScroll::FixedLeft)), and the row slides under it.
//! - **The ring card** ([`draw_card`], [`Treatment::Ring`](crate::card_row::Treatment::Ring)): flat
//!   artwork at radius [`CARD_RADIUS`]; the focused card scales by [`FOCUS_SCALE`] and wears a
//!   [`RING_W`] white ring [`RING_GAP`] off it; progress is an inset bar ([`progress_track`]); a
//!   finished item wears a dark plate with a check ([`badge_rect`]). No shadow, glow or label.
//! - **The headings** are the shared shelf heading (`cards::draw_heading`, a linked heading for a
//!   collection's shelf) set in the measured box ([`heading_box`]); they never rise.

use crate::card_row::{LabelStart, RowScroll, RowStyle, Treatment};
use crate::consts::{K_SCALE, K_SCROLL, MARGIN_X, SCR_H, SCR_W};
use crate::widgets::{Art, ArtImage};
use crate::{theme, Painter, Rect};
use plx_machine::machine::Measure;

// ---- the content column -------------------------------------------------------------------------

/// The content's left edge: the rail owns 0..128, and the measured rows start at 127.
pub const CONTENT_X: f32 = 127.0;
/// The content's right edge: the Standard 96 margin.
pub const CONTENT_RIGHT: f32 = SCR_W - MARGIN_X;

// ---- the poster rows ----------------------------------------------------------------------------

pub const CARD_W: f32 = 240.0;
pub const CARD_H: f32 = 360.0;
pub const CARD_GAP: f32 = 32.0;
/// One step along a row: x = 127, 399, 671, ...
pub const CARD_PITCH: f32 = CARD_W + CARD_GAP;
pub const CARD_RADIUS: f32 = 12.0;
/// The focused poster's pop: 240x360 to about 250x375.
pub const FOCUS_SCALE: f32 = 250.0 / CARD_W;
/// The focused row's heading box (48 tall) and its cards' top: fixed, whatever row has focus.
pub const HEADING_Y: f32 = 504.0;
pub const HEADING_H: f32 = 48.0;
pub const ROW_CARD_Y: f32 = 568.0;
/// Heading box top to the row's card top.
pub const HEADING_DY: f32 = ROW_CARD_Y - HEADING_Y;
/// Row to row: the next row's heading at 976, its cards at 1040, cut by the screen's bottom.
pub const ROW_PITCH: f32 = 472.0;
/// Rows are cut here as they slide up under the header (its last line ends above it).
pub const ROWS_CLIP_TOP: f32 = 480.0;
/// The ring: 4px solid, standing 2px off the scaled card, so its outer edge is 6px out.
pub const RING_W: f32 = 4.0;
pub const RING_GAP: f32 = 2.0;
/// The progress bar: a track inset 12 from the card's sides, 8 tall, its bottom 12 above the card's;
/// the fill 4 tall, 2 inside it. All on the RESTING card, scaled with the pop.
pub const PROGRESS_INSET_X: f32 = 12.0;
pub const PROGRESS_H: f32 = 8.0;
pub const PROGRESS_BOTTOM: f32 = 12.0;
pub const PROGRESS_FILL_INSET: f32 = 2.0;
/// The watched plate at the card's top-right corner, its inner corner rounded, and its check.
pub const BADGE: f32 = 40.0;
pub const BADGE_INNER_RADIUS: f32 = 8.0;
pub const BADGE_GLYPH: f32 = 20.0;

/// **The Shield layout's poster row**: 240x360 posters on a 272 pitch from x 127, radius 12, popped
/// to about 250x375 in the first slot with the row sliding under it, and the flat ring treatment.
/// The motion constants are Standard's: the captures are stills and say nothing about timing.
pub const POSTER: RowStyle = RowStyle {
    w: CARD_W,
    h: CARD_H,
    gap: CARD_GAP,
    margin_x: CONTENT_X,
    radius: CARD_RADIUS,
    focus_scale: FOCUS_SCALE,
    k_scale: K_SCALE,
    k_scroll: K_SCROLL,
    circular: false,
    right_reserve: 0.0,
    label_start: LabelStart::Centre,
    rim: None,
    seat_grows: false,
    label_drop: None,
    scroll: RowScroll::FixedLeft,
    treatment: Treatment::Ring,
    heading_rise: 0.0,
    under_tile: 0.0,
    fit: crate::art_fit::ArtFit::Cover,
};

/// Where the cards of a row `offset` rows from the focused one sit (`offset` is fractional while the
/// rows glide: `row - focused_row`).
pub fn row_card_top(offset: f32) -> f32 {
    ROW_CARD_Y + offset * ROW_PITCH
}

/// A row's heading box over cards whose top is at `card_top`.
pub fn heading_box(card_top: f32) -> Rect {
    Rect::new(CONTENT_X, card_top - HEADING_DY, CONTENT_RIGHT - CONTENT_X, HEADING_H)
}

/// The cap top of a row heading's title over cards whose top is at `card_top`: its cap band centred
/// in the heading box. The `y` the shared shelf heading and a linked heading both take, so the plain
/// and the linked heading set their titles on one line.
pub fn heading_cap_top(card_top: f32, measure: &dyn Measure) -> f32 {
    let bx = heading_box(card_top);
    bx.y + (bx.h - measure.cap_h(theme::size::HEADLINE)) * 0.5
}

/// How much of a row `offset` rows from the focused one is drawn: the focused row and every row below
/// it whole, a row above fading out over the first 0.4 of a pitch it slides, so the header is never
/// overlaid by the row that just left the slot.
pub fn row_alpha(offset: f32) -> f32 {
    if offset >= 0.0 {
        1.0
    } else {
        (1.0 + offset * 2.5).clamp(0.0, 1.0)
    }
}

/// Is a row whose cards' top is at `top` on screen below the header's cut (its heading included)?
pub fn row_visible_at(top: f32) -> bool {
    top - HEADING_DY < SCR_H && top + CARD_H > ROWS_CLIP_TOP
}

/// The rows' clip: everything under the header.
pub fn rows_clip() -> Rect {
    Rect::new(0.0, ROWS_CLIP_TOP, SCR_W, SCR_H - ROWS_CLIP_TOP)
}

/// The ring around a (scaled) card: 6px out.
pub fn ring_rect(card: Rect) -> Rect {
    card.inset(-(RING_GAP + RING_W))
}

/// The ring's outer radius over a card of radius `card_radius`.
pub fn ring_radius(card_radius: f32) -> f32 {
    card_radius + RING_GAP + RING_W
}

/// The progress track inside a card drawn at `card` (`s` is the pop it was scaled by).
pub fn progress_track(card: Rect, s: f32) -> Rect {
    Rect::new(
        card.x + PROGRESS_INSET_X * s,
        card.y + card.h - (PROGRESS_BOTTOM + PROGRESS_H) * s,
        card.w - 2.0 * PROGRESS_INSET_X * s,
        PROGRESS_H * s,
    )
}

/// The played part of `track` at `frac`.
pub fn progress_fill(track: Rect, frac: f32, s: f32) -> Rect {
    let inner = track.inset(PROGRESS_FILL_INSET * s);
    Rect::new(inner.x, inner.y, inner.w * frac.clamp(0.0, 1.0), inner.h)
}

/// The watched plate on a card drawn at `card`, scaled with it.
pub fn badge_rect(card: Rect, s: f32) -> Rect {
    let b = BADGE * s;
    Rect::new(card.x + card.w - b, card.y, b, b)
}

/// The top of the focused card's ring: the rows' clip and the row's own heading must both end above
/// it (the tests hold them to it).
pub fn focused_ring_top() -> f32 {
    ROW_CARD_Y - (CARD_H * (FOCUS_SCALE - 1.0)) * 0.5 - RING_GAP - RING_W
}

/// **One card of a ring row**, at its drawn (popped and pressed) rect `rect`, scale `s`: the flat
/// face with its watched plate (`widgets::card_flat`), the progress bar when `resume` has one, and
/// the ring when the card is the focused one. `card_row`'s tile painters come here for a
/// [`Treatment::Ring`] style; `led` is the art an early resolve already answered.
#[allow(clippy::too_many_arguments)]
pub fn draw_card(p: Painter, art: Art, rect: Rect, s: f32, sty: &RowStyle, resume: Option<f32>, focused: bool,
    led: Option<ArtImage>) {
    let rad = sty.tile_radius(rect, s);
    crate::widgets::card_flat(p, rect, art, rad, s, led);
    if let Some(frac) = resume {
        let track = progress_track(rect, s);
        p.rect(track, track.h * 0.5, theme::SHIELD_PROGRESS_TRACK, theme::SHIELD_PROGRESS_TRACK, 0.0);
        let fill = progress_fill(track, frac, s);
        if fill.w >= 1.0 {
            p.rect(fill, fill.h * 0.5, theme::SHIELD_PROGRESS_FILL, theme::SHIELD_PROGRESS_FILL, 0.0);
        }
    }
    if focused {
        p.rring(ring_rect(rect), ring_radius(rad), RING_W, theme::SHIELD_RING);
    }
}

/// The watched plate: a dark square in the card's top-right corner, its outer corner following the
/// card's radius `rad`, with a white check (`widgets::card_flat` draws it for a finished poster).
pub fn draw_watched(p: Painter, card: Rect, rad: f32, s: f32) {
    let b = badge_rect(card, s);
    p.rrect(b, BADGE_INNER_RADIUS * s, rad, theme::SHIELD_BADGE_FILL);
    // quantized to 4px so the pop reuses a handful of cached masks (the Standard tick's discipline)
    let d = ((BADGE_GLYPH * s) / 4.0).round() * 4.0;
    crate::icons::draw(p, crate::icons::Icon::Check, Rect::new(b.cx() - d * 0.5, b.cy() - d * 0.5, d, d),
        theme::SHIELD_BADGE_INK);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card_row::{fixed_left_scroll, heading_clearance, tile_rect, CardRow};

    /// The measured rows: heading 504, cards 568..928, row pitch 472 so the next heading is at 976;
    /// 240x360 posters on a 272 pitch from x 127; the seventh partly visible.
    #[test]
    fn the_rows_sit_where_they_were_measured() {
        assert_eq!((HEADING_Y, ROW_CARD_Y, ROW_CARD_Y + CARD_H), (504.0, 568.0, 928.0));
        assert_eq!(row_card_top(1.0) - HEADING_DY, 976.0);
        assert_eq!(row_card_top(1.0), 1040.0);
        assert_eq!(heading_box(ROW_CARD_Y), Rect::new(127.0, 504.0, 1697.0, 48.0));
        let sty = POSTER;
        assert_eq!((sty.w, sty.h, sty.gap, sty.margin_x, sty.radius), (240.0, 360.0, 32.0, 127.0, 12.0));
        let xs: Vec<f32> = (0..7).map(|i| tile_rect(i, sty.margin_x, CARD_PITCH, 0.0, 0.0, (sty.w, sty.h)).x).collect();
        assert_eq!(xs, [127.0, 399.0, 671.0, 943.0, 1215.0, 1487.0, 1759.0]);
        assert!(xs[6] < SCR_W && xs[6] + CARD_W > SCR_W, "the seventh card bleeds off the right edge");
        assert_eq!((sty.scroll, sty.treatment), (RowScroll::FixedLeft, Treatment::Ring));
        assert!(row_card_top(1.0) < SCR_H && row_card_top(1.0) + 40.0 <= SCR_H, "the next row peeks 40px");
    }

    /// The focus: about 250x375 about the centre, a 4px ring 2px off it, the measured ring rect
    /// `[116..377] x [555..940]` within a pixel and its outer radius about 18.
    #[test]
    fn the_focused_card_pops_inside_the_measured_ring() {
        let rest = Rect::new(CONTENT_X, ROW_CARD_Y, CARD_W, CARD_H);
        let popped = rest.scaled(FOCUS_SCALE);
        assert!((popped.w - 250.0).abs() < 1e-3 && (popped.h - 375.0).abs() < 1e-3);
        assert_eq!(popped.cy(), rest.cy(), "the pop keeps the centre");
        let ring = ring_rect(popped);
        for (got, want) in [(ring.x, 116.0), (ring.x + ring.w, 377.0), (ring.y, 555.0), (ring.y + ring.h, 940.0)] {
            assert!((got - want).abs() <= 1.5, "ring edge {got} vs measured {want}");
        }
        let r = ring_radius(CARD_RADIUS * FOCUS_SCALE);
        assert!((18.0..=20.0).contains(&r), "outer radius {r}");
        assert!(focused_ring_top() > HEADING_Y + HEADING_H, "the ring clears its own heading");
        assert!(focused_ring_top() > ROWS_CLIP_TOP);
    }

    /// The marks: the track 12 in from each side and 8 tall, its bottom 12 above the card's (y 908..916
    /// on a card ending at 928), the fill 2 inside it; the plate 40x40 at x + 200.
    #[test]
    fn progress_and_the_watched_plate_follow_the_measured_insets() {
        let card = Rect::new(CONTENT_X, ROW_CARD_Y, CARD_W, CARD_H);
        let track = progress_track(card, 1.0);
        assert_eq!(track, Rect::new(139.0, 908.0, 216.0, 8.0));
        assert_eq!(progress_fill(track, 0.5, 1.0), Rect::new(141.0, 910.0, 106.0, 4.0));
        assert_eq!(progress_fill(track, 2.0, 1.0).w, 212.0, "a fraction past the end fills, never overflows");
        assert_eq!(badge_rect(card, 1.0), Rect::new(card.x + 200.0, card.y, 40.0, 40.0));
        let popped = card.scaled(FOCUS_SCALE);
        let b = badge_rect(popped, FOCUS_SCALE);
        assert!((b.x + b.w - (popped.x + popped.w)).abs() < 1e-3 && b.y == popped.y, "the plate rides the pop");
    }

    /// A FixedLeft row brings every cell to the first slot, the last one included, and never past;
    /// a ring row's heading never rises.
    #[test]
    fn a_fixed_left_row_rests_its_focus_in_the_first_slot() {
        let sty = POSTER;
        assert_eq!(fixed_left_scroll(0, 10, &sty), 0.0);
        assert_eq!(fixed_left_scroll(2, 10, &sty), 544.0);
        assert_eq!(fixed_left_scroll(9, 10, &sty), 9.0 * 272.0, "the last card comes to the slot too");
        assert_eq!(fixed_left_scroll(12, 10, &sty), 9.0 * 272.0);
        assert_eq!(sty.max_scroll(10), 9.0 * 272.0);
        assert_eq!(sty.max_scroll(0), 0.0);
        assert_eq!(heading_clearance(Some(0), &sty, 0.0), 0.0, "a ring row's heading never rises");
        let mut row = CardRow::new();
        for _ in 0..240 {
            row.update(10, Some(3), &sty, 1.0 / 60.0);
        }
        assert!((row.scroll_x() - 3.0 * 272.0).abs() < 0.01, "the row slid under the slot: {}", row.scroll_x());
        assert!(row.settle_lag(10, 3, &sty).abs() < 0.01);
    }

    /// The Standard presets did not move: the same scroll rule and the same treatment.
    #[test]
    fn the_standard_presets_keep_their_reveal_and_glow() {
        for sty in [RowStyle::HOME, RowStyle::EPISODE, RowStyle::CAST, RowStyle::PROFILES] {
            assert_eq!((sty.scroll, sty.treatment), (RowScroll::Reveal, Treatment::Glow));
        }
        let vw = SCR_W - 2.0 * RowStyle::HOME.margin_x;
        let pitch = RowStyle::HOME.w + RowStyle::HOME.gap;
        assert_eq!(RowStyle::HOME.max_scroll(10), 10.0 * pitch - RowStyle::HOME.gap - vw);
    }

    /// Rows above the slot are gone before they reach the header; the slot and below are whole, and a
    /// row is on screen while any of it is below the cut.
    #[test]
    fn a_row_leaving_the_slot_fades_before_it_reaches_the_header() {
        assert_eq!(row_alpha(0.0), 1.0);
        assert_eq!(row_alpha(3.0), 1.0);
        assert!(row_alpha(-0.2) > 0.0 && row_alpha(-0.2) < 1.0);
        assert_eq!(row_alpha(-0.4), 0.0);
        assert!(row_visible_at(ROW_CARD_Y) && row_visible_at(row_card_top(1.0)));
        assert!(!row_visible_at(row_card_top(2.0)), "two rows down is off the bottom");
        assert!(!row_visible_at(row_card_top(-1.0)), "the row above is under the header's cut");
    }
}
