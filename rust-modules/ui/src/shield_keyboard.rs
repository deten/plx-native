//! **The Shield layout's on-screen keyboard**: a board of rounded keys a page stands in a column of
//! its own (Search's, SHIELD-LAYOUT-SPEC 8.1) and types through its own edit path. Reusable: the
//! page hands it the element range and the group its keys take ([`Keyboard`]), asks it the focus
//! questions about those elements (the walk, where a key stands, the key a move in lands on), and
//! turns a pressed key's [`KeyFace`] into the edit it already applies for the television's keyboard.
//! What is typed, where the result shows and what lies past the board's edges are the page's.
//!
//! Every number is measured off the Plex app on Android TV at 1920x1080 (c01's dump), this app's
//! logical space, and pinned by this module's tests.
//!
//! - **The board**: 64x64 keys on a 72 pitch, six across from x 132 and y 128 (a to z, then 1 to 9
//!   and 0), and under them a row of three keys two columns wide: space, backspace and clear.
//! - **The walk** ([`key_neighbour`]): along a row and between rows like a grid; DOWN from either
//!   column over a wide key lands on it, UP from a wide key on the left one of its two. A move off
//!   the board is the page's ([`Step::Edge`]).
//! - **The paint** ([`draw_key`]): an idle key is a dim plate with a white glyph, the focused key a
//!   white plate with a black one, as every Shield control reads focus.

use std::ffi::{CStr, CString};
use std::os::raw::c_int;

use plx_machine::machine::{EntryId, FocusKey, GroupId, Host, TextEdit};

use crate::icons::{self, Icon};
use crate::screen::{Activate, AxisMask, Dir, DrawFrame, EdgeRule, ElemKind, GroupKind, GroupSpec, Hover, Placed, Seat, Step, Stop};
use crate::{theme, Painter, Rect};

/// A key's side and the pitch between keys (8 apart).
pub const KEY: f32 = 64.0;
pub const KEY_PITCH: f32 = 72.0;
/// Six keys a row, the first at x 132; the first row at y 128.
pub const KEY_COLS: usize = 6;
pub const KEY_X: f32 = 132.0;
pub const KEY_Y: f32 = 128.0;
/// What the character keys type, in key order: a to z, then 1 to 9 and 0.
pub const CHARS: &str = "abcdefghijklmnopqrstuvwxyz1234567890";
/// The character keys: six rows of six.
pub const CHAR_KEYS: usize = 36;
/// The wide keys' row (space, backspace, clear): each two keys and their gap wide, 144 apart.
pub const WIDE_KEYS: usize = 3;
pub const WIDE_W: f32 = 2.0 * KEY + (KEY_PITCH - KEY);
pub const WIDE_Y: f32 = KEY_Y + (CHAR_KEYS / KEY_COLS) as f32 * KEY_PITCH;
/// Every key on the board.
pub const KEY_COUNT: usize = CHAR_KEYS + WIDE_KEYS;
/// The board's block (c01: `keyboard`): its group's extent.
pub const KEYBOARD: Rect = Rect::new(128.0, 124.0, 430.0, 506.0);
/// A key's corner, its glyph's type rung and an icon key's glyph box.
pub const KEY_RADIUS: f32 = 8.0;
pub const KEY_SIZE: c_int = theme::size::LABEL;
pub const KEY_GLYPH: f32 = 32.0;

/// What a key does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyFace {
    /// Types its character.
    Char(char),
    Space,
    Backspace,
    /// Empties the query.
    Clear,
}

impl KeyFace {
    /// The edit this key makes, the one the television keyboard's text makes: a character or a
    /// space committed, the character before the caret taken back, the whole run cleared.
    pub fn edit(self) -> TextEdit {
        match self {
            KeyFace::Char(c) => TextEdit::Commit(c.to_string().into()),
            KeyFace::Space => TextEdit::Commit(" ".into()),
            KeyFace::Backspace => TextEdit::Backspace,
            KeyFace::Clear => TextEdit::Clear,
        }
    }
}

/// Key `i`'s face (`None` past the board).
pub fn key_face(i: usize) -> Option<KeyFace> {
    match i {
        _ if i < CHAR_KEYS => CHARS.chars().nth(i).map(KeyFace::Char),
        36 => Some(KeyFace::Space),
        37 => Some(KeyFace::Backspace),
        38 => Some(KeyFace::Clear),
        _ => None,
    }
}

/// Key `i`'s rect: a character key in its row and column, a wide key in the last row.
pub fn key_rect(i: usize) -> Rect {
    if i < CHAR_KEYS {
        let (row, col) = (i / KEY_COLS, i % KEY_COLS);
        Rect::new(KEY_X + col as f32 * KEY_PITCH, KEY_Y + row as f32 * KEY_PITCH, KEY, KEY)
    } else {
        let j = (i - CHAR_KEYS).min(WIDE_KEYS - 1);
        Rect::new(KEY_X + j as f32 * 2.0 * KEY_PITCH, WIDE_Y, WIDE_W, KEY)
    }
}

/// The key a move `dir` from key `i` lands on, `None` at the board's edge (whatever is beyond is the
/// page's). A wide key stands under two columns: DOWN from either lands on it, UP from it lands on
/// the left one.
pub fn key_neighbour(i: usize, dir: Dir) -> Option<usize> {
    if i >= KEY_COUNT {
        return None;
    }
    if i < CHAR_KEYS {
        let (row, col) = (i / KEY_COLS, i % KEY_COLS);
        let rows = CHAR_KEYS / KEY_COLS;
        return match dir {
            Dir::Left => (col > 0).then(|| i - 1),
            Dir::Right => (col + 1 < KEY_COLS).then_some(i + 1),
            Dir::Up => (row > 0).then(|| i - KEY_COLS),
            Dir::Down if row + 1 < rows => Some(i + KEY_COLS),
            Dir::Down => Some(CHAR_KEYS + col / 2),
        };
    }
    let j = i - CHAR_KEYS;
    match dir {
        Dir::Left => (j > 0).then(|| i - 1),
        Dir::Right => (j + 1 < WIDE_KEYS).then_some(i + 1),
        Dir::Up => Some(CHAR_KEYS - KEY_COLS + 2 * j),
        Dir::Down => None,
    }
}

/// The key nearest a point: where a move into the board from elsewhere lands.
pub fn nearest_key(x: f32, y: f32) -> usize {
    let d = |i: usize| {
        let r = key_rect(i);
        let (dx, dy) = (((r.cx() - x).abs() - r.w * 0.5).max(0.0), ((r.cy() - y).abs() - r.h * 0.5).max(0.0));
        dx * dx + dy * dy
    };
    (0..KEY_COUNT).min_by(|a, b| d(*a).total_cmp(&d(*b))).unwrap_or(0)
}

/// **A key** in `r`: its plate (white when focused) and its glyph, `label` for a character key and
/// the icon for the others.
pub fn draw_key(p: Painter, r: Rect, face: KeyFace, label: &CStr, focused: bool) {
    let (fill, ink) = if focused {
        (theme::SHIELD_FOCUS_FILL, theme::SHIELD_FOCUS_INK)
    } else {
        (theme::SHIELD_CHIP_FILL, theme::SHIELD_TAB_INK)
    };
    p.rect(r, KEY_RADIUS, fill, fill, 0.0);
    let glyph = match face {
        KeyFace::Char(_) => {
            let ty = plx_gfx::text::text_vcenter_y(KEY_SIZE, 0, r.cy());
            p.text(label.as_ptr(), r.cx(), ty, KEY_SIZE, ink, 1, 0);
            return;
        }
        KeyFace::Space => Icon::Space,
        KeyFace::Backspace => Icon::Backspace,
        KeyFace::Clear => Icon::Close,
    };
    icons::draw(p, glyph, Rect::new(r.cx() - KEY_GLYPH * 0.5, r.cy() - KEY_GLYPH * 0.5, KEY_GLYPH, KEY_GLYPH), ink);
}

/// **The keyboard as a page's view**: its keys are the elements `base + i` of the page's entry, in
/// the group `group`. It answers the focus questions about those elements and paints them; every
/// other element is the page's (each answer is `None` for one that is not a key).
pub struct Keyboard {
    base: u32,
    group: GroupId,
    labels: Vec<CString>,
}

impl Keyboard {
    pub fn new(base: u32, group: GroupId) -> Self {
        let labels = (0..KEY_COUNT)
            .map(|i| match key_face(i) {
                Some(KeyFace::Char(c)) => CString::new(c.to_string()).unwrap_or_default(),
                _ => CString::default(),
            })
            .collect();
        Self { base, group, labels }
    }

    pub fn group(&self) -> GroupId {
        self.group
    }

    /// The key `elem` is, if it is one.
    pub fn key_of(&self, elem: u32) -> Option<usize> {
        elem.checked_sub(self.base).map(|i| i as usize).filter(|&i| i < KEY_COUNT)
    }

    /// Key `i`'s element.
    pub fn elem(&self, i: usize) -> u32 {
        self.base + i as u32
    }

    /// What pressing `elem` types, if it is a key.
    pub fn face_of(&self, elem: u32) -> Option<KeyFace> {
        self.key_of(elem).and_then(key_face)
    }

    /// The board's group: its own walk, every edge the page's (links or the page's door), entered
    /// on the key it was left on.
    pub fn group_spec(&self) -> GroupSpec {
        GroupSpec {
            id: self.group,
            kind: GroupKind::Free,
            seat: Seat::Remembered,
            reachable: AxisMask::BOTH,
            edge: [EdgeRule::Stop; 4],
            extent: KEYBOARD,
            len: KEY_COUNT,
            elem: ElemKind::Bare,
        }
    }

    /// A move from `elem`: along the board, or [`Step::Edge`] off it. `None` when `elem` is no key.
    pub fn neighbour(&self, entry: EntryId, elem: u32, dir: Dir) -> Option<Step<u32>> {
        let i = self.key_of(elem)?;
        Some(key_neighbour(i, dir).map_or(Step::Edge, |j| Step::Move(FocusKey { entry, elem: self.elem(j) })))
    }

    /// Where key `elem` stands (it never moves).
    pub fn place(&self, elem: u32) -> Option<Placed> {
        let i = self.key_of(elem)?;
        let rect = key_rect(i);
        Some(Placed { rect, rest_rect: rect, clip: Rect::FULL, index: Some(i as u32) })
    }

    /// The key a move into the board from `from` lands on: from above (the page's field), the key
    /// of the first row under the source's left edge, so DOWN off a left-aligned field lands on its
    /// first letter; from anywhere else the key nearest the source's centre.
    pub fn seat(&self, entry: EntryId, from: Placed) -> FocusKey<u32> {
        let r = from.rect;
        let i = if r.y + r.h <= KEYBOARD.y + 0.5 {
            nearest_key(r.x.max(KEY_X) + KEY * 0.5, KEY_Y + KEY * 0.5)
        } else {
            nearest_key(r.cx(), r.cy())
        };
        FocusKey { entry, elem: self.elem(i) }
    }

    /// **The board**: every key, the one `focus` names lit, each a stop that is pressed on the key's
    /// down edge (a bare element, as the PIN pad's keys are).
    pub fn draw<H: Host<Elem = u32>>(&self, f: &mut DrawFrame<'_, '_, H>, p: Painter, entry: EntryId, focus: Option<u32>) {
        for (i, label) in self.labels.iter().enumerate() {
            let Some(face) = key_face(i) else { continue };
            let rect = key_rect(i);
            let elem = self.elem(i);
            draw_key(p, rect, face, label, focus == Some(elem));
            if f.records_stops() {
                f.stop(p, Stop { key: FocusKey { entry, elem }, rect, rest_rect: rect, clip: Rect::FULL,
                    hover: Hover::Focus, activate: Activate::Immediate });
            }
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    /// c01's dump: `keyboard-key-a` at [132,128][196,192], `-f` at [492,128][556,192], `-g` at
    /// [132,200], `-0` at [492,488][556,552]; space, backspace and clear at [132|276|420,560] 136x64.
    #[test]
    fn the_keys_sit_where_the_dump_put_them() {
        assert_eq!(key_rect(0), Rect::new(132.0, 128.0, 64.0, 64.0));
        assert_eq!(key_rect(5), Rect::new(492.0, 128.0, 64.0, 64.0));
        assert_eq!(key_rect(6), Rect::new(132.0, 200.0, 64.0, 64.0));
        assert_eq!(key_rect(25), Rect::new(204.0, 416.0, 64.0, 64.0), "z");
        assert_eq!(key_rect(35), Rect::new(492.0, 488.0, 64.0, 64.0), "0");
        let wide: Vec<Rect> = (36..39).map(key_rect).collect();
        assert_eq!(wide, vec![
            Rect::new(132.0, 560.0, 136.0, 64.0),
            Rect::new(276.0, 560.0, 136.0, 64.0),
            Rect::new(420.0, 560.0, 136.0, 64.0),
        ]);
        for i in 0..KEY_COUNT {
            let r = key_rect(i);
            assert!(r.x >= KEYBOARD.x && r.y >= KEYBOARD.y && r.x + r.w <= KEYBOARD.x + KEYBOARD.w
                && r.y + r.h <= KEYBOARD.y + KEYBOARD.h, "key {i} inside the keyboard block");
        }
    }

    /// The keys' order is the dump's: a to f, g to l, m to r, s to x, y z 1 to 4, 5 to 0, then the
    /// three wide keys.
    #[test]
    fn the_board_reads_a_to_z_then_one_to_zero() {
        let rows: Vec<String> = (0..6).map(|r| (0..6).filter_map(|c| match key_face(r * 6 + c) {
            Some(KeyFace::Char(ch)) => Some(ch),
            _ => None,
        }).collect()).collect();
        assert_eq!(rows, ["abcdef", "ghijkl", "mnopqr", "stuvwx", "yz1234", "567890"]);
        assert_eq!((36..39).map(key_face).collect::<Vec<_>>(),
            [Some(KeyFace::Space), Some(KeyFace::Backspace), Some(KeyFace::Clear)]);
        assert_eq!(key_face(KEY_COUNT), None);
    }

    /// A move stays on the board until its edge, and the wide row is reached from the two columns
    /// over each of its keys.
    #[test]
    fn moves_walk_the_board_and_stop_at_its_edges() {
        assert_eq!(key_neighbour(0, Dir::Left), None, "LEFT off a: the page's");
        assert_eq!(key_neighbour(0, Dir::Up), None, "UP off a: the page's");
        assert_eq!(key_neighbour(5, Dir::Right), None, "RIGHT off f: the page's");
        assert_eq!(key_neighbour(0, Dir::Right), Some(1));
        assert_eq!(key_neighbour(0, Dir::Down), Some(6));
        for (from, wide) in [(30, 36), (31, 36), (32, 37), (33, 37), (34, 38), (35, 38)] {
            assert_eq!(key_neighbour(from, Dir::Down), Some(wide), "DOWN from {from}");
        }
        assert_eq!(key_neighbour(37, Dir::Up), Some(32));
        assert_eq!(key_neighbour(36, Dir::Left), None);
        assert_eq!(key_neighbour(38, Dir::Right), None);
        assert_eq!(key_neighbour(37, Dir::Down), None);
        assert_eq!(key_neighbour(KEY_COUNT, Dir::Up), None);
    }

    #[test]
    fn a_move_into_the_board_lands_on_the_nearest_key() {
        assert_eq!(nearest_key(800.0, 160.0), 5, "from the first result row: f");
        assert_eq!(nearest_key(800.0, 590.0), 38, "from low on the right: clear");
        assert_eq!(nearest_key(250.0, 40.0), 1, "from the field: the key under it");
        assert_eq!(nearest_key(key_rect(20).cx(), key_rect(20).cy()), 20);
    }

    /// The view answers for its own range alone, and a key's edit is the television keyboard's.
    #[test]
    fn the_view_answers_for_its_keys_alone() {
        let entry = EntryId(7);
        let board = Keyboard::new(0x100, GroupId(9));
        assert_eq!(board.key_of(0x100), Some(0));
        assert_eq!(board.key_of(0x100 + KEY_COUNT as u32), None);
        assert_eq!(board.key_of(0xff), None);
        assert!(matches!(board.neighbour(entry, 0x100, Dir::Right), Some(Step::Move(FocusKey { elem: 0x101, .. }))));
        assert!(matches!(board.neighbour(entry, 0x100, Dir::Left), Some(Step::Edge)));
        assert!(board.neighbour(entry, 0x50, Dir::Left).is_none());
        assert_eq!(board.place(0x100 + 37).map(|p| p.rect), Some(key_rect(37)));
        let from = Placed { rect: Rect::new(700.0, 150.0, 10.0, 10.0), rest_rect: Rect::FULL, clip: Rect::FULL, index: None };
        assert_eq!(board.seat(entry, from).elem, 0x105);
        let field = Placed { rect: Rect::new(116.0, 56.0, 314.0, 48.0), rest_rect: Rect::FULL, clip: Rect::FULL, index: None };
        assert_eq!(board.seat(entry, field).elem, 0x100, "DOWN off the field: a");
        assert_eq!(board.face_of(0x100 + 38).map(KeyFace::edit), Some(TextEdit::Clear));
        assert_eq!(board.group_spec().len, KEY_COUNT);
        match key_face(1).map(KeyFace::edit) {
            Some(TextEdit::Commit(s)) => assert_eq!(&*s, "b"),
            other => panic!("b types b, got {other:?}"),
        }
    }
}
