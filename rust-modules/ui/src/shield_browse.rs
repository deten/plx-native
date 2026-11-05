//! **The Shield layout's library pages**: the page tabs a library carries at its top
//! (Recommended, Browse, Categories), the Browse controls standing after them on the same line, the
//! captioned poster grid Browse lists its titles in, and the genre tiles of Categories. Geometry and
//! paint only, reading no setting: which tab is selected, what a control says and does, and which
//! genre a tile is, are the page's (`screens::library`'s Shield dress). `shield_rows` holds the ring
//! card the grid's cells wear; `side_panel` the panel a control opens.
//!
//! Every number is measured off the Plex app on Android TV at 1920x1080, this app's logical space.
//! One adaptation: the Browse controls stand on the tabs' line rather than on a line of their own,
//! so the grid and the tiles start at the same height under the one row of controls.
//!
//! - **Tabs** ([`tab_pills`], [`draw_tabs`]): 48-tall pills in a 64-tall track at y 32 from x 127,
//!   each its label plus 16 a side, 16 apart. Idle: a dim label; selected: a 2px outline; focused: a
//!   white plate with black ink.
//! - **Controls** ([`controls`], [`draw_chip`], [`draw_count`], [`draw_round`]): 48-tall pills from
//!   [`CONTROLS_GAP`] after the track, the item count in a dark box between them, a round chip last.
//! - **The grid** ([`GRID`]: six 240x360 posters a row from x 127 to 1780, rows [`GRID_ROW_PITCH`]
//!   apart): every card wears its caption under it ([`draw_caption`]), title and year centred.
//! - **Categories** ([`tile_rect`], [`draw_tile`]): 376x212 tiles on a 424x312 pitch, each a solid
//!   wash of its own ([`tile_tint`]) under its centred name, ringed like a card on focus.

use std::ffi::CStr;
use std::os::raw::c_int;

use crate::card_row::{RowScroll, RowStyle, TileLabel};
use crate::icons::{self, Icon};
use crate::shield_rows::{ring_radius, ring_rect, CARD_H, CARD_RADIUS, CARD_W, CONTENT_X, RING_W};
use crate::{marquee, theme, Painter, Rect};
use plx_machine::machine::Measure;

// ---- the tabs -----------------------------------------------------------------------------------

/// The track's left edge, top and height: a full pill on its 64 height.
pub const TAB_TRACK_X: f32 = CONTENT_X;
pub const TAB_TRACK_Y: f32 = 32.0;
pub const TAB_TRACK_H: f32 = 64.0;
/// The pills stand 8 inside the track on every side.
pub const TAB_INSET: f32 = 8.0;
pub const TAB_PILL_H: f32 = TAB_TRACK_H - 2.0 * TAB_INSET;
/// A pill is its label plus 16 each side; pills stand 16 apart.
pub const TAB_PAD: f32 = 16.0;
pub const TAB_GAP: f32 = 16.0;
/// The selected tab's outline.
pub const TAB_RING_W: f32 = 2.0;
/// The labels' type rung.
pub const TAB_SIZE: c_int = theme::size::LABEL;

/// The pills for labels `widths` wide, in DOCUMENT space (the page moves them with its scroll).
pub fn tab_pills(widths: &[f32]) -> Vec<Rect> {
    let mut x = TAB_TRACK_X + TAB_INSET;
    widths
        .iter()
        .map(|w| {
            let r = Rect::new(x, TAB_TRACK_Y + TAB_INSET, w + 2.0 * TAB_PAD, TAB_PILL_H);
            x += r.w + TAB_GAP;
            r
        })
        .collect()
}

/// The track around `pills`: 8 out from the first and the last.
pub fn tab_track(pills: &[Rect]) -> Option<Rect> {
    let (first, last) = (pills.first()?, pills.last()?);
    let x = first.x - TAB_INSET;
    Some(Rect::new(x, first.y - TAB_INSET, last.x + last.w + TAB_INSET - x, TAB_TRACK_H))
}

/// How a tab is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabState {
    Idle,
    /// The page on view, while focus is elsewhere: an outline round a white label.
    Selected,
    /// The remote is on it: a white plate with black ink.
    Focused,
}

/// The track under `pills` (screen space), drawn once before the tabs.
pub fn draw_track(p: Painter, pills: &[Rect]) {
    if let Some(track) = tab_track(pills) {
        p.rect(track, track.h * 0.5, theme::SHIELD_TAB_TRACK, theme::SHIELD_TAB_TRACK, 0.0);
    }
}

/// One tab: `label` in its pill `r` (screen space) in `state`.
pub fn draw_tab(p: Painter, r: Rect, label: &CStr, state: TabState) {
    let ink = match state {
        TabState::Focused => {
            p.rect(r, r.h * 0.5, theme::SHIELD_FOCUS_FILL, theme::SHIELD_FOCUS_FILL, 0.0);
            theme::SHIELD_FOCUS_INK
        }
        TabState::Selected => {
            p.rring(r, r.h * 0.5, TAB_RING_W, theme::SHIELD_TAB_SELECTED_RING);
            theme::SHIELD_TAB_INK
        }
        TabState::Idle => theme::SHIELD_TAB_IDLE_INK,
    };
    let ty = plx_gfx::text::text_vcenter_y(TAB_SIZE, 0, r.cy());
    p.text(label.as_ptr(), r.x + TAB_PAD, ty, TAB_SIZE, ink, 0, 0);
}

// ---- the Browse controls ------------------------------------------------------------------------

/// The air between the tab track and the first control.
pub const CONTROLS_GAP: f32 = 24.0;
/// A control's height (a full pill, the tab pills' line), its padding and the gap between items.
pub const CHIP_H: f32 = TAB_PILL_H;
pub const CHIP_PAD: f32 = 16.0;
pub const CHIP_GAP: f32 = 16.0;
/// A chip's leading glyph and the air between it and the label.
pub const CHIP_GLYPH: f32 = 24.0;
pub const CHIP_GLYPH_GAP: f32 = 12.0;
/// The labels' type rung, and the quieter count's.
pub const CHIP_SIZE: c_int = theme::size::LABEL;
pub const COUNT_SIZE: c_int = theme::size::CAPTION;
/// The count's dark box: 32 tall, centred on the line, its figures 8 in from each side.
pub const COUNT_H: f32 = 32.0;
pub const COUNT_PAD: f32 = 8.0;
pub const COUNT_RADIUS: f32 = 6.0;
/// The round chip's glyph.
pub const ROUND_GLYPH: f32 = 24.0;

/// One control on the line, measured: what [`controls`] lays out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    /// A chip whose label is `w` wide, with a leading glyph or not.
    Chip { w: f32, glyph: bool },
    /// The dark item-count box around figures `w` wide.
    Count { w: f32 },
    /// The round icon chip.
    Round,
}

/// The controls' rects in DOCUMENT space, from [`CONTROLS_GAP`] after the tab track ending at
/// `track_right`, every item [`CHIP_GAP`] after the last, the count box centred on the line.
pub fn controls(track_right: f32, items: &[Control]) -> Vec<Rect> {
    let y = TAB_TRACK_Y + TAB_INSET;
    let mut x = track_right + CONTROLS_GAP;
    items
        .iter()
        .map(|item| {
            let r = match *item {
                Control::Chip { w, glyph } => {
                    let lead = if glyph { CHIP_GLYPH + CHIP_GLYPH_GAP } else { 0.0 };
                    Rect::new(x, y, w + lead + 2.0 * CHIP_PAD, CHIP_H)
                }
                Control::Count { w } => Rect::new(x, y + (CHIP_H - COUNT_H) * 0.5, w + 2.0 * COUNT_PAD, COUNT_H),
                Control::Round => Rect::new(x, y, CHIP_H, CHIP_H),
            };
            x += r.w + CHIP_GAP;
            r
        })
        .collect()
}

/// A chip in `r`: its plate (white when focused), an optional leading glyph and its label.
pub fn draw_chip(p: Painter, r: Rect, label: &CStr, glyph: Option<Icon>, focused: bool) {
    let (fill, ink) = if focused {
        (theme::SHIELD_FOCUS_FILL, theme::SHIELD_FOCUS_INK)
    } else {
        (theme::SHIELD_CHIP_FILL, theme::SHIELD_TAB_INK)
    };
    p.rect(r, r.h * 0.5, fill, fill, 0.0);
    let mut x = r.x + CHIP_PAD;
    if let Some(glyph) = glyph {
        icons::draw(p, glyph, Rect::new(x, r.cy() - CHIP_GLYPH * 0.5, CHIP_GLYPH, CHIP_GLYPH), ink);
        x += CHIP_GLYPH + CHIP_GLYPH_GAP;
    }
    let ty = plx_gfx::text::text_vcenter_y(CHIP_SIZE, 0, r.cy());
    p.text(label.as_ptr(), x, ty, CHIP_SIZE, ink, 0, 0);
}

/// The item count in its dark box `r`.
pub fn draw_count(p: Painter, r: Rect, figures: &CStr) {
    p.rect(r, COUNT_RADIUS, theme::SHIELD_COUNT_FILL, theme::SHIELD_COUNT_FILL, 0.0);
    let ty = plx_gfx::text::text_vcenter_y(COUNT_SIZE, 0, r.cy());
    p.text(figures.as_ptr(), r.x + COUNT_PAD, ty, COUNT_SIZE, theme::SHIELD_COUNT_INK, 0, 0);
}

/// The round icon chip in `r`.
pub fn draw_round(p: Painter, r: Rect, glyph: Icon, focused: bool) {
    let (fill, ink) = if focused {
        (theme::SHIELD_FOCUS_FILL, theme::SHIELD_FOCUS_INK)
    } else {
        (theme::SHIELD_CHIP_FILL, theme::SHIELD_TAB_INK)
    };
    p.rect(r, r.h * 0.5, fill, fill, 0.0);
    let g = ROUND_GLYPH;
    icons::draw(p, glyph, Rect::new(r.cx() - g * 0.5, r.cy() - g * 0.5, g, g), ink);
}

// ---- the captioned grid -------------------------------------------------------------------------

/// Where the content under the line of controls starts: the grid's first card top, the first tile
/// row's top.
pub const CONTENT_TOP: f32 = 140.0;
/// Six posters a row: x = 127, 410, 692, 975, 1258, 1540 (the last ends at 1780).
pub const GRID_COLS: usize = 6;
pub const GRID_LAST_X: f32 = 1540.0;
pub const GRID_PITCH_X: f32 = (GRID_LAST_X - CONTENT_X) / (GRID_COLS as f32 - 1.0);
pub const GRID_GAP: f32 = GRID_PITCH_X - CARD_W;
/// The band under every row's cards: the caption and the air down to the next row.
pub const GRID_CAPTION_BAND: f32 = 100.0;
/// Row to row.
pub const GRID_ROW_PITCH: f32 = CARD_H + GRID_CAPTION_BAND;
/// The caption: a title box 32 tall 12 under the card, a second line 24 tall 44 under it.
pub const CAPTION_TITLE_DY: f32 = 12.0;
pub const CAPTION_TITLE_H: f32 = 32.0;
pub const CAPTION_SUB_DY: f32 = 44.0;
pub const CAPTION_SUB_H: f32 = 24.0;
/// How far under a card's bottom its caption reaches: what a grid keeps on screen for it.
pub const CAPTION_REACH: f32 = CAPTION_SUB_DY + CAPTION_SUB_H;
pub const CAPTION_TITLE_SIZE: c_int = theme::size::LABEL;
pub const CAPTION_SUB_SIZE: c_int = theme::size::CAPTION;

/// **The Browse grid's cell**: the Shield poster, on the grid's column pitch, revealed like a grid
/// row rather than held in a fixed slot.
pub const GRID: RowStyle = RowStyle { gap: GRID_GAP, scroll: RowScroll::Reveal, ..crate::shield_rows::POSTER };

thread_local! {
    /// The focused caption's marquee clock: one focused card at a time on a Shield grid.
    static CAPTION_CLOCK: marquee::Clock = const { marquee::Clock::new() };
}

/// **A grid card's caption** under its DRAWN rect `card` (popped by `s`): the title box 12 under it
/// and the second line 44 under it, each centred on the card and as wide as the resting card. An
/// unfocused line that does not fit ends in an ellipsis; a focused one glides.
pub fn draw_caption(p: Painter, card: Rect, s: f32, label: &TileLabel, focused: bool, measure: &dyn Measure) {
    let w = card.w / s.max(0.01);
    let bottom = card.y + card.h;
    let lines = [
        (label.title.as_deref(), CAPTION_TITLE_DY, CAPTION_TITLE_H, CAPTION_TITLE_SIZE, theme::SHIELD_CAPTION_TITLE),
        (label.caption.as_deref(), CAPTION_SUB_DY, CAPTION_SUB_H, CAPTION_SUB_SIZE, theme::SHIELD_CAPTION_SUB),
    ];
    let widths = lines.map(|(text, _, _, size, _)| text.map_or(0.0, |t| measure.width(t, size, false)));
    let over = |i: usize| widths[i] > w;
    let block = focused
        .then(|| {
            let run = |i: usize| lines[i].0.map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
            marquee::Block::of((&run(0), over(0).then_some(widths[0])), (&run(1), over(1).then_some(widths[1])))
        })
        .flatten();
    if focused && block.is_none() {
        CAPTION_CLOCK.with(|c| c.release());
    }
    for (i, (text, dy, h, size, ink)) in lines.into_iter().enumerate() {
        let Some(text) = text else { continue };
        let window = Rect::new(card.cx() - w * 0.5, bottom + dy, w, h);
        let ty = plx_gfx::text::text_vcenter_y(size, 0, window.cy());
        match block.as_ref().filter(|_| over(i)) {
            Some(block) => CAPTION_CLOCK.with(|clock| {
                let glide = Rect::new(window.x, window.y - 4.0, window.w, window.h + 8.0);
                marquee::TITLE.glide_in(clock, p, &block.key, widths[i], block.cycle_w, glide, false, |dx| {
                    p.text(text.as_ptr(), window.x + dx, ty, size, ink, 0, 0);
                });
            }),
            None => {
                let fit = measure.fit_line(&text.to_string_lossy(), w, size, false);
                p.text(fit.as_ptr(), window.cx(), ty, size, ink, 1, 0);
            }
        }
    }
}

// ---- the Categories tiles -----------------------------------------------------------------------

pub const TILE_W: f32 = 376.0;
pub const TILE_H: f32 = 212.0;
pub const TILE_COLS: usize = 4;
/// Four columns at x 127, 551, 975, 1399 (48 apart); rows 312 apart (100 between them).
pub const TILE_PITCH_X: f32 = 424.0;
pub const TILE_PITCH_Y: f32 = 312.0;
/// The focused tile's pop: 376 to about 390 across.
pub const TILE_FOCUS_SCALE: f32 = 390.0 / TILE_W;
/// The genre's name.
pub const TILE_SIZE: c_int = theme::size::HEADLINE;
/// The air either side of a tile's name.
pub const TILE_PAD: f32 = 24.0;
/// Where a scrolled page holds the focused row: the second row's place, so the row above shows.
pub const TILE_FOCUS_ROW_Y: f32 = CONTENT_TOP + TILE_PITCH_Y;

/// Tile `index`'s resting rect in DOCUMENT space.
pub fn tile_rect(index: usize) -> Rect {
    let (row, col) = (index / TILE_COLS, index % TILE_COLS);
    Rect::new(CONTENT_X + col as f32 * TILE_PITCH_X, CONTENT_TOP + row as f32 * TILE_PITCH_Y, TILE_W, TILE_H)
}

/// The scroll that shows tile `index`'s row: 0 for the first two rows, else the row held at
/// [`TILE_FOCUS_ROW_Y`], never past the last row of `n` tiles resting on the screen's bottom margin.
pub fn tile_scroll(index: usize, n: usize) -> f32 {
    let rows = n.div_ceil(TILE_COLS).max(1);
    let doc_bottom = CONTENT_TOP + (rows - 1) as f32 * TILE_PITCH_Y + TILE_H + crate::consts::MARGIN_Y;
    let max = (doc_bottom - crate::consts::SCR_H).max(0.0);
    (tile_rect(index).y - TILE_FOCUS_ROW_Y).clamp(0.0, max)
}

/// The wash tile `index` wears: the palette's in turn, so neighbours never share one.
pub fn tile_tint(index: usize) -> [f32; 4] {
    theme::SHIELD_CATEGORY_TINTS[index % theme::SHIELD_CATEGORY_TINTS.len()]
}

/// **A genre tile** at its drawn rect `r` (popped by `s` when focused): the wash, the name centred
/// (server text: it ends in an ellipsis when it does not fit, and glides when focused), and the
/// card's ring on focus.
pub fn draw_tile(p: Painter, r: Rect, s: f32, name: &str, tint: [f32; 4], focused: bool, measure: &dyn Measure) {
    let rad = CARD_RADIUS * s;
    p.rect(r, rad, tint, tint, 0.0);
    let room = r.w - 2.0 * TILE_PAD;
    let ty = plx_gfx::text::text_vcenter_y(TILE_SIZE, 1, r.cy());
    let w = measure.width_str(name, TILE_SIZE, true);
    if focused && w > room {
        let text = std::ffi::CString::new(name).unwrap_or_default();
        let window = Rect::new(r.x + TILE_PAD, r.cy() - TILE_PAD * 2.0, room, TILE_PAD * 4.0);
        CAPTION_CLOCK.with(|clock| {
            marquee::TITLE.glide(clock, p, name, w, window, false, |dx| {
                p.text(text.as_ptr(), window.x + dx, ty, TILE_SIZE, theme::SHIELD_TILE_INK, 0, 1);
            });
        });
    } else {
        let fit = measure.fit_line(name, room, TILE_SIZE, true);
        p.text(fit.as_ptr(), r.cx(), ty, TILE_SIZE, theme::SHIELD_TILE_INK, 1, 1);
    }
    if focused {
        p.rring(ring_rect(r), ring_radius(rad), RING_W, theme::SHIELD_RING);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Recommended" 163, "Browse" 80, "Categories" 116 wide make pills at x 135 (195 wide), 346
    /// (112) and 474 (148), y 40, 48 tall, in a track 127..630 at y 32.
    #[test]
    fn the_tab_pills_sit_where_they_were_measured() {
        let pills = tab_pills(&[163.0, 80.0, 116.0]);
        assert_eq!(pills, vec![
            Rect::new(135.0, 40.0, 195.0, 48.0),
            Rect::new(346.0, 40.0, 112.0, 48.0),
            Rect::new(474.0, 40.0, 148.0, 48.0),
        ]);
        let track = tab_track(&pills).unwrap();
        assert_eq!(track, Rect::new(127.0, 32.0, 503.0, 64.0));
        assert!(tab_pills(&[]).is_empty() && tab_track(&[]).is_none());
    }

    /// The controls stand on the tabs' line after the track: a glyph chip, the count box centred on
    /// the line, the round chip last, 16 apart.
    #[test]
    fn the_controls_follow_the_tabs_on_their_line() {
        let row = controls(630.0, &[Control::Chip { w: 60.0, glyph: true }, Control::Count { w: 90.0 }, Control::Round]);
        assert_eq!(row[0], Rect::new(654.0, 40.0, 60.0 + 24.0 + 12.0 + 32.0, 48.0));
        assert_eq!(row[1].x, row[0].x + row[0].w + CHIP_GAP);
        assert_eq!(row[1].cy(), row[0].cy(), "the count box sits on the line's centre");
        assert_eq!((row[2].w, row[2].h), (48.0, 48.0));
        assert!(row[2].x + row[2].w < crate::shield_nav::CLOCK_RIGHT - 400.0, "the line keeps clear of the clock");
    }

    /// Six columns from x 127 on a ~282.6 pitch to 1780, rows 460 apart, the caption's title at +12
    /// and its second line at +44 under a card, ending above the next row.
    #[test]
    fn the_grid_columns_rows_and_caption_are_the_measured_ones() {
        let xs: Vec<f32> = (0..GRID_COLS).map(|c| CONTENT_X + c as f32 * GRID_PITCH_X).collect();
        for (x, measured) in xs.iter().zip([127.0, 410.0, 692.0, 975.0, 1258.0, 1540.0]) {
            assert!((x - measured).abs() < 1.0, "column at {x} vs measured {measured}");
        }
        assert_eq!(GRID_LAST_X + CARD_W, 1780.0);
        assert_eq!(GRID_ROW_PITCH, 460.0);
        assert!(CAPTION_REACH < GRID_CAPTION_BAND, "a caption ends above the next row");
        assert_eq!((GRID.w, GRID.h, GRID.margin_x), (CARD_W, CARD_H, CONTENT_X));
        assert_eq!(GRID.treatment, crate::card_row::Treatment::Ring);
        let geom = crate::poster_grid::Geom::of(GRID_COLS, CONTENT_X, &GRID);
        assert_eq!(geom.pitch(), GRID_ROW_PITCH, "a ring grid keeps its caption band under every row");
        let standard = crate::poster_grid::Geom::of(GRID_COLS, crate::consts::MARGIN_X, &RowStyle::HOME);
        assert!(!standard.ring && standard.pitch() < GRID_ROW_PITCH, "a Standard grid keeps its own pitch");
    }

    /// Four columns at 127, 551, 975, 1399; rows 312 apart from the content top; 376x212 tiles; a
    /// long list holds the focused row on the second row's line and never scrolls past its end.
    #[test]
    fn the_category_tiles_sit_on_the_measured_pitch() {
        let xs: Vec<f32> = (0..4).map(|i| tile_rect(i).x).collect();
        assert_eq!(xs, [127.0, 551.0, 975.0, 1399.0]);
        assert_eq!(tile_rect(4).y - tile_rect(0).y, 312.0);
        assert_eq!((tile_rect(5).w, tile_rect(5).h), (376.0, 212.0));
        assert!((tile_rect(0).scaled(TILE_FOCUS_SCALE).w - 390.0).abs() < 0.01);
        assert_eq!(tile_scroll(5, 40), 0.0, "the second row needs no scroll");
        assert_eq!(tile_rect(12).y - tile_scroll(12, 40), TILE_FOCUS_ROW_Y);
        assert_eq!(tile_scroll(0, 3), 0.0);
        let last = tile_scroll(39, 40);
        assert!(tile_rect(39).y + TILE_H - last <= crate::consts::SCR_H);
        assert_ne!(tile_tint(0), tile_tint(1), "neighbours never share a wash");
    }

    /// Every wash carries the tile's white bold name above the 3:1 large-text floor.
    #[test]
    fn every_category_tint_carries_white_type() {
        for tint in theme::SHIELD_CATEGORY_TINTS {
            let ratio = crate::widgets::contrast(theme::SHIELD_TILE_INK, tint);
            assert!(ratio >= 3.0, "{tint:?}: {ratio:.2}:1");
        }
    }
}
