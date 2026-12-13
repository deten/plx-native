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
//! - **The chips** ([`draw_chips`]): the media facts, 32-tall dark plates right-aligned on the row
//!   to [`CHIPS_RIGHT`], 20 apart. Read-outs, never stops.
//! - **The sections** start [`SECTION_GAP`] under the row ([`content_top`]) and stand at the
//!   content's left edge, [`SECTION_DX`] right of the Standard margin.

use std::ffi::CString;
use std::os::raw::c_int;

use crate::consts::MARGIN_X;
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

/// The chips: 32-tall plates, their label plus 12 a side, 20 apart, the last ending at 1822.
pub const CHIP_H: f32 = 32.0;
pub const CHIP_PAD: f32 = 12.0;
pub const CHIP_GAP: f32 = 20.0;
pub const CHIPS_RIGHT: f32 = 1822.0;
pub const CHIP_RADIUS: f32 = 6.0;
pub const CHIP_SIZE: c_int = theme::size::CAPTION;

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

/// The chips' frames for labels `widths` wide, right-aligned on a row at `row_y` and kept right of
/// `min_x` (the row's last control plus its gap): the chips that would cross it are dropped, the
/// first ones first, so the last chip always stands at [`CHIPS_RIGHT`].
pub fn chip_rects(widths: &[f32], row_y: f32, min_x: f32) -> Vec<Option<Rect>> {
    let y = row_y + (ROW_H - CHIP_H) * 0.5;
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

/// The media chips `labels`, right-aligned on the row at `row_y`, right of `min_x`.
pub fn draw_chips(p: Painter, labels: &[String], row_y: f32, min_x: f32, measure: &dyn Measure) {
    let widths: Vec<f32> = labels.iter().map(|l| measure.width_str(l, CHIP_SIZE, false)).collect();
    for (label, r) in labels.iter().zip(chip_rects(&widths, row_y, min_x)) {
        let Some(r) = r else { continue };
        p.rect(r, CHIP_RADIUS, theme::SHIELD_DETAIL_CHIP_FILL, theme::SHIELD_DETAIL_CHIP_FILL, 0.0);
        if let Ok(c) = CString::new(label.as_str()) {
            Label::new(c.as_ptr(), CHIP_SIZE, theme::SHIELD_DETAIL_CHIP_INK).h(HAlign::Center).draw(p, r);
        }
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
        assert_eq!(b.y, 564.0 + 16.0);
        let tight = chip_rects(&[40.0, 100.0], 564.0, b.x - 1.0);
        assert!(tight[0].is_none() && tight[1].is_some());
    }
}
