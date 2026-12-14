//! **The Shield layout's Detail page**: the hero column a film's, a show's or a season's page wears
//! in the layout modelled on the Plex app on Android TV, and where the sections under it start.
//! Geometry and paint over plain values, reading no setting: which controls the row holds, what the
//! pill says and which chips stand at the right are the page's (`screens::detail`'s Shield dress).
//!
//! Every number is measured off the Plex app on Android TV at 1920x1080, this app's logical space.
//!
//! - **The column** ([`column`]): the header's logo box and facts row (`shield_header`), the review
//!   scores on a 40 line at y 340 when the item has any, a three-line summary on 32 lines (at 404
//!   under the scores, at the header's 352 without them), the credit line ("Directed by ...") 12
//!   under it, and the action row 24 under the last of those.
//! - **The action row** ([`ctl_rect`]): 64 tall from the content's left edge, the white pill its
//!   label plus [`PILL_LEAD`] and [`PILL_TRAIL`], every other control a 64 circle, 32 apart.
//!   While focus is elsewhere on the page the pill collapses to a circle ([`pill_w_at`]) and the
//!   circles close up behind it. Every control is a filled disc (white 10% at rest, white with
//!   black ink focused: [`draw_pill`], [`draw_disc`]).
//! - **The chips** ([`draw_chips`]): the media facts, 32-tall dark plates right-aligned on the row
//!   to [`CHIPS_RIGHT`], 20 apart, an audio or subtitle chip led by its glyph. Read-outs, never stops.
//! - **The sections** start [`SECTION_GAP`] under the row ([`content_top`]) and stand at the
//!   content's left edge, [`SECTION_DX`] right of the Standard margin. Cast & Crew is a row of 240
//!   circles on a 272 pitch ([`CAST`]) and the poster shelves are the layout's ringed posters
//!   ([`POSTER`]), each card captioned under it ([`CAPTION_REACH`]).
//! - **A show's tabs** ([`tab_track`], [`tab_scroll`]): *Show*, then a tab per season, in the
//!   Library's pills (`shield_browse`) at the top of the page, the track no wider than the summary's
//!   column, the pills scrolling inside it to keep focus in view.
//! - **The season view** ([`strip_rect`], [`strip_scroll`], [`draw_badge`]): the season's card and its
//!   episodes as a strip of 512x288 stills on a 544 pitch at y 570, the focused one held in the first
//!   slot until the strip's end reaches the right edge, each wearing its number plate (the season's
//!   name on its card) in the top-right corner; the action row 40 under the strip at 898 and the
//!   first section 16 under the row.

use std::ffi::CString;
use std::os::raw::c_int;

use crate::card_row::{RowScroll, RowStyle, TileLabel};
use crate::consts::MARGIN_X;
use crate::icons::{self, Icon};
use crate::label::{HAlign, Label};
use crate::shield_rows::CONTENT_X;
use crate::text_view::TextView;
use crate::{theme, Painter, Rect};
use plx_machine::machine::Measure;

/// How far right of the Standard margin the page's sections stand: they line up with the column.
pub const SECTION_DX: f32 = CONTENT_X - MARGIN_X;

/// The review scores' line under the facts row, when the item has scores.
pub const RATINGS_Y: f32 = 340.0;
pub const RATINGS_H: f32 = 40.0;
/// The summary: three 32 lines, 820 wide, at 404 under the scores (the header's 352 without them).
pub const SUMMARY_Y_RATED: f32 = 404.0;
pub const SUMMARY_LINES: usize = 3;
pub const SUMMARY_LINE: f32 = crate::shield_header::SUMMARY_LINE;
pub const SUMMARY_W: f32 = crate::shield_header::SUMMARY_W;
pub const SUMMARY_SIZE: c_int = crate::shield_header::SUMMARY_SIZE;
/// The credit line ("Directed by ..."): a 28 line 12 under the summary.
pub const CREDIT_GAP: f32 = 12.0;
pub const CREDIT_H: f32 = 28.0;
pub const CREDIT_SIZE: c_int = theme::size::CAPTION;
/// The air above the action row.
pub const ROW_GAP: f32 = 24.0;

/// The action row: 64 tall, its controls 32 apart, the pill's glyph and label inset on the left.
pub const ROW_H: f32 = 64.0;
pub const CTL_GAP: f32 = 32.0;
pub const PILL_LEAD: f32 = 60.0;
pub const PILL_TRAIL: f32 = 28.0;
/// The pill's label rung.
pub const PILL_SIZE: c_int = theme::size::LABEL;
/// A control's glyph: 32 in its 64 disc; the pill's sits 20 in from its left edge.
pub const GLYPH: f32 = 32.0;
pub const PILL_GLYPH_X: f32 = 20.0;

/// The chips: 32-tall plates 22 under the row's top, their label plus 8 a side (a glyph and 6 more
/// before an audio or subtitle label), 20 apart, the last ending at 1822.
pub const CHIP_DY: f32 = 22.0;
pub const CHIP_H: f32 = 32.0;
pub const CHIP_PAD: f32 = 8.0;
pub const CHIP_GLYPH: f32 = 24.0;
pub const CHIP_GLYPH_GAP: f32 = 6.0;
pub const CHIP_GAP: f32 = 20.0;
pub const CHIPS_RIGHT: f32 = 1822.0;
pub const CHIP_RADIUS: f32 = 6.0;
pub const CHIP_SIZE: c_int = theme::size::CAPTION;

/// **Cast & Crew**: 240 circles on a 272 pitch, the focused one grown to about 252 inside the
/// layout's ring. Laid out at the Standard margin like every Detail shelf: the page draws its
/// sections [`SECTION_DX`] right of the flow.
pub const CAST: RowStyle = RowStyle {
    w: 240.0,
    h: 240.0,
    radius: 120.0,
    focus_scale: 252.0 / 240.0,
    circular: true,
    margin_x: MARGIN_X,
    scroll: RowScroll::FixedLeft,
    ..crate::shield_rows::POSTER
};
/// **A poster shelf** (Related, the collection's members): the layout's ringed 240x360 poster on a
/// 272 pitch, at the Standard margin like [`CAST`].
pub const POSTER: RowStyle = RowStyle { margin_x: MARGIN_X, ..crate::shield_rows::POSTER };
/// How far a card's caption reaches under it: the title box 12 under the card and the second line
/// (a year, a role) 44 under it, 24 tall (`shield_browse`'s caption).
pub const CAPTION_REACH: f32 = crate::shield_browse::CAPTION_REACH;

/// The air between the action row and the first section's heading.
pub const SECTION_GAP: f32 = 48.0;
/// Where a section brought into view rests its heading: low enough that the head of the page stays
/// in sight above it (the first move down from a film's row lifts the page 282).
pub const REVEAL_Y: f32 = 394.0;

/// Where the column's blocks stand for an item.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Column {
    /// The scores' line, when the item has scores.
    pub ratings_y: Option<f32>,
    /// The summary's first line box.
    pub summary_y: f32,
    /// The credit line, when the item names a director or a creator.
    pub credit_y: Option<f32>,
    /// The action row's top.
    pub row_y: f32,
}

/// The column for an item with scores (`rated`) and a credit line (`credited`). The summary keeps its
/// three lines whatever its length, so the row does not move with the text.
pub fn column(rated: bool, credited: bool) -> Column {
    let summary_y = if rated { SUMMARY_Y_RATED } else { crate::shield_header::SUMMARY_Y };
    let end = summary_y + SUMMARY_LINE * SUMMARY_LINES as f32;
    let credit_y = credited.then_some(end + CREDIT_GAP);
    let row_y = credit_y.map_or(end, |y| y + CREDIT_H) + ROW_GAP;
    Column { ratings_y: rated.then_some(RATINGS_Y), summary_y, credit_y, row_y }
}

/// Where the first section's heading stands under a row at `row_y`.
pub fn content_top(row_y: f32) -> f32 {
    row_y + ROW_H + SECTION_GAP
}

/// The pill's width around a label `label_w` wide.
pub fn pill_w(label_w: f32) -> f32 {
    (PILL_LEAD + label_w + PILL_TRAIL).max(ROW_H)
}

/// The pill's width `open` (0..1) of the way from the collapsed circle to its full `w`.
pub fn pill_w_at(w: f32, open: f32) -> f32 {
    ROW_H + (w - ROW_H).max(0.0) * open.clamp(0.0, 1.0)
}

/// A control's plate and ink `t` (0..1) of the way to focused: white 10% under white ink at rest,
/// white under black ink focused; a disabled control keeps the rest plate under the disabled ink.
pub fn ctl_face(t: f32, enabled: bool) -> ([f32; 4], [f32; 4]) {
    let t = if enabled { t.clamp(0.0, 1.0) } else { 0.0 };
    let fill = theme::cross(theme::SHIELD_CHIP_FILL, theme::SHIELD_FOCUS_FILL, t);
    let ink = if enabled { theme::cross(theme::SHIELD_TAB_INK, theme::SHIELD_FOCUS_INK, t) } else { theme::INK_DISABLED };
    (fill, ink)
}

/// **The pill** in `r` (its width at the row's live opening, [`pill_w_at`]), focused `t`: the plate,
/// the glyph 20 in from its left edge (centred in the circle once collapsed), and the label after it,
/// which goes with the first part of the collapse and is cut to what the plate still holds.
#[allow(clippy::too_many_arguments)]
pub fn draw_pill(p: Painter, r: Rect, glyph: Icon, label: &str, t: f32, open: f32, enabled: bool, measure: &dyn Measure) {
    let (fill, ink) = ctl_face(t, enabled);
    p.rect(r, r.h * 0.5, fill, fill, 0.0);
    let open = open.clamp(0.0, 1.0);
    let gx = r.x + (ROW_H - GLYPH) * 0.5 + (PILL_GLYPH_X - (ROW_H - GLYPH) * 0.5) * open;
    icons::draw(p, glyph, Rect::new(gx, r.cy() - GLYPH * 0.5, GLYPH, GLYPH), ink);
    let alpha = ((open - 0.5) * 2.0).clamp(0.0, 1.0);
    let room = r.w - PILL_LEAD - PILL_TRAIL;
    if alpha <= 0.01 || room <= 0.0 {
        return;
    }
    let fit = measure.fit_line(label, room, PILL_SIZE, true);
    let ty = plx_gfx::text::text_vcenter_y(PILL_SIZE, 1, r.cy());
    p.alpha(alpha).text(fit.as_ptr(), r.x + PILL_LEAD, ty, PILL_SIZE, ink, 0, 1);
}

/// **A round control** in `r`, focused `t`: the disc and its 32 glyph.
pub fn draw_disc(p: Painter, r: Rect, glyph: Icon, t: f32, enabled: bool) {
    let (fill, ink) = ctl_face(t, enabled);
    p.rect(r, r.h * 0.5, fill, fill, 0.0);
    let g = GLYPH * r.h / ROW_H;
    icons::draw(p, glyph, Rect::new(r.cx() - g * 0.5, r.cy() - g * 0.5, g, g), ink);
}

/// **A card's caption** under its drawn rect `card` (popped by `s`): `title` 12 under it and `sub`
/// 44 under it, as the layout's Browse grid captions its posters.
pub fn draw_caption(p: Painter, card: Rect, s: f32, title: &str, sub: &str, focused: bool, measure: &dyn Measure) {
    let line = |t: &str| (!t.is_empty()).then(|| std::ffi::CString::new(t).ok()).flatten();
    let label = TileLabel { title: line(title), caption: line(sub), ..TileLabel::default() };
    crate::shield_browse::draw_caption(p, card, s, &label, focused, measure);
}

/// Control `i`'s frame in a row whose controls are `widths` wide (a pill's [`pill_w`], a circle's
/// [`ROW_H`]), the row's top at `y`.
pub fn ctl_rect(widths: &[f32], i: usize, y: f32) -> Rect {
    let x = CONTENT_X + widths.iter().take(i).map(|w| w + CTL_GAP).sum::<f32>();
    Rect::new(x, y, widths.get(i).copied().unwrap_or(ROW_H), ROW_H)
}

/// The summary, three lines at most, its first line box at `y`.
pub fn draw_summary(p: Painter, summary: &str, y: f32, measure: &dyn Measure) {
    if summary.is_empty() {
        return;
    }
    let cap_top = y + (SUMMARY_LINE - measure.cap_h(SUMMARY_SIZE)) * 0.5;
    TextView::new(summary, SUMMARY_SIZE, theme::SHIELD_HERO_TEXT)
        .with_measure(measure)
        .leading(SUMMARY_LINE)
        .max_lines(SUMMARY_LINES)
        .draw(p, Rect::new(CONTENT_X, cap_top, SUMMARY_W, 0.0));
}

/// The credit line at `y`: `lead` ("Directed by") in the secondary ink, then `names`, the run
/// elided to the summary's width.
pub fn draw_credit(p: Painter, lead: &str, names: &str, y: f32, measure: &dyn Measure) {
    let lead_w = measure.width_str(lead, CREDIT_SIZE, false);
    let space = measure.width_str(" ", CREDIT_SIZE, false);
    if let Ok(c) = CString::new(lead) {
        Label::new(c.as_ptr(), CREDIT_SIZE, theme::SHIELD_CAPTION_SUB).draw(p, Rect::new(CONTENT_X, y, lead_w, CREDIT_H));
    }
    let x = CONTENT_X + lead_w + space;
    let room = (CONTENT_X + SUMMARY_W - x).max(0.0);
    let line = plx_gfx::text::elide_by(names, room, false, |t| measure.width_str(t, CREDIT_SIZE, false));
    if let Ok(c) = CString::new(line) {
        Label::new(c.as_ptr(), CREDIT_SIZE, theme::SHIELD_HERO_TEXT).draw(p, Rect::new(x, y, room, CREDIT_H));
    }
}

/// The chips' frames for contents `widths` wide (a label, and its glyph when it has one:
/// [`chip_content_w`]), right-aligned on a row at `row_y` and kept right of `min_x` (the row's last
/// control plus its gap): the chips that would cross it are dropped, the first ones first, so the
/// last chip always stands at [`CHIPS_RIGHT`].
pub fn chip_rects(widths: &[f32], row_y: f32, min_x: f32) -> Vec<Option<Rect>> {
    let y = row_y + CHIP_DY;
    let mut right = CHIPS_RIGHT;
    let mut out = vec![None; widths.len()];
    for (i, w) in widths.iter().enumerate().rev() {
        let r = Rect::new(right - w - 2.0 * CHIP_PAD, y, w + 2.0 * CHIP_PAD, CHIP_H);
        if r.x < min_x {
            break;
        }
        out[i] = Some(r);
        right = r.x - CHIP_GAP;
    }
    out
}

/// A chip's contents' width: its label `label_w` wide, after its glyph when it has one.
pub fn chip_content_w(glyph: bool, label_w: f32) -> f32 {
    if glyph { CHIP_GLYPH + CHIP_GLYPH_GAP + label_w } else { label_w }
}

/// The media chips (`glyph`, label), right-aligned on the row at `row_y`, right of `min_x`.
pub fn draw_chips(p: Painter, chips: &[(Option<Icon>, String)], row_y: f32, min_x: f32, measure: &dyn Measure) {
    let widths: Vec<f32> = chips.iter().map(|(g, l)| chip_content_w(g.is_some(), measure.width_str(l, CHIP_SIZE, false))).collect();
    for ((glyph, label), r) in chips.iter().zip(chip_rects(&widths, row_y, min_x)) {
        let Some(r) = r else { continue };
        p.rect(r, CHIP_RADIUS, theme::SHIELD_DETAIL_CHIP_FILL, theme::SHIELD_DETAIL_CHIP_FILL, 0.0);
        let mut text = Rect::new(r.x + CHIP_PAD, r.y, r.w - 2.0 * CHIP_PAD, r.h);
        if let Some(glyph) = glyph {
            icons::draw(p, *glyph, Rect::new(text.x, r.cy() - CHIP_GLYPH * 0.5, CHIP_GLYPH, CHIP_GLYPH), theme::SHIELD_DETAIL_CHIP_INK);
            text.x += CHIP_GLYPH + CHIP_GLYPH_GAP;
            text.w -= CHIP_GLYPH + CHIP_GLYPH_GAP;
        }
        if let Ok(c) = CString::new(label.as_str()) {
            Label::new(c.as_ptr(), CHIP_SIZE, theme::SHIELD_DETAIL_CHIP_INK).h(HAlign::Center).draw(p, text);
        }
    }
}

// ---- a show's tabs and the season view ---------------------------------------------------------

/// The widest a show's tab track grows before its pills scroll inside it: the summary's column
/// (17-show-detail: 128 to 946).
pub const TAB_TRACK_MAX_W: f32 = SUMMARY_W;

/// The track around `pills` (laid out unscrolled by `shield_browse::tab_pills`), no wider than
/// [`TAB_TRACK_MAX_W`].
pub fn tab_track(pills: &[Rect]) -> Option<Rect> {
    let mut track = crate::shield_browse::tab_track(pills)?;
    track.w = track.w.min(TAB_TRACK_MAX_W);
    Some(track)
}

/// The scroll (0 or more) that keeps pill `focus` of `pills` inside the track, moving as little as
/// possible from `current`. A row that fits never scrolls.
pub fn tab_scroll(pills: &[Rect], focus: usize, current: f32) -> f32 {
    let (Some(first), Some(last), Some(pill)) = (pills.first(), pills.last(), pills.get(focus)) else { return 0.0 };
    let inset = crate::shield_browse::TAB_INSET;
    let window_l = first.x;
    let window_r = first.x - inset + TAB_TRACK_MAX_W - inset;
    let max = (last.x + last.w - window_r).max(0.0);
    let mut s = current.clamp(0.0, max);
    if pill.x + pill.w - s > window_r {
        s = pill.x + pill.w - window_r;
    }
    if pill.x - s < window_l {
        s = pill.x - window_l;
    }
    s.clamp(0.0, max)
}

/// The season view's strip: its top, a still's size and pitch, the focused still's pop (the ring
/// measured 538 across around it), the right edge its last still comes to rest on.
pub const STRIP_Y: f32 = 570.0;
pub const EP_W: f32 = 512.0;
pub const EP_H: f32 = 288.0;
pub const EP_GAP: f32 = 32.0;
pub const EP_PITCH: f32 = EP_W + EP_GAP;
pub const EP_FOCUS_SCALE: f32 = 526.0 / EP_W;
pub const STRIP_RIGHT: f32 = 1824.0;
/// The described episode's chips over the strip's right end, their tops at 512 (17-show-detail),
/// kept right of the summary's column.
pub const STRIP_CHIP_Y: f32 = 512.0;
pub const STRIP_CHIPS_ROW_Y: f32 = STRIP_CHIP_Y - CHIP_DY;
pub const STRIP_CHIPS_MIN_X: f32 = crate::shield_rows::CONTENT_X + SUMMARY_W + CHIP_GAP;
/// The action row 40 under the strip, the first section's heading 16 under the row.
pub const STRIP_ROW_Y: f32 = STRIP_Y + EP_H + 40.0;
pub const STRIP_SECTION_GAP: f32 = 16.0;
/// A strip card's style: the layout's ring card in the still's size.
pub const STILL: RowStyle = RowStyle { w: EP_W, h: EP_H, ..crate::shield_rows::POSTER };
/// The number plate: 40 tall in the still's top-right corner, its words padded 8 a side (at least
/// square), a check before them on a watched episode or season.
pub const BADGE_H: f32 = 40.0;
pub const BADGE_PAD: f32 = 8.0;
pub const BADGE_GLYPH: f32 = 24.0;
pub const BADGE_SIZE: c_int = theme::size::LABEL;

/// Where the first section's heading stands on the season view.
pub const fn strip_content_top() -> f32 {
    STRIP_ROW_Y + ROW_H + STRIP_SECTION_GAP
}

/// Strip card `k` (the season's card is 0, episode `i` is `i + 1`) at rest, the strip's top at
/// `top`, scrolled by `scroll`.
pub fn strip_rect(k: usize, top: f32, scroll: f32) -> Rect {
    Rect::new(CONTENT_X + k as f32 * EP_PITCH - scroll, top, EP_W, EP_H)
}

/// The strip's scroll with card `k` of `n` focused: the focused card in the first slot, until the
/// last card has reached [`STRIP_RIGHT`] (17-show-detail: E10 of 10 rests at 1312).
pub fn strip_scroll(k: usize, n: usize) -> f32 {
    let run = (n as f32 * EP_PITCH - EP_GAP - (STRIP_RIGHT - CONTENT_X)).max(0.0);
    (k as f32 * EP_PITCH).min(run)
}

/// The plate's width around words `text_w` wide.
pub fn badge_w(text_w: f32, watched: bool) -> f32 {
    let glyph = if watched { BADGE_GLYPH + BADGE_PAD } else { 0.0 };
    (text_w + 2.0 * BADGE_PAD + glyph).max(BADGE_H)
}

/// The number plate on a card drawn at `card` (popped by `s`): the dark corner plate, its outer
/// corner on the card's radius, a check on a watched one, then `label`.
pub fn draw_badge(p: Painter, card: Rect, s: f32, label: &str, watched: bool, measure: &dyn Measure) {
    let text_w = measure.width_str(label, BADGE_SIZE, false);
    let w = badge_w(text_w, watched) * s;
    let h = BADGE_H * s;
    let r = Rect::new(card.x + card.w - w, card.y, w, h);
    let rad = crate::shield_rows::CARD_RADIUS * s;
    p.rrect(r, crate::shield_rows::BADGE_INNER_RADIUS * s, rad, theme::SHIELD_BADGE_FILL);
    let lead = if watched { BADGE_GLYPH + BADGE_PAD } else { 0.0 };
    let mut x = r.x + (r.w - (text_w + lead) * s) * 0.5;
    if watched {
        let g = ((BADGE_GLYPH * s) / 4.0).round() * 4.0;
        icons::draw(p, Icon::Check, Rect::new(x, r.cy() - g * 0.5, g, g), theme::SHIELD_BADGE_INK);
        x += lead * s;
    }
    if let Ok(c) = CString::new(label) {
        let ty = plx_gfx::text::text_vcenter_y(BADGE_SIZE, 0, r.cy());
        p.text(c.as_ptr(), x, ty, BADGE_SIZE, theme::SHIELD_BADGE_INK, 0, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The measured film column: scores at 340, the summary at 404 on three lines, "Directed by" at
    /// 512, the row at 564 and the first heading at 676; a show (no credit) has its row at 524 and
    /// its first heading at 636.
    #[test]
    fn the_column_is_the_measured_one() {
        let film = column(true, true);
        assert_eq!(film, Column { ratings_y: Some(340.0), summary_y: 404.0, credit_y: Some(512.0), row_y: 564.0 });
        assert_eq!(content_top(film.row_y), 676.0);
        assert_eq!(content_top(film.row_y) - REVEAL_Y, 282.0, "the first move down lifts the page 282");
        let show = column(true, false);
        assert_eq!((show.credit_y, show.row_y, content_top(show.row_y)), (None, 524.0, 636.0));
        let bare = column(false, false);
        assert_eq!((bare.ratings_y, bare.summary_y), (None, 352.0));
        assert_eq!(SECTION_DX, CONTENT_X - MARGIN_X);
    }

    /// The row: the pill from the content edge, circles on a 96 pitch after it.
    #[test]
    fn the_row_is_a_pill_then_circles_on_a_96_pitch() {
        let pill = pill_w(160.0);
        assert_eq!(pill, 248.0, "a 160 label makes the measured 248 pill");
        let widths = [pill, ROW_H, ROW_H, ROW_H];
        assert_eq!(ctl_rect(&widths, 0, 564.0), Rect::new(CONTENT_X, 564.0, 248.0, 64.0));
        let first = ctl_rect(&widths, 1, 564.0);
        assert_eq!(first.x, CONTENT_X + 248.0 + 32.0);
        assert_eq!(ctl_rect(&widths, 2, 564.0).x - first.x, 96.0);
        assert_eq!(pill_w(0.0), 88.0);
    }

    /// The chips end at 1822, 20 apart, centred on the row; the ones that would cross the row's
    /// controls are dropped from the left.
    #[test]
    fn the_chips_stand_right_and_give_way_to_the_row() {
        let rects = chip_rects(&[40.0, 100.0], 564.0, 0.0);
        let (a, b) = (rects[0].unwrap(), rects[1].unwrap());
        assert_eq!(b.x + b.w, CHIPS_RIGHT);
        assert_eq!(b.x - (a.x + a.w), CHIP_GAP);
        assert_eq!(b.y, 564.0 + 22.0, "the measured 586");
        let tight = chip_rects(&[40.0, 100.0], 564.0, b.x - 1.0);
        assert!(tight[0].is_none() && tight[1].is_some());
        assert_eq!(chip_content_w(true, 100.0), 130.0, "a glyph and its gap lead the label");
    }

    /// The pill collapses to the row's circle and opens back to its width; the circles behind it
    /// close up on the 96 pitch from the content edge.
    #[test]
    fn the_pill_collapses_to_a_circle() {
        assert_eq!(pill_w_at(248.0, 0.0), ROW_H);
        assert_eq!(pill_w_at(248.0, 1.0), 248.0);
        assert_eq!(pill_w_at(248.0, 0.5), 156.0);
        let widths = [pill_w_at(248.0, 0.0), ROW_H, ROW_H];
        assert_eq!((ctl_rect(&widths, 1, 0.0).x, ctl_rect(&widths, 2, 0.0).x), (CONTENT_X + 96.0, CONTENT_X + 192.0),
            "the measured 224 and 320 once collapsed");
        assert_eq!(ctl_face(1.0, true), (theme::SHIELD_FOCUS_FILL, theme::SHIELD_FOCUS_INK));
        assert_eq!(ctl_face(1.0, false).0, theme::SHIELD_CHIP_FILL, "a disabled control never takes the focused plate");
    }

    /// The shelves: 240 circles on a 272 pitch, 240x360 posters on the same pitch, both from the
    /// Standard margin (the page draws them the column's offset right).
    #[test]
    fn the_shelves_are_the_measured_ones() {
        assert_eq!((CAST.w, CAST.h, CAST.w + CAST.gap, CAST.margin_x), (240.0, 240.0, 272.0, MARGIN_X));
        assert!(CAST.circular);
        assert_eq!((POSTER.w, POSTER.h, POSTER.w + POSTER.gap, POSTER.margin_x), (240.0, 360.0, 272.0, MARGIN_X));
        assert_eq!(CAPTION_REACH, 68.0, "the second line ends 68 under the card");
    }

    /// The season view: stills 512x288 on a 544 pitch at 570 from the content edge, the focused one
    /// held in the first slot until the strip's end reaches 1824 (17-show-detail: E10 of 10 at 1312,
    /// E9 at 768), the row 40 under the strip at 898 and the first heading 16 under the row.
    #[test]
    fn the_season_strip_holds_focus_left_until_its_end() {
        assert_eq!(strip_rect(0, STRIP_Y, 0.0), Rect::new(CONTENT_X, 570.0, 512.0, 288.0));
        assert_eq!(strip_rect(1, STRIP_Y, 0.0).x, CONTENT_X + 544.0);
        assert_eq!(strip_scroll(2, 11), 2.0 * 544.0);
        let s = strip_scroll(10, 11);
        assert_eq!(strip_rect(10, STRIP_Y, s).x + EP_W, STRIP_RIGHT);
        assert_eq!(strip_rect(9, STRIP_Y, s).x + EP_W + EP_GAP, strip_rect(10, STRIP_Y, s).x);
        assert_eq!(strip_scroll(1, 3), 0.0, "a strip that fits never scrolls");
        assert_eq!((STRIP_ROW_Y, strip_content_top()), (898.0, 978.0));
    }

    /// The plate is 40 tall, at least square, the check and its air before the words on a watched
    /// card (d04: the watched E1's plate is 67 wide around 19 of figures).
    #[test]
    fn the_number_plate_fits_its_words() {
        assert_eq!(badge_w(19.0, true), 67.0);
        assert_eq!(badge_w(19.0, false), 40.0);
        assert_eq!(badge_w(40.0, false), 56.0);
    }

    /// A long tab row scrolls inside a track no wider than the summary's column, just far enough to
    /// keep focus inside it; a short one never scrolls.
    #[test]
    fn a_long_tab_row_scrolls_inside_its_track() {
        let pills = crate::shield_browse::tab_pills(&[110.0; 12]);
        let track = tab_track(&pills).unwrap();
        assert_eq!((track.x, track.w), (CONTENT_X, TAB_TRACK_MAX_W));
        assert_eq!(tab_scroll(&pills, 0, 0.0), 0.0);
        let s = tab_scroll(&pills, 11, 0.0);
        assert!(s > 0.0 && pills[11].x + pills[11].w - s <= track.x + track.w - 8.0 + 0.01);
        assert_eq!(tab_scroll(&pills, 0, s), 0.0, "back to the first");
        let short = crate::shield_browse::tab_pills(&[60.0, 95.0, 100.0]);
        assert_eq!(tab_scroll(&short, 2, 0.0), 0.0, "a row that fits never scrolls");
    }
}
