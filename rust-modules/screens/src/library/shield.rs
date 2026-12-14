//! **The Library in the Shield layout** (`registry::layout`): the same page, the same store
//! transactions, keys, fades, paging, menus and press paths, dressed as the Plex app on Android TV
//! lays a library out.
//!
//! - **The tabs** replace the library names: *Recommended | Browse | Collections | Categories* in a
//!   track at the top (`plx_ui::shield_browse`), Collections only while the library's count of them
//!   is known and not zero (the Standard header's Collections control's own rule). They are the header row's stops, so the shared row's focus rules
//!   hold (one Left/Right path, the selected tab seated from below, LEFT off the first tab is the
//!   side panel's door). Recommended and Collections push their pages exactly as the Standard
//!   header's controls do; Browse and Categories are this page's two views, and OK on one switches the view
//!   with focus left on the tab. The side panel chooses the library, so no names are built.
//! - **Browse** is the grid, with the Sort & Filter chip, the item count and the Library options
//!   chip after the tabs on the same line, and every card captioned under it on a 460 row pitch
//!   (`shield_browse::GRID`, a ring grid). The chips open the Library's own menus, which present as
//!   the right-side panel in this layout. The A-Z rail is the Standard one.
//! - **Categories** is the listing's genres as tiles (the Genre filter's own list,
//!   `LibraryWork::Genres`, asked for while the view is up); OK on one shows Browse filtered by
//!   that genre.
//! - **Live.** The layout is latched once per event ([`LibraryScreen::sync_shield`]): a switch while
//!   the page is mounted rebuilds the header row and the grid geometry, puts the page back at its
//!   top on Browse, and seats the page's first block. None of the dress enters the page's logical
//!   state, so a Standard digest and the replay fixtures do not move.

use std::cell::Cell;
use std::ffi::CString;

use plx_data::browse::GenreEntry;
use plx_data::stores::browse::QueryEdit;
use plx_ui::caption_policy::{CaptionPolicy, DetailParts};
use plx_ui::icons::Icon;
use plx_ui::page_header::{HeaderItem, HeaderLayout, HeaderRow, ItemRect, PageHeader, PageHeaderSpec, Slot};
use plx_ui::screen::{Activate, Hover, Stop};
use plx_ui::Painter;
use plx_ui::shield_browse as sb;
use plx_ui::on_axis;

use super::*;

/// The Browse and Categories tabs (the Recommended tab is the header's own `RECOMMENDED` control).
pub(super) const TAB_BROWSE: u32 = 12;
pub(super) const TAB_CATEGORIES: u32 = 13;
/// The Categories tiles' group, and their elements: [`TILE_BASE`] plus the genre's index, outside
/// every region the key registry hands out.
pub(super) const CATEGORIES_GROUP: GroupId = GroupId(0x4c49_4220);
const TILE_BASE: u32 = 0x0c00_0000;
const TILE_MASK: u32 = 0xff00_0000;

/// The captions a Browse card wears: its title, then its year and length.
pub(super) const CAPTIONS: CaptionPolicy = CaptionPolicy::same(true, DetailParts::MOVIE_DEFAULT);
/// The band policy a Browse grid opens under its focused row: none, since every card is captioned.
pub(super) const NO_BAND: CaptionPolicy = CaptionPolicy::same(false, DetailParts::NONE);

thread_local! {
    /// The Recommended page's Categories tab asked for the Categories view of the Library beneath
    /// it, which shows it when it is on top again. Per thread, like the layout's test override.
    static CATEGORIES_WANTED: Cell<bool> = const { Cell::new(false) };
}


/// Ask the Library beneath the Recommended page to show its Categories view when it is on top again.
pub(super) fn want_categories() {
    CATEGORIES_WANTED.with(|cell| cell.set(true));
}

/// Which of the page's own two views the Shield layout shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum View {
    #[default]
    Browse,
    Categories,
}

/// The page's Shield state: the latch, the view, and the genres Categories lists. Paint and
/// navigation state of this layout alone, kept out of the page's logical state.
#[derive(Default)]
pub(super) struct Dress {
    pub(super) shield: bool,
    pub(super) view: View,
    genres: Vec<GenreEntry>,
}

impl Dress {
    pub(super) fn new() -> Self {
        Self { shield: crate::registry::layout::shield(), ..Default::default() }
    }
}

/// The label policy a grid of `layout` captions its cards with: a Shield poster grid's own, else
/// `standard`, the Under posters setting as the page's inputs carry it.
pub(super) fn label_policy(layout: &Layout, standard: CaptionPolicy) -> CaptionPolicy {
    if layout.shield_grid() { CAPTIONS } else { standard }
}

/// **A Shield library page's header row**: the Recommended, Browse, Collections (with
/// `collections`, the Collections control's element) and Categories tabs (`browse` is the Browse
/// tab's element on the page that builds it, `selected` the tab of the page on view), then
/// `controls` on the same line after the track, each `(element, measure, face)`, a read-out with no
/// element. The shared row's focus answers hold for it (`HeaderRow::focus`); [`draw_head`] paints it.
pub(super) fn head_row(measure: &dyn plx_machine::machine::Measure, browse: u32, selected: u32, collections: bool,
    controls: Vec<(Option<u32>, sb::Control, HeaderItem)>) -> HeaderRow {
    use plx_os::i18n::msg;
    let mut tabs = vec![
        (RECOMMENDED, msg::library_header_recommended()),
        (browse, msg::shield_library_browse()),
    ];
    if collections {
        tabs.push((COLLECTIONS, msg::library_header_collections()));
    }
    tabs.push((TAB_CATEGORIES, msg::shield_library_categories()));
    let widths: Vec<f32> = tabs.iter().map(|(_, label)| measure.width_str(label, sb::TAB_SIZE, false)).collect();
    let pills = sb::tab_pills(&widths);
    let track_right = sb::tab_track(&pills).map_or(sb::TAB_TRACK_X, |track| track.x + track.w);
    let lay: Vec<sb::Control> = controls.iter().map(|(_, control, _)| *control).collect();
    let rects = sb::controls(track_right, &lay);
    let mut right = Vec::new();
    let mut items = Vec::new();
    let mut stops = Vec::new();
    let tab_faces = tabs.iter().zip(&pills).map(|((elem, label), rect)| (Some(*elem), *rect,
        HeaderItem { label: (*label).to_owned(), focusable: true, selected_plate: *elem == selected, ..Default::default() }));
    let control_faces = controls.into_iter().zip(rects).map(|((elem, _, face), rect)| (elem, rect, face));
    for (elem, rect, face) in tab_faces.chain(control_faces) {
        if let Some(elem) = elem { stops.push((elem, items.len())); }
        items.push(ItemRect { slot: Slot::Right(right.len()), text: rect, plate: rect, focusable: elem.is_some() });
        right.push(face);
    }
    let page = PageHeader::new(PageHeaderSpec { right, ..Default::default() }, &[], measure);
    HeaderRow::new(page, HeaderLayout { items, ..Default::default() }, stops)
}

/// **Paint a Shield header row** ([`head_row`]) moved `dy` with its page: the tab track and the three
/// tabs, then the controls, the one `focus` names lit.
pub(super) fn draw_head(p: Painter, row: &HeaderRow, dy: f32, focus: Option<u32>) {
    let at = |rect: Rect| Rect::new(rect.x, rect.y + dy, rect.w, rect.h);
    let elem_of = |index: usize| row.stops.iter().find(|(_, at)| *at == index).map(|(elem, _)| *elem);
    // a tab is a plain label: every control wears a glyph, and the count is a read-out
    let face = |item: &ItemRect| match item.slot { Slot::Right(slot) => row.page.spec().right.get(slot), _ => None };
    let is_tab = |item: &ItemRect| face(item).is_some_and(|face| face.glyph.is_none() && !face.readout);
    let tabs: Vec<Rect> = row.layout.items.iter().filter(|item| is_tab(item)).map(|item| at(item.plate)).collect();
    sb::draw_track(p, &tabs);
    for (index, item) in row.layout.items.iter().enumerate() {
        let Slot::Right(slot) = item.slot else { continue };
        let Some(face) = row.page.spec().right.get(slot) else { continue };
        let r = at(item.plate);
        let elem = elem_of(index);
        let focused = elem.is_some() && elem == focus;
        let text = CString::new(face.label.as_str()).unwrap_or_default();
        if is_tab(item) {
            let state = if focused { sb::TabState::Focused }
                else if face.selected_plate { sb::TabState::Selected } else { sb::TabState::Idle };
            sb::draw_tab(p, r, &text, state);
        } else if elem.is_none() {
            sb::draw_count(p, r, &text);
        } else if face.glyph == Some(Icon::More) {
            sb::draw_round(p, r, Icon::More, focused);
        } else {
            sb::draw_chip(p, r, &text, face.glyph, focused);
        }
    }
}

fn tile_index(elem: u32) -> Option<usize> {
    (elem & TILE_MASK == TILE_BASE).then_some((elem & !TILE_MASK) as usize)
}

fn tile_elem(index: usize) -> u32 {
    TILE_BASE | index as u32
}

impl LibraryScreen {
    /// **Latch the live layout for this event.** A change while the page is mounted re-dresses it in
    /// place: the header row and the grid geometry are rebuilt for the layout, the page goes back to
    /// its top on Browse, and the page's first block is seated. Nothing animates across the switch.
    /// In Shield, a Categories request the Recommended page left is taken up here.
    pub(super) fn sync_shield<H: LibraryLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        let shield = crate::registry::layout::shield();
        let wanted = shield && self.listing == Listing::All && !self.buried
            && CATEGORIES_WANTED.with(|cell| cell.replace(false));
        if shield == self.dress.shield && !wanted {
            return;
        }
        self.dress.shield = shield;
        self.dress.view = if wanted { View::Categories } else { View::Browse };
        self.scroll_target = 0.0;
        self.scroll.jump(0.0);
        self.restore_scroll = None;
        self.sync(cx);
        self.reseat_first(fx);
        fx.invalidate(Provenance::Nav);
    }

    /// Does this page wear the Shield dress? The Collections page keeps the Standard one.
    pub(super) fn shield_page(&self) -> bool {
        self.dress.shield && self.listing != Listing::Collections
    }

    /// Is the Categories view up?
    pub(super) fn categories_on(&self) -> bool {
        self.dress.shield && self.dress.view == View::Categories && self.listing == Listing::All
    }

    /// The header row's panel: the whole screen in Shield (the tabs stand above the Standard top
    /// bar's band), else the content panel.
    pub(super) fn head_clip(&self) -> Rect {
        if self.shield_page() { Rect::FULL } else { content_clip() }
    }

    /// **The header row the Shield layout builds**: the tabs (Collections among them while the
    /// library's count of them is known and not zero, as the Standard row's control), then on
    /// Browse the Sort & Filter
    /// chip, the item count (the filtered read-out while a filter narrows the list) and the Library
    /// options chip. The shared row's focus answers hold for it; [`draw_head`] paints it.
    pub(super) fn shield_header<H: LibraryLike>(&mut self, cx: &Cx<'_, H>) -> HeaderRow {
        let measure = cx.measure;
        self.libraries.clear();
        self.folded.clear();
        let selected = if self.dress.view == View::Categories { TAB_CATEGORIES } else { TAB_BROWSE };
        let mut controls = Vec::new();
        if self.listing == Listing::All && self.dress.view == View::Browse {
            let sort = self.sort_value(cx).to_owned();
            let listing = H::listing(cx);
            let count = self.filtered_readout(cx).or_else(|| (listing.total() >= 0)
                .then(|| listing.library_type().count_label(self.kind, listing.total())));
            controls.push((Some(SORTFILTER), sb::Control::Chip { w: measure.width_str(&sort, sb::CHIP_SIZE, false), glyph: true },
                HeaderItem { label: sort, focusable: true, glyph: Some(Icon::Sort), ..Default::default() }));
            if let Some(count) = count {
                controls.push((None, sb::Control::Count { w: measure.width_str(&count, sb::COUNT_SIZE, false) },
                    HeaderItem { label: count, readout: true, ..Default::default() }));
            }
            controls.push((Some(MORE), sb::Control::Round, HeaderItem {
                label: plx_os::i18n::msg::browse_library_libraries().to_owned(), focusable: true,
                glyph: Some(Icon::More), ..Default::default() }));
        }
        head_row(measure, TAB_BROWSE, selected, matches!(self.collections, CollectionsControl::Count(_)), controls)
    }

    /// **Paint the Shield header row** at the drawn scroll, lit by the engine's focus.
    pub(super) fn draw_shield_head<H: LibraryLike>(&self, f: &DrawFrame<'_, '_, H>) {
        let Some(row) = self.header.row() else { return };
        let focus = f.focus.current.filter(|key| key.entry == self.entry).map(|key| key.elem);
        draw_head(f.painter.alpha(f.page_alpha * self.page_fade.alpha()), row, -self.scroll.pos, focus);
    }

    /// A Shield tab pressed: Browse and Categories switch the page's view (focus stays on the tab);
    /// Recommended is the header control's own press.
    pub(super) fn shield_tab<H: LibraryLike>(&mut self, elem: u32, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        let view = if elem == TAB_CATEGORIES { View::Categories } else { View::Browse };
        if !self.dress.shield || self.listing != Listing::All || view == self.dress.view {
            return Handled::Yes;
        }
        self.dress.view = view;
        self.scroll_target = 0.0;
        self.scroll.jump(0.0);
        self.refresh_header(cx);
        self.relayout(cx.focus.current);
        fx.invalidate(Provenance::Input);
        Handled::Yes
    }

    /// One frame of the Categories view: the genres the store holds for the listing, asked for while
    /// it holds none.
    pub(super) fn tick_categories<H: LibraryLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        if !self.categories_on() { return; }
        let genres = H::listing(cx).genres();
        let same = genres.len() == self.dress.genres.len()
            && genres.iter().zip(&self.dress.genres).all(|(a, b)| a.id == b.id && a.title == b.title);
        if !same {
            self.dress.genres = genres.to_vec();
            fx.invalidate(Provenance::Input);
        }
        if genres.is_empty() {
            if let Some(target) = self.address(cx) { self.store(target, LibraryWork::Genres, fx); }
        }
    }

    /// A genre tile pressed: Browse, filtered by that genre.
    pub(super) fn activate_tile<H: LibraryLike>(&mut self, elem: u32, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        let Some(genre) = tile_index(elem).and_then(|index| self.dress.genres.get(index)).cloned() else { return Handled::Yes };
        let Some(target) = self.address(cx) else { return Handled::Yes };
        self.dress.view = View::Browse;
        self.scroll_target = 0.0;
        self.scroll.jump(0.0);
        self.step(&ScreenEvent::App(AppMsg::LibraryEdit { target, edit: QueryEdit::Genre(Some(genre.id)) }), cx, fx);
        self.refresh_header(cx);
        self.reseat_first(fx);
        Handled::Yes
    }

    // ---- the Categories view's focus answers ------------------------------------------------

    fn tiles(&self) -> usize {
        if self.categories_on() { self.dress.genres.len() } else { 0 }
    }

    /// Is `elem` one of the tiles on the page?
    pub(super) fn is_tile(&self, elem: u32) -> bool {
        tile_index(elem).is_some_and(|index| index < self.tiles())
    }

    /// The tiles' group, while the view shows any.
    pub(super) fn categories_group(&self) -> Option<GroupSpec> {
        let n = self.tiles();
        (n > 0).then(|| {
            let first = sb::tile_rect(0);
            GroupSpec {
                id: CATEGORIES_GROUP,
                kind: GroupKind::Grid { cols: sb::TILE_COLS, holes: &[] },
                seat: Seat::Remembered,
                reachable: AxisMask::BOTH,
                edge: [EdgeRule::Geometric, EdgeRule::Stop, EdgeRule::Stop, EdgeRule::Stop],
                extent: Rect::new(first.x, first.y - self.scroll_target, sb::TILE_COLS as f32 * sb::TILE_PITCH_X, first.h),
                len: n,
                elem: ElemKind::Card,
            }
        })
    }

    /// The tile next to `key` in `dir`: along the row and between rows (DOWN onto a shorter last row
    /// lands on its last tile); UP off the first row is the header's link.
    pub(super) fn categories_neighbour(&self, key: FocusKey<u32>, dir: Dir) -> Option<Step<u32>> {
        let index = tile_index(key.elem).filter(|index| *index < self.tiles())?;
        let (n, cols) = (self.tiles(), sb::TILE_COLS);
        let next = match dir {
            Dir::Left => (index % cols > 0).then(|| index - 1),
            Dir::Right => (index % cols + 1 < cols && index + 1 < n).then_some(index + 1),
            Dir::Up => index.checked_sub(cols),
            Dir::Down => (index / cols + 1 < n.div_ceil(cols)).then(|| (index + cols).min(n - 1)),
        };
        Some(next.map_or(Step::Edge, |index| Step::Move(self.key(tile_elem(index)))))
    }

    /// Where tile `elem` stands at the drawn or the target scroll (popped when focused).
    pub(super) fn categories_place(&self, elem: u32, at: At, focused: bool) -> Option<Placed> {
        let index = tile_index(elem).filter(|index| *index < self.tiles())?;
        let scroll = match at { At::Drawn => self.scroll.pos, At::SpringTarget => self.scroll_target };
        let rest = sb::tile_rect(index);
        let rest = Rect::new(rest.x, rest.y - scroll, rest.w, rest.h);
        let rect = if focused { rest.scaled(sb::TILE_FOCUS_SCALE) } else { rest };
        Some(Placed { rect, rest_rect: rest, clip: Rect::FULL, index: Some(index as u32) })
    }

    /// The tile the engine seats when focus comes into the view from `from`: the first row's tile
    /// nearest it.
    pub(super) fn categories_seat(&self, from: Placed) -> FocusKey<u32> {
        let n = self.tiles().min(sb::TILE_COLS);
        let index = (0..n).min_by(|a, b| {
            let d = |i: usize| (sb::tile_rect(i).cx() - from.rect.cx()).abs();
            d(*a).total_cmp(&d(*b))
        }).unwrap_or(0);
        self.key(tile_elem(index))
    }

    /// A tile key that names a tile the view no longer has lands on its last one.
    pub(super) fn categories_reconcile(&self, want: FocusKey<u32>) -> Option<FocusKey<u32>> {
        let index = tile_index(want.elem)?;
        let n = self.tiles();
        (n > 0).then(|| self.key(tile_elem(index.min(n - 1))))
    }

    /// The scroll the page rests at with focus on tile `elem`.
    pub(super) fn categories_reveal(&self, elem: u32) -> Option<f32> {
        let index = tile_index(elem).filter(|index| *index < self.tiles())?;
        Some(sb::tile_scroll(index, self.tiles()))
    }

    /// **The Categories view**: every genre's tile at the drawn scroll, the focused one popped and
    /// ringed, each a stop.
    pub(super) fn draw_categories<H: LibraryLike>(&self, f: &mut DrawFrame<'_, '_, H>, alpha: f32) {
        let p = f.painter.alpha(f.page_alpha * alpha);
        let focus = f.focus.current.filter(|key| key.entry == self.entry).map(|key| key.elem);
        let mut stops = Vec::new();
        for (index, genre) in self.dress.genres.iter().enumerate() {
            let elem = tile_elem(index);
            let focused = focus == Some(elem);
            let Some(placed) = self.categories_place(elem, At::Drawn, focused) else { continue };
            if !on_axis(placed.rect.y, placed.rect.h, SCR_H, 0.0) { continue; }
            let s = if focused { sb::TILE_FOCUS_SCALE } else { 1.0 };
            sb::draw_tile(p, placed.rect, s, &genre.title, sb::tile_tint(index), focused, f.measure);
            stops.push(Stop { key: self.key(elem), rect: placed.rect, rest_rect: placed.rest_rect, clip: placed.clip,
                hover: Hover::Focus, activate: Activate::Press });
        }
        for stop in stops {
            f.stop(p, stop);
        }
    }
}

#[cfg(test)]
pub(super) fn tile_for_test(index: usize) -> u32 {
    tile_elem(index)
}

#[cfg(test)]
impl LibraryScreen {
    pub(super) fn dress_for_test(&mut self) -> &mut Dress {
        &mut self.dress
    }
}

#[cfg(test)]
impl Dress {
    pub(super) fn set_genres_for_test(&mut self, genres: Vec<GenreEntry>) {
        self.genres = genres;
    }
}
