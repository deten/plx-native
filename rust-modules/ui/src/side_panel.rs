//! **The Shield layout's right-side panel**: the one presentation the layout gives a menu (an item's
//! hold menu, the Library's Sort & Filter and Library options, the Watchlist's Sort & Filter). The
//! panel stands at a fixed frame on the right over the page's dim, opaque black with a hairline
//! border; the page keeps its geometry under it (nothing reflows). Geometry and paint only: this
//! module reads no setting, and what a row does is the menu's. A Standard menu keeps its popover.
//!
//! It lays out and paints the SAME rows a menu's [`TableView`] holds, so a menu keeps one
//! description of its rows (labels, check marks, switches, values, leading and trailing glyphs,
//! separators, notes, dimmed groups) and only its presentation follows the layout: full-width pill
//! rows on a 72 pitch (76 for a list of leading glyphs), the focused row a white plate with black
//! ink, the current choice's check or the row's own trailing glyph at the trailing edge, a later
//! section under its own grey title, and a list taller than the frame moving as a whole so the
//! focused row stays inside it ([`scroll_for_sel`]), cut at the list window.
//!
//! Row indexing is the table's own (every row of every section in order, separators and notes
//! included, headers not), so a menu's form keys resolve to the same index in either presentation.
//! Every number is measured off the Plex app on Android TV at 1920x1080, this app's logical space.

use std::os::raw::c_int;

use crate::icons::{self, Icon};
use crate::table::{Row, Section, TableView};
use crate::{marquee, theme, Painter, Rect};
use plx_machine::machine::Measure;

/// The panel's fixed frame: 640 wide, its right edge 32 in from the screen's, 32 in from the top
/// and the bottom.
pub const PANEL: Rect = Rect::new(1248.0, 32.0, 640.0, 1016.0);
pub const PANEL_RADIUS: f32 = 16.0;
pub const PANEL_EDGE_W: f32 = 2.0;
/// The title's box: 66 in from the panel's left, 48 tall at y 98.
pub const TITLE: Rect = Rect::new(1314.0, 98.0, 508.0, 48.0);
pub const TITLE_SIZE: c_int = theme::size::HEADLINE;
/// The row column (the focused plate's span).
pub const ITEM_X: f32 = 1314.0;
pub const ITEM_W: f32 = 508.0;
/// Where the list starts under a title, and in a panel with none.
pub const LIST_TOP: f32 = 210.0;
pub const LIST_TOP_UNTITLED: f32 = PANEL.y + 66.0;
/// The lowest a row's bottom may sit before the list moves: 34 above the frame's bottom.
pub const LIST_BOTTOM: f32 = PANEL.y + PANEL.h - 34.0;
/// A row (64 tall; 96 with a second line), and the gap under it: a 72 pitch.
pub const ITEM_H: f32 = 64.0;
pub const ITEM_H_TALL: f32 = 96.0;
pub const ITEM_GAP: f32 = 8.0;
/// A list of leading glyphs breathes a little more: a 76 pitch.
pub const ITEM_GAP_GLYPHS: f32 = 12.0;
/// A separator's hairline.
pub const SEP_H: f32 = 2.0;
/// A later section's title: 32 tall, 16 under the row above, 8 above its first row.
pub const GROUP_H: f32 = 32.0;
pub const GROUP_AIR: f32 = 16.0;
/// The label 24 into the plate; a leading glyph there with its label 8 after it; the trailing mark
/// or value 24 in from the plate's right end, 12 between them.
pub const LABEL_INSET: f32 = 24.0;
pub const GLYPH: f32 = 32.0;
pub const GLYPH_LABEL_GAP: f32 = 8.0;
pub const TRAIL_INSET: f32 = 24.0;
pub const TRAIL_GLYPH: f32 = 28.0;
pub const TRAIL_GAP: f32 = 12.0;
/// A row's label, its second line, its trailing value and a section's title.
pub const LABEL_SIZE: c_int = theme::size::LABEL;
pub const DETAIL_SIZE: c_int = theme::size::CAPTION;
pub const VALUE_SIZE: c_int = theme::size::CAPTION;
pub const GROUP_SIZE: c_int = theme::size::CAPTION;
/// The dimmed row's or section's share of the ink.
pub const DIM_ALPHA: f32 = 0.5;

thread_local! {
    /// The focused row's marquee clock: one panel, and one focused row in it, at a time.
    static ROW_CLOCK: marquee::Clock = const { marquee::Clock::new() };
    /// ...and its second line's, which glides on its own clock when it is the one that does not fit (a disabled
    /// switch's reason: focus lands there so the viewer can read why).
    static DETAIL_CLOCK: marquee::Clock = const { marquee::Clock::new() };
}

/// What one line of the laid-out list is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Line {
    /// Table row `index`, `top`..`top + h` in document space.
    Row { index: usize, top: f32, h: f32 },
    /// Section `section`'s title.
    Group { section: usize, top: f32 },
}

/// The list's first line for a panel titled `title` (empty: no title).
pub fn list_top(title: &str) -> f32 {
    if title.is_empty() { LIST_TOP_UNTITLED } else { LIST_TOP }
}

/// **The list's layout** in DOCUMENT space (unscrolled screen y): every row of every section in
/// table order, a section's non-empty header as its group title, and the first section's header
/// left out when it is the panel's own `title` (a one-section menu names itself once).
pub fn lay_out(sections: &[Section], title: &str) -> Vec<Line> {
    let glyphs = sections.iter().flat_map(|s| &s.rows).any(|r| r.licon.is_some());
    let gap = if glyphs { ITEM_GAP_GLYPHS } else { ITEM_GAP };
    let mut out = Vec::new();
    let mut y = list_top(title);
    let mut index = 0;
    for (s, section) in sections.iter().enumerate() {
        if !section.header.is_empty() && !(s == 0 && section.header == title) {
            if !out.is_empty() {
                y += GROUP_AIR - gap;
            }
            out.push(Line::Group { section: s, top: y });
            y += GROUP_H + ITEM_GAP;
        }
        for row in &section.rows {
            let h = row_height(row);
            out.push(Line::Row { index, top: y, h });
            y += h + gap;
            index += 1;
        }
    }
    out
}

/// A row's height: a separator's hairline, a two-line row's (or a note's) tall plate, else the plate.
pub fn row_height(row: &Row) -> f32 {
    if row.sep && !row.is_note() {
        SEP_H
    } else if !row.detail.is_empty() || row.is_note() {
        ITEM_H_TALL
    } else {
        ITEM_H
    }
}

/// Where table row `index` lies in `lines`: `(top, h)` in document space.
pub fn row_span(lines: &[Line], index: usize) -> Option<(f32, f32)> {
    lines.iter().find_map(|line| match *line {
        Line::Row { index: i, top, h } if i == index => Some((top, h)),
        _ => None,
    })
}

/// **How far the list has moved up** with row `sel` focused: just far enough that the row's bottom
/// stays on [`LIST_BOTTOM`], 0 while it is already above it. A function of the focused row alone,
/// so the placement the focus engine reads and the paint of the same frame cannot disagree, and a
/// list that fits never moves.
pub fn scroll_for_sel(lines: &[Line], sel: i32) -> f32 {
    usize::try_from(sel).ok().and_then(|sel| row_span(lines, sel))
        .map_or(0.0, |(top, h)| (top + h - LIST_BOTTOM).max(0.0))
}

/// The window the list is cut to: from the title's foot (the frame's top inset with no title) to
/// the frame's inside bottom.
pub fn list_clip(title: &str) -> Rect {
    let top = if title.is_empty() { PANEL.y + PANEL_EDGE_W } else { TITLE.y + TITLE.h };
    Rect::new(PANEL.x + PANEL_EDGE_W, top, PANEL.w - 2.0 * PANEL_EDGE_W, PANEL.y + PANEL.h - PANEL_EDGE_W - top)
}

/// **Table row `index`'s plate in SCREEN space**, as [`draw`] paints it this frame: the panel's
/// one placement, for a menu's `Focusable::place` and its hit stops. `None` for an index the
/// table does not have.
pub fn row_rect(table: &TableView, title: &str, index: i32) -> Option<Rect> {
    let lines = lay_out(&table.sections, title);
    let scroll = scroll_for_sel(&lines, table.sel);
    let (top, h) = row_span(&lines, usize::try_from(index).ok()?)?;
    Some(Rect::new(ITEM_X, top - scroll, ITEM_W, h))
}

/// **The title a menu's panel wears when it names none of its own**: its first section's header,
/// else the table's drill-in title, else none.
pub fn default_title(table: &TableView) -> &str {
    table.sections.first().map(|s| s.header.as_str()).filter(|h| !h.is_empty())
        .or_else(|| table.title())
        .unwrap_or("")
}

/// **The panel**: its opaque ground and border, `title`, and `table`'s rows laid out and moved for
/// its focused row (`table.sel`; a table whose list is not focused draws no plate). `p` carries
/// the surface's appear.
pub fn draw(p: Painter, table: &TableView, title: &str, measure: &dyn Measure) {
    p.rect(PANEL, PANEL_RADIUS, theme::SIDE_PANEL_FILL, theme::SIDE_PANEL_FILL, 0.0);
    p.rring(PANEL, PANEL_RADIUS, PANEL_EDGE_W, theme::SIDE_PANEL_EDGE);
    if !title.is_empty() {
        let head = measure.fit_line(title, TITLE.w, TITLE_SIZE, true);
        let ty = plx_gfx::text::text_vcenter_y(TITLE_SIZE, 1, TITLE.cy());
        p.text(head.as_ptr(), TITLE.x, ty, TITLE_SIZE, theme::SIDE_PANEL_INK, 0, 1);
    }
    let lines = lay_out(&table.sections, title);
    let scroll = scroll_for_sel(&lines, table.sel);
    let focused = usize::try_from(table.sel).ok().filter(|_| table.list_focused);
    let clip = list_clip(title);
    let _clip = crate::screen::ClipScope::open_in(p, clip);
    let rows: Vec<(&Row, bool)> = table.sections.iter().flat_map(|s| s.rows.iter().map(move |r| (r, s.dim))).collect();
    for line in &lines {
        match *line {
            Line::Group { section, top } => {
                let y = top - scroll;
                if y + GROUP_H < clip.y || y > clip.y + clip.h {
                    continue;
                }
                let Some(section) = table.sections.get(section) else { continue };
                let text = measure.fit_line(&section.header, ITEM_W - LABEL_INSET, GROUP_SIZE, false);
                let ty = plx_gfx::text::text_vcenter_y(GROUP_SIZE, 0, y + GROUP_H * 0.5);
                let a = if section.dim { DIM_ALPHA } else { 1.0 };
                p.alpha(a).text(text.as_ptr(), ITEM_X + LABEL_INSET, ty, GROUP_SIZE, theme::SIDE_PANEL_VALUE_INK, 0, 0);
            }
            Line::Row { index, top, h } => {
                let r = Rect::new(ITEM_X, top - scroll, ITEM_W, h);
                if r.y + r.h < clip.y || r.y > clip.y + clip.h {
                    continue;
                }
                let Some(&(row, section_dim)) = rows.get(index) else { continue };
                let a = if row.dim || section_dim { DIM_ALPHA } else { 1.0 };
                draw_row(p.alpha(a), r, row, focused == Some(index), measure);
            }
        }
    }
    if focused.is_none() {
        ROW_CLOCK.with(|c| c.release());
        DETAIL_CLOCK.with(|c| c.release());
    }
}

/// **The app-owned words of a panel that would not fit as [`draw`] lays them out**, measured by `measure` with the
/// fit tests' [`crate::fit::HEADROOM`]: the title, a section's title, and each row's label (beside its value, which
/// takes what it measures up to half the room, as the paint gives it), its second line and a switch's On/Off word. A
/// value the row reads out (a track's name) is the row's data and may elide; the words around it may not. A second
/// line that is a long reason (it glides when its row is focused) is reported like any other: a caller that accepts
/// the glide for it leaves out the `second line` findings. Each finding is prefixed with `tag`.
#[cfg(any(test, feature = "test-support"))]
pub fn fit_failures(table: &TableView, title: &str, measure: &dyn Measure, tag: &str) -> Vec<String> {
    let head = crate::fit::HEADROOM;
    let mut out = Vec::new();
    let mut over = |what: &str, text: &str, size: c_int, bold: bool, room: f32| {
        let w = measure.width_str(text, size, bold);
        if w > room * head {
            out.push(format!("{tag}: {what} {text:?} is {w:.0} in {room:.0}"));
        }
    };
    if !title.is_empty() {
        over("title", title, TITLE_SIZE, true, TITLE.w);
    }
    for section in &table.sections {
        if !section.header.is_empty() && section.header != title {
            over("section", &section.header, GROUP_SIZE, false, ITEM_W - LABEL_INSET);
        }
        for row in &section.rows {
            if row.sep && !row.is_note() {
                continue;
            }
            if row.is_note() {
                over("note", &row.label, DETAIL_SIZE, false, ITEM_W - 2.0 * LABEL_INSET);
                continue;
            }
            let mut right = ITEM_W - TRAIL_INSET;
            if row.ticon.is_some() || row.checked {
                right -= TRAIL_GLYPH + TRAIL_GAP;
            }
            let mut x = LABEL_INSET;
            if row.licon.is_some() && !row.checked {
                x += GLYPH + GLYPH_LABEL_GAP;
            }
            if let Some(value) = row.readout() {
                let room = value_room(right - x, measure.width_str(&row.label, LABEL_SIZE, false));
                if row.value.is_none() {
                    over("switch word", value, VALUE_SIZE, false, room);
                }
                right -= measure.width_str(value, VALUE_SIZE, false).min(room) + TRAIL_GAP;
            }
            over("label", &row.label, LABEL_SIZE, false, (right - x).max(0.0));
            if !row.detail.is_empty() {
                over("second line", &row.detail, DETAIL_SIZE, false, (ITEM_W - TRAIL_INSET - x).max(0.0));
            }
        }
    }
    out
}

/// The room a row's value word has, `span` wide between its leading and trailing glyphs: all that its
/// label (`label_w`) and the gap leave, and never less than half the span, where a long label ends in an
/// ellipsis instead ("English (AAC Stereo)" whole beside Audio, as the Android TV app shows it).
fn value_room(span: f32, label_w: f32) -> f32 {
    (span - label_w - TRAIL_GAP).max(span * 0.5).max(0.0)
}

/// One row in its plate `r`.
fn draw_row(p: Painter, r: Rect, row: &Row, focused: bool, measure: &dyn Measure) {
    if row.sep && !row.is_note() {
        p.rect(Rect::new(r.x, r.y, r.w, SEP_H), 0.0, theme::SIDE_PANEL_EDGE, theme::SIDE_PANEL_EDGE, 0.0);
        return;
    }
    if row.is_note() {
        let text = measure.fit_line(&row.label, r.w - 2.0 * LABEL_INSET, DETAIL_SIZE, false);
        let ty = plx_gfx::text::text_vcenter_y(DETAIL_SIZE, 0, r.cy());
        p.text(text.as_ptr(), r.x + LABEL_INSET, ty, DETAIL_SIZE, theme::SIDE_PANEL_VALUE_INK, 0, 0);
        return;
    }
    let (ink, value_ink) = if focused {
        p.rect(r, ITEM_H * 0.5, theme::SIDE_PANEL_FOCUS_FILL, theme::SIDE_PANEL_FOCUS_FILL, 0.0);
        (theme::SIDE_PANEL_FOCUS_INK, theme::SIDE_PANEL_VALUE_FOCUS_INK)
    } else {
        (theme::SIDE_PANEL_INK, theme::SIDE_PANEL_VALUE_INK)
    };
    // the trailing edge, right to left: the row's own glyph (a sort's direction, a drill-in
    // chevron) or the current choice's check, then the value word
    let line_cy = if row.detail.is_empty() { r.cy() } else { r.y + ITEM_H * 0.5 };
    let mut right = r.x + r.w - TRAIL_INSET;
    if let Some(glyph) = row.ticon.or(row.checked.then_some(Icon::Check)) {
        icons::draw(p, glyph, Rect::new(right - TRAIL_GLYPH, line_cy - TRAIL_GLYPH * 0.5, TRAIL_GLYPH, TRAIL_GLYPH), ink);
        right -= TRAIL_GLYPH + TRAIL_GAP;
    }
    let mut x = r.x + LABEL_INSET;
    if let Some(glyph) = row.licon.filter(|_| !row.checked) {
        icons::draw(p, glyph, Rect::new(x, line_cy - GLYPH * 0.5, GLYPH, GLYPH), ink);
        x += GLYPH + GLYPH_LABEL_GAP;
    }
    if let Some(value) = row.readout() {
        let room = value_room(right - x, measure.width_str(&row.label, LABEL_SIZE, false));
        let (text, w) = measure.fit_line_measured(value, room, VALUE_SIZE, false);
        let ty = plx_gfx::text::text_vcenter_y(VALUE_SIZE, 0, line_cy);
        p.text(text.as_ptr(), right, ty, VALUE_SIZE, value_ink, 2, 0);
        right -= w + TRAIL_GAP;
    }
    let room = (right - x).max(0.0);
    let ty = plx_gfx::text::text_vcenter_y(LABEL_SIZE, 0, line_cy);
    let label_w = measure.width_str(&row.label, LABEL_SIZE, false);
    if focused && label_w > room {
        // focused text that does not fit glides rather than ending in an ellipsis
        let label = std::ffi::CString::new(row.label.as_str()).unwrap_or_default();
        let window = Rect::new(x, line_cy - ITEM_H * 0.5, room, ITEM_H);
        ROW_CLOCK.with(|clock| {
            marquee::ROW.glide(clock, p, &row.label, label_w, window, false, |dx| {
                p.text(label.as_ptr(), x + dx, ty, LABEL_SIZE, ink, 0, 0);
            });
        });
    } else {
        if focused {
            ROW_CLOCK.with(|c| c.release());
        }
        let label = measure.fit_line(&row.label, room, LABEL_SIZE, false);
        p.text(label.as_ptr(), x, ty, LABEL_SIZE, ink, 0, 0);
    }
    if !row.detail.is_empty() {
        let room = (r.x + r.w - TRAIL_INSET - x).max(0.0);
        let dy = plx_gfx::text::text_vcenter_y(DETAIL_SIZE, 0, r.y + ITEM_H + (r.h - ITEM_H) * 0.25);
        let detail_w = measure.width_str(&row.detail, DETAIL_SIZE, false);
        if focused && detail_w > room {
            // the focused row's second line glides as its label does, so a long reason reads whole
            let detail = std::ffi::CString::new(row.detail.as_str()).unwrap_or_default();
            let window = Rect::new(x, r.y + ITEM_H - GROUP_AIR, room, r.h - ITEM_H + GROUP_AIR);
            DETAIL_CLOCK.with(|clock| {
                marquee::ROW.glide(clock, p, &row.detail, detail_w, window, false, |dx| {
                    p.text(detail.as_ptr(), x + dx, dy, DETAIL_SIZE, value_ink, 0, 0);
                });
            });
        } else {
            if focused {
                DETAIL_CLOCK.with(|c| c.release());
            }
            let detail = measure.fit_line(&row.detail, room, DETAIL_SIZE, false);
            p.text(detail.as_ptr(), x, dy, DETAIL_SIZE, value_ink, 0, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sort_like(n: usize) -> Vec<Section> {
        let mut s = Section::new("Sort by");
        for i in 0..n {
            s = s.row(Row::new(format!("Sort {i}")).checked(i == 0));
        }
        vec![s]
    }

    /// A table holding `sections` with `sel` focused. A table's springs report to the process-wide
    /// present gate, so every test that builds one holds the test lock.
    fn table(sections: Vec<Section>, sel: i32) -> TableView {
        let mut t = TableView::new();
        t.sections = sections;
        t.sel = sel;
        t
    }

    /// The measured frame: 640x1016 at x 1248, the title at 1314,98, the first row at 210 on a 72
    /// pitch, each plate 508x64 at x 1314, the eleventh at 930.
    #[test]
    fn the_panel_and_its_rows_are_the_measured_ones() {
        let _g = plx_base::testlock::serial();
        assert_eq!((PANEL.x + PANEL.w, PANEL.y + PANEL.h), (1888.0, 1048.0));
        assert_eq!(TITLE.x - PANEL.x, 66.0);
        let lines = lay_out(&sort_like(11), "Sort by");
        assert_eq!(lines.len(), 11, "a one-section menu names itself once: no group title");
        let t = table(sort_like(11), 0);
        assert_eq!(row_rect(&t, "Sort by", 0), Some(Rect::new(1314.0, 210.0, 508.0, 64.0)));
        assert_eq!(row_rect(&t, "Sort by", 1).unwrap().y, 282.0);
        assert_eq!(row_rect(&t, "Sort by", 10).unwrap().y, 930.0);
        assert_eq!(row_rect(&t, "Sort by", 11), None);
        assert_eq!(ITEM_X + ITEM_W - TRAIL_INSET, 1798.0, "the trailing mark ends at 1798");
    }

    /// A list of leading glyphs keeps the 76 pitch (an item's hold menu).
    #[test]
    fn a_list_of_glyphs_breathes_on_a_76_pitch() {
        let _g = plx_base::testlock::serial();
        let s = Section::new("").row(Row::new("Play").licon(Icon::Play)).row(Row::new("Info").licon(Icon::Info));
        let t = table(vec![s], 0);
        assert_eq!(row_rect(&t, "A title", 1).unwrap().y - row_rect(&t, "A title", 0).unwrap().y, 76.0);
        let untitled = row_rect(&t, "", 0).unwrap();
        assert_eq!(untitled.y, LIST_TOP_UNTITLED, "a panel with no title starts its list near the top");
    }

    /// A hairline between groups of rows, and a later section titled in its own group 16 under the
    /// row above it, with its two-line row on the tall plate.
    #[test]
    fn separators_and_later_groups_keep_the_measured_air() {
        let mut s = Section::new("Filter by");
        for i in 0..9 {
            s = s.row(Row::new(format!("F{i}")));
        }
        s = s.row(Row::separator()).row(Row::new("Genre"));
        let later = Section::new("Server").row(Row::new("Movies").detail("12 films"));
        let lines = lay_out(&[s, later], "Filter by");
        assert_eq!(row_span(&lines, 8), Some((786.0, ITEM_H)));
        assert_eq!(row_span(&lines, 9), Some((858.0, SEP_H)));
        assert_eq!(row_span(&lines, 10), Some((868.0, ITEM_H)));
        let group = lines.iter().find_map(|l| match l { Line::Group { top, .. } => Some(*top), _ => None }).unwrap();
        assert_eq!(group, 868.0 + 64.0 + GROUP_AIR);
        assert_eq!(row_span(&lines, 11), Some((group + GROUP_H + ITEM_GAP, ITEM_H_TALL)));
    }

    /// A long list moves just enough to keep the focused row inside the window, and back to the top
    /// for a row that fits; every placed row of the focused one is the drawn one.
    #[test]
    fn a_long_list_moves_with_its_focused_row() {
        let _g = plx_base::testlock::serial();
        let lines = lay_out(&sort_like(30), "Sort by");
        let (top, h) = row_span(&lines, 20).unwrap();
        let s = scroll_for_sel(&lines, 20);
        assert_eq!(top + h - s, LIST_BOTTOM);
        assert_eq!(scroll_for_sel(&lines, 5), 0.0, "a row already in view moves nothing");
        assert_eq!(scroll_for_sel(&lines, -1), 0.0, "no focused row: the list rests at its top");
        let t = table(sort_like(30), 20);
        let r = row_rect(&t, "Sort by", 20).unwrap();
        assert_eq!(r.y + r.h, LIST_BOTTOM);
        assert!(list_clip("Sort by").y >= TITLE.y + TITLE.h);
        assert!(list_clip("").y < LIST_TOP_UNTITLED);
    }

    /// The panel's title: the caller's, else its first section's header, else none.
    /// A value word takes what its label leaves, so a track's full name stands whole beside a short
    /// label; beside a label that wants the row it still keeps half.
    #[test]
    fn a_value_takes_what_its_label_leaves() {
        let span = ITEM_W - LABEL_INSET - TRAIL_INSET;
        assert_eq!(value_room(span, 60.0), span - 60.0 - TRAIL_GAP);
        assert_eq!(value_room(span, span), span * 0.5);
        assert!(value_room(span, 60.0) > 300.0, "room for English (TrueHD 7.1 Atmos) beside Audio");
    }

    #[test]
    fn the_default_title_is_the_first_section_header() {
        let _g = plx_base::testlock::serial();
        assert_eq!(default_title(&table(sort_like(2), 0)), "Sort by");
        assert_eq!(default_title(&table(vec![Section::new("").row(Row::new("Play"))], 0)), "");
    }

    /// Every ink on the black ground and on the white plate reads at the 4.5:1 floor.
    #[test]
    fn the_panel_inks_carry_their_text() {
        for (ink, ground) in [
            (theme::SIDE_PANEL_INK, theme::SIDE_PANEL_FILL),
            (theme::SIDE_PANEL_VALUE_INK, theme::SIDE_PANEL_FILL),
            (theme::SIDE_PANEL_FOCUS_INK, theme::SIDE_PANEL_FOCUS_FILL),
        ] {
            let ratio = crate::widgets::contrast(ink, ground);
            assert!(ratio >= 4.5, "{ink:?} on {ground:?}: {ratio:.2}:1");
        }
    }
}
