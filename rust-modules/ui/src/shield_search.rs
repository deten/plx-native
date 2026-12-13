//! **The Shield layout's Search page** (SHIELD-LAYOUT-SPEC 8.1): the query field over the on-screen
//! keyboard ([`shield_keyboard`](crate::shield_keyboard)) in the left column, and in the right one
//! the hint line, the recent searches before a query and the captioned result grids after it, one
//! under a heading per kind. Geometry and paint only: what is typed, which results there are and
//! where the column has scrolled to are the page's (`screens::search`'s Shield dress).
//!
//! Every number is measured off the Plex app on Android TV at 1920x1080 (c01's dump), this app's
//! logical space, and pinned by this module's tests.
//!
//! - **The field** ([`FIELD`], [`draw_field`]): the query (or its placeholder) on one 64-tall line
//!   at x 132; focused, it stands on a white plate. The app's voice and search-settings buttons
//!   beside it have no counterpart here and are not drawn.
//! - **The results** ([`RESULTS_X`], [`SEARCH_GRID`]): the hint line at the column's top, then each
//!   kind's heading 64 over its cards, four 240x360 posters across from x 686 on a ~292.7 pitch,
//!   each captioned like the library grid's ([`shield_browse::draw_caption`](crate::shield_browse)).
//! - **Recent searches** ([`recent_rect`], [`draw_recent`]): one 64-tall row a term under their
//!   heading, and the Clear chip under them.

use std::ffi::CStr;
use std::os::raw::c_int;

use crate::card_row::RowStyle;
use crate::shield_browse::{self, CAPTION_REACH, CHIP_H, CHIP_PAD};
use crate::shield_keyboard::{KEY, KEY_PITCH};
use crate::shield_rows::{CARD_W, FOCUS_SCALE};
use crate::{theme, Painter, Rect};
use plx_machine::machine::Measure;

// ---- the field ----------------------------------------------------------------------------------

/// The input line: the query's box, 298 wide at x 132 (c01: `screen-search-input`).
pub const FIELD: Rect = Rect::new(132.0, 48.0, 298.0, 64.0);
/// The query's type rung (about 26 measured, the keys' size).
pub const FIELD_SIZE: c_int = theme::size::LABEL;
/// The focused field's plate: a full pill 48 tall on the line, standing 16 out to the left of the
/// text so the first letter does not touch its edge.
pub const FIELD_PLATE_PAD: f32 = 16.0;
pub const FIELD_PLATE_H: f32 = 48.0;
/// The caret while the television keyboard is up: 3 wide, the cap band tall, 4 after the text.
pub const CARET_W: f32 = 3.0;
pub const CARET_GAP: f32 = 4.0;

/// The focused field's plate around [`FIELD`].
pub fn field_plate() -> Rect {
    Rect::new(FIELD.x - FIELD_PLATE_PAD, FIELD.cy() - FIELD_PLATE_H * 0.5, FIELD.w + FIELD_PLATE_PAD, FIELD_PLATE_H)
}

/// Where the field's run and caret sit for a run `run_w` wide whose caret is `head_w` into it: the
/// run from the line's left edge while it fits, slid left just enough to keep the caret on the line
/// once it does not (room for the caret is kept only while the television keyboard is up). Answers
/// the run's offset and the caret's x, both from [`FIELD`]'s left edge.
pub fn field_layout(run_w: f32, head_w: f32, editing: bool) -> (f32, f32) {
    let room = (FIELD.w - if editing { CARET_W + CARET_GAP } else { 0.0 }).max(0.0);
    let slide = (head_w - room).max(0.0).min((run_w - room).max(0.0));
    (-slide, (head_w - slide + CARET_GAP).min((FIELD.w - CARET_W).max(0.0)))
}

/// The focused field's white plate (drawn before [`draw_field`], outside the text's clip).
pub fn draw_field_plate(p: Painter) {
    let plate = field_plate();
    p.rect(plate, plate.h * 0.5, theme::SHIELD_FOCUS_FILL, theme::SHIELD_FOCUS_FILL, 0.0);
}

/// **The field's text**: `run` (the query, or the placeholder when `placeholder`) at `dx` from the
/// line's left edge (the caller clips it to [`FIELD`]), and the caret at `caret` (its x from the
/// edge) while the television keyboard is up. Focused, the ink is black, on [`draw_field_plate`].
pub fn draw_field(p: Painter, run: &CStr, dx: f32, placeholder: bool, focused: bool, caret: Option<f32>) {
    let ink = if focused {
        theme::SHIELD_FOCUS_INK
    } else if placeholder {
        theme::SHIELD_CAPTION_SUB
    } else {
        theme::SHIELD_TAB_INK
    };
    let ty = plx_gfx::text::text_vcenter_y(FIELD_SIZE, 0, FIELD.cy());
    p.text(run.as_ptr(), FIELD.x + dx, ty, FIELD_SIZE, ink, 0, 0);
    if let Some(x) = caret {
        let (top, base) = plx_gfx::text::text_cap_band(FIELD_SIZE, 0);
        p.rect(Rect::new(FIELD.x + x, ty + top, CARET_W, base - top), 0.0, ink, ink, 0.0);
    }
}

// ---- the results --------------------------------------------------------------------------------

/// The results column: four posters from x 686 to the last card's right edge. The column's
/// scroller starts at 622 ([`RESULTS_CLIP_X`]), so a popped card in the first column is not cut.
pub const RESULTS_X: f32 = 686.0;
pub const RESULTS_COLS: usize = 4;
pub const RESULTS_LAST_X: f32 = 1564.0;
pub const RESULTS_RIGHT: f32 = RESULTS_LAST_X + CARD_W;
pub const RESULTS_CLIP_X: f32 = 622.0;
/// Four posters at x 686, 979, 1271, 1564: a ~292.7 pitch.
pub const RESULTS_PITCH_X: f32 = (RESULTS_LAST_X - RESULTS_X) / (RESULTS_COLS as f32 - 1.0);
pub const RESULTS_GAP: f32 = RESULTS_PITCH_X - CARD_W;
/// The hint line: 32 tall at y 48, semibold.
pub const HINT: Rect = Rect::new(RESULTS_X, 48.0, RESULTS_RIGHT - RESULTS_X, 32.0);
pub const HINT_SIZE: c_int = theme::size::LABEL;
/// The column's head: the hint line and the air under it, down to the first heading at y 128.
pub const HEAD_H: f32 = 128.0;
/// A kind's heading block: the 48-tall heading, its cards 64 under its top (y 128 to 192).
pub const HEADING_H: f32 = 48.0;
pub const HEADING_BLOCK: f32 = 64.0;
/// The first row's cards on an unscrolled column.
pub const FIRST_ROW_Y: f32 = HEAD_H + HEADING_BLOCK;
/// A focused row's card top is never brought above this line: its heading (the first row of a
/// kind) or the row above's captions stay in view over it.
pub const FOCUS_ROW_Y: f32 = FIRST_ROW_Y;
/// The air a revealed card's caption keeps over the screen's foot (the Browse grid's second row
/// keeps about this much).
pub const REVEAL_AIR: f32 = 32.0;

/// **The result grid's card**: the library grid's ring poster on the column's four-across pitch.
pub const SEARCH_GRID: RowStyle = RowStyle { gap: RESULTS_GAP, margin_x: RESULTS_X, ..shield_browse::GRID };
/// **A person**: a 240 circle on the same columns.
pub const SEARCH_PEOPLE: RowStyle = RowStyle { h: CARD_W, radius: CARD_W * 0.5, circular: true, ..SEARCH_GRID };

/// **The scroll that shows a focused result** whose card top is at `top` in the column's document
/// and that is `h` tall, from the scroll `from` the column is headed to: the least move that shows
/// the popped card and its caption whole, [`REVEAL_AIR`] over the foot, without bringing the card
/// above [`FOCUS_ROW_Y`], nothing
/// when it already shows, and the column's head (0) for a result on the first row. Clamped to
/// `0..=max`.
pub fn reveal(from: f32, top: f32, h: f32, max: f32) -> f32 {
    if top <= FIRST_ROW_Y {
        return 0.0;
    }
    let pop = h * (FOCUS_SCALE - 1.0) * 0.5;
    let highest = top - FOCUS_ROW_Y;
    let lowest = top + h + pop + CAPTION_REACH + REVEAL_AIR - crate::consts::SCR_H;
    from.clamp(lowest.min(highest), highest).clamp(0.0, max.max(0.0))
}

/// **The hint line**, its top at `y` (the column's scroll carries it away): `text` in the quiet
/// semibold, elided at the column's edge.
pub fn draw_hint(p: Painter, text: &str, y: f32, measure: &dyn Measure) {
    let fit = measure.fit_line(text, HINT.w, HINT_SIZE, true);
    let ty = plx_gfx::text::text_vcenter_y(HINT_SIZE, 1, y + HINT.h * 0.5);
    p.text(fit.as_ptr(), HINT.x, ty, HINT_SIZE, theme::SHIELD_CAPTION_SUB, 0, 1);
}

/// **A heading** in its block at `top`: the row heading's bold title in the results column.
pub fn draw_heading(p: Painter, title: &str, top: f32, measure: &dyn Measure) {
    let cap_top = top + (HEADING_H - measure.cap_h(theme::size::HEADLINE)) * 0.5;
    crate::card_row::draw_heading(p, title, "", RESULTS_X, cap_top, RESULTS_RIGHT - RESULTS_X, measure);
}

// ---- recent searches ----------------------------------------------------------------------------

/// A recent search's row: 64 tall on the keys' 72 pitch, wide enough for a long term.
pub const RECENT_H: f32 = KEY;
pub const RECENT_PITCH: f32 = KEY_PITCH;
pub const RECENT_W: f32 = 560.0;
/// The term's inset from the row's left edge, and its type rung.
pub const RECENT_PAD: f32 = 24.0;
pub const RECENT_SIZE: c_int = theme::size::LABEL;
/// The Clear chip's air above and below it.
pub const CLEAR_AIR: f32 = 16.0;
/// The Clear block: the chip and its air.
pub const CLEAR_BLOCK: f32 = CLEAR_AIR + CHIP_H + CLEAR_AIR;

/// The height of the recents block for `n` terms: the heading block and a row each.
pub fn recents_h(n: usize) -> f32 {
    HEADING_BLOCK + n as f32 * RECENT_PITCH
}

/// Term `n`'s row in a recents block whose top is at `top`.
pub fn recent_rect(n: usize, top: f32) -> Rect {
    Rect::new(RESULTS_X, top + HEADING_BLOCK + n as f32 * RECENT_PITCH, RECENT_W, RECENT_H)
}

/// The Clear chip for a label `label_w` wide, in a block whose top is at `top`.
pub fn clear_rect(label_w: f32, top: f32) -> Rect {
    Rect::new(RESULTS_X, top + CLEAR_AIR, label_w + 2.0 * CHIP_PAD, CHIP_H)
}

/// **A recent search** in its row `r`: the term (already fitted to the row), on a white full-pill
/// plate with black ink when focused.
pub fn draw_recent(p: Painter, r: Rect, term: &CStr, focused: bool) {
    let ink = if focused {
        p.rect(r, r.h * 0.5, theme::SHIELD_FOCUS_FILL, theme::SHIELD_FOCUS_FILL, 0.0);
        theme::SHIELD_FOCUS_INK
    } else {
        theme::SHIELD_TAB_INK
    };
    let ty = plx_gfx::text::text_vcenter_y(RECENT_SIZE, 0, r.cy());
    p.text(term.as_ptr(), r.x + RECENT_PAD, ty, RECENT_SIZE, ink, 0, 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::consts::SCR_H;

    /// c01's dump: the input at [132,48][430,112], the hint at y 48, the first heading at y 128 and
    /// the first row's posters at x 686, 979, 1271 and 1564 from y 192.
    #[test]
    fn the_column_sits_where_the_dump_put_it() {
        assert_eq!(FIELD, Rect::new(132.0, 48.0, 298.0, 64.0));
        assert_eq!((HINT.x, HINT.y), (686.0, 48.0));
        assert_eq!(FIRST_ROW_Y, 192.0);
        let xs: Vec<f32> = (0..RESULTS_COLS).map(|c| (RESULTS_X + c as f32 * RESULTS_PITCH_X).round()).collect();
        assert_eq!(xs, [686.0, 979.0, 1271.0, 1564.0]);
        assert_eq!(SEARCH_GRID.w + SEARCH_GRID.gap, RESULTS_PITCH_X);
        assert!(RESULTS_CLIP_X < RESULTS_X - CARD_W * (FOCUS_SCALE - 1.0) * 0.5 - 8.0,
            "a popped and ringed first-column card stays inside the column's clip");
        assert!(crate::shield_keyboard::KEYBOARD.x + crate::shield_keyboard::KEYBOARD.w < RESULTS_CLIP_X,
            "the keyboard stands clear of the results");
    }

    #[test]
    fn the_field_plate_stands_out_left_of_the_text() {
        let plate = field_plate();
        assert_eq!(plate, Rect::new(116.0, 56.0, 314.0, 48.0));
        assert_eq!(field_layout(100.0, 100.0, false), (0.0, 104.0), "a short run starts at the edge");
        let (dx, caret) = field_layout(400.0, 400.0, true);
        assert!(dx < 0.0 && caret <= FIELD.w - CARET_W, "a long run slides to keep the caret on the line");
    }

    /// The first row rests at the head; a lower row comes up no further than the focus line and no
    /// further than it must to show its card and caption.
    #[test]
    fn reveal_moves_the_least_and_keeps_the_focus_line() {
        assert_eq!(reveal(300.0, FIRST_ROW_Y, 360.0, 2000.0), 0.0, "the first row: the head");
        let second = FIRST_ROW_Y + 460.0;
        let at = reveal(0.0, second, 360.0, 2000.0);
        let pop = 360.0 * (FOCUS_SCALE - 1.0) * 0.5;
        assert!((second - at + 360.0 + pop + CAPTION_REACH + REVEAL_AIR - SCR_H).abs() < 0.01, "just enough to show it");
        assert!(second - at >= FOCUS_ROW_Y);
        assert_eq!(reveal(at, second, 360.0, 2000.0), at, "already shown: no move");
        let far = FIRST_ROW_Y + 5.0 * 460.0;
        assert_eq!(reveal(0.0, far, 360.0, 400.0), 400.0, "held to the column's end");
        assert_eq!(reveal(5000.0, far, 360.0, 9000.0), far - FOCUS_ROW_Y, "never above the focus line");
    }

    #[test]
    fn the_recents_rows_ride_the_keys_pitch() {
        assert_eq!(recent_rect(0, HEAD_H), Rect::new(RESULTS_X, 192.0, RECENT_W, 64.0));
        assert_eq!(recent_rect(2, HEAD_H).y, 192.0 + 144.0);
        assert_eq!(recents_h(3), HEADING_BLOCK + 216.0);
        let clear = clear_rect(200.0, 500.0);
        assert_eq!(clear, Rect::new(RESULTS_X, 516.0, 232.0, CHIP_H));
        assert!(clear.y + clear.h + CLEAR_AIR <= 500.0 + CLEAR_BLOCK);
    }
}
