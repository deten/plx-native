//! **The Shield layout's side panel**: a registered `Style::Sheet` surface on the shared
//! `ModalStack`, opened by LEFT off the left-most content of a bar-wearing page while the seated
//! profile wears the Shield layout (`Rig::edge_surface`). It is the Shield layout's whole
//! navigation: what the Standard layout's top bar (the profile chip and the pills) offers, as one
//! column.
//!
//! The rows, top to bottom: the profile (face, name, chevron), Watchlist, Search, Home, a
//! *Libraries* header, then every favourite library by name in the profile's Library order (the order the
//! Library's own header names them in; the library on view among them when it is not a favourite),
//! with Live TV where that order puts it while its channels are tunable and it is a favourite (the
//! Standard layout's Live TV pill), and Settings last. A library row carries a film or a
//! television glyph by its type, as Live TV's does.
//!
//! **What a row does is the application's, and every row dismisses.** OK sends a
//! [`LoopReq::ShieldNav`] naming the destination ([`Go`]), the same navigation the top bar's pill,
//! chip or the Library header's library name performs, and dismisses the panel in the same drain,
//! as the profile menu does. RIGHT and BACK only dismiss, so focus returns to the page exactly where
//! it was (the container restores the page's input scope); RIGHT on the profile row opens what OK
//! opens.
//!
//! **What it knows arrives on its argument or its host**: the page it was opened over ([`Current`],
//! whose row it opens focused on and draws as the current page) and the captured profile
//! ([`Profile`], the same publication the Standard layout's chip draws) on [`ShieldNavArg`]; the
//! libraries from the host's retained Browse directory, re-read when that publication moves. The
//! geometry and paint are `plx_ui::shield_nav`'s.

use std::borrow::Cow;
use std::ffi::CString;

use crate::registry::{AppFx, DirectoryLike, LoopReq};
use plx_data::browse::OrderTarget;
use plx_data::stores::browse::{DirectoryView, SecKind};
use plx_machine::machine::{
    Canon, Cx, Edge, Effects, EntryId, FocusKey, Fx, GroupId, Handled, InputKind, Key,
    LogicalState, Machine, NavOp,
};
use plx_plex::plex::ServerId;
use plx_ui::frame::Budget;
use plx_ui::a11y::{A11y, A11yPath, Role};
use plx_ui::icons::Icon;
use plx_ui::screen::{
    Activate, At, AxisMask, Dir, DrawFrame, EdgeRule, ElemKind, Focusable, GroupKind, GroupSpec,
    Hover, Placed, RenderStrategy, Screen, ScreenEvent, Scrim, Seat, Step, Stop,
};
use plx_ui::shield_nav::{self, Line, State};
use plx_ui::widgets::ProfileChipRead;
use plx_ui::Rect;

pub const SHAPE: &str = "ShieldNav{rows:[u32],libraries:[(sid:u32,key:i64)],scroll:f32}";

/// The page the panel was opened over: its row opens focused and is drawn as the current page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Current {
    Home,
    Watchlist,
    Search,
    /// The Library (or a page of its family), on this library.
    Library { sid: ServerId, key: i64 },
    LiveTv,
}

/// The profile the panel's first row shows, as the application captured it for the shared chrome:
/// the name the Standard chip unfurls (already the account's one resolver,
/// `account_menu::chip_label`), its initial, and its picture on its server.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Profile {
    pub name: String,
    pub initial: String,
    pub thumb: String,
    /// The raw id of the server `thumb` is a path on.
    pub src: u16,
}

/// What [`crate::registry::AppArg::ShieldNav`] carries.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ShieldNavArg {
    pub current: Current,
    pub profile: Profile,
}

impl LogicalState for ShieldNavArg {
    fn write(&self, c: &mut Canon) {
        match self.current {
            Current::Home => { c.u32(0); }
            Current::Watchlist => { c.u32(1); }
            Current::Search => { c.u32(2); }
            Current::Library { sid, key } => { c.u32(3).u32(sid.raw() as u32).u64(key as u64); }
            Current::LiveTv => { c.u32(4); }
        }
        c.str(&self.profile.name).str(&self.profile.initial).str(&self.profile.thumb).u32(self.profile.src as u32);
    }
    fn probe(&self, out: &mut String) {
        out.push_str("shield_nav_arg");
    }
}

/// Where a row goes: the application performs it (`LoopReq::ShieldNav`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Go {
    /// The profile menu the Standard layout's chip opens.
    Account,
    Watchlist,
    Search,
    Home,
    /// The Library, on this library.
    Library { sid: ServerId, key: i64, kind: SecKind },
    /// The Live TV page, as the Standard layout's Live TV pill opens it.
    LiveTv,
    /// The Settings surface.
    Settings,
}

/// One row of the panel.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Row {
    Account,
    Watchlist,
    Search,
    Home,
    Header,
    Library { sid: ServerId, key: i64, kind: SecKind },
    LiveTv,
    Settings,
}

impl Row {
    fn line(&self) -> Line {
        match self {
            Row::Account => Line::Account,
            Row::Header => Line::Header,
            _ => Line::Item,
        }
    }
    fn go(&self) -> Option<Go> {
        Some(match *self {
            Row::Account => Go::Account,
            Row::Watchlist => Go::Watchlist,
            Row::Search => Go::Search,
            Row::Home => Go::Home,
            Row::Library { sid, key, kind } => Go::Library { sid, key, kind },
            Row::LiveTv => Go::LiveTv,
            Row::Settings => Go::Settings,
            Row::Header => return None,
        })
    }
    fn glyph(&self) -> Icon {
        match self {
            Row::Watchlist => Icon::Bookmark,
            Row::Search => Icon::Search,
            Row::Library { kind: SecKind::Movie, .. } => Icon::Film,
            Row::Library { kind: SecKind::Show, .. } | Row::LiveTv => Icon::Tv,
            Row::Settings => Icon::Gear,
            Row::Home | Row::Account | Row::Header => Icon::Home,
        }
    }
    fn is(&self, current: Current) -> bool {
        match (self, current) {
            (Row::Home, Current::Home) | (Row::Watchlist, Current::Watchlist) | (Row::Search, Current::Search)
            | (Row::LiveTv, Current::LiveTv) => true,
            (Row::Library { sid, key, .. }, Current::Library { sid: s, key: k }) => *sid == s && *key == k,
            _ => false,
        }
    }
}

// Focus keys: an identity, never a position. A library's is its interned (server, section) slot,
// stable for the panel's life whatever the order its directory publishes.
const ACCOUNT: u32 = 1;
const WATCHLIST: u32 = 2;
const SEARCH: u32 = 3;
const HOME: u32 = 4;
const SETTINGS: u32 = 5;
const HEADER: u32 = 6;
const LIVE_TV: u32 = 7;
const LIBRARY_BASE: u32 = 100;

/// **The library rows, from the retained directory**: pure, so a test drives it with any
/// directory. The profile's favourites with an address, and the library on view (`current`) when it
/// is not one (as the Library header keeps a visited library, `DirectoryView::rows_for`), in the
/// order the directory PRESENTS them (the profile's Library order, the order the Library's header
/// names them in; `sections` itself stays in table order), as `(sid, key, kind, title, owner)`:
/// `owner` is the share's owner handle, empty on the household's own server, so a row names a
/// library as the Library header does. Live TV (`None`) stands among them where
/// [`live_tv_place`] puts it.
fn library_rows(directory: DirectoryView<'_>, current: Current) -> Vec<Option<(ServerId, i64, SecKind, String, String)>> {
    let on_view = |section: &plx_data::stores::browse::SectionView| matches!(current,
        Current::Library { sid, key } if section.sid == Some(sid) && section.key == key);
    let listed: Vec<(usize, ServerId, i64, SecKind, String, String)> = directory.presentation_order().iter()
        .filter_map(|&index| directory.sections().get(index).map(|section| (index, section)))
        .filter(|(_, section)| section.row.pinned || on_view(section))
        .filter_map(|(index, section)| section.sid.map(|sid| {
            let owner = directory.sources().iter().find(|(id, _)| *id == sid)
                .map(|(_, source)| source.handle.clone()).unwrap_or_default();
            (index, sid, section.key, section.kind, section.row.title.clone(), owner)
        }))
        .collect();
    let indices: Vec<usize> = listed.iter().map(|row| row.0).collect();
    let mut rows: Vec<_> = listed.into_iter()
        .map(|(_, sid, key, kind, title, owner)| Some((sid, key, kind, title, owner))).collect();
    if let Some(at) = live_tv_place(directory, &indices) {
        rows.insert(at, None);
    }
    rows
}

/// **Where Live TV stands among the listed libraries** (their table indices, in order), or `None`
/// when the Standard layout would show no Live TV pill: its channels are not tunable or it is not
/// a favourite (`Bridge::livetv_available`'s directory half; the directory counts channels only
/// while the feed is on). It follows the favourite the profile's Library order puts right before
/// it, first when none does, and last (its place in the default order) while no order is published.
fn live_tv_place(directory: DirectoryView<'_>, listed: &[usize]) -> Option<usize> {
    if !directory.has_live_tv() || !directory.live_tv_pinned() {
        return None;
    }
    let order = directory.library_order();
    let Some(at) = order.iter().position(|row| row.target == OrderTarget::LiveTv) else {
        return Some(listed.len());
    };
    let before: Vec<usize> = order[..at].iter().filter_map(|row| match row.target {
        OrderTarget::Section(index) => Some(index),
        OrderTarget::LiveTv => None,
    }).collect();
    Some(listed.iter().rposition(|index| before.contains(index)).map_or(0, |i| i + 1))
}

/// **A library's name fitted to the panel's column**, as the Library header fits it
/// (`page_header::fit_name`): the title and its owner's handle when someone else's; the credit is
/// atomic, so when the pair does not fit the title alone is elided to the column.
fn fit_library_name(title: &str, owner: &str, measure: &dyn plx_machine::machine::Measure) -> String {
    let width = |t: &str| measure.width_str(t, shield_nav::LABEL_SIZE, false);
    let full = plx_ui::page_header::joined_name(title, owner);
    if width(&full) <= shield_nav::LABEL_MAX_W {
        return full;
    }
    plx_gfx::text::elide_by(title, shield_nav::LABEL_MAX_W, false, width)
}

/// Live TV's row's words: the Standard layout's Live TV pill's own.
pub fn live_tv_word() -> &'static str {
    plx_os::i18n::msg::browse_chrome_live_tv()
}

/// The app's own words on the panel's entries, for the fit test: Watchlist, Search, Home and
/// Settings.
pub fn own_entry_words() -> [&'static str; 4] {
    [
        plx_os::i18n::msg::shield_nav_watchlist(),
        plx_os::i18n::msg::shield_nav_search(),
        plx_os::i18n::msg::browse_chrome_home(),
        plx_os::i18n::msg::settings_account_settings(),
    ]
}

pub struct ShieldNavScreen {
    entry: EntryId,
    arg: ShieldNavArg,
    rows: Vec<Row>,
    /// Each row's focus key, beside `rows`.
    keys: Vec<u32>,
    /// Each row's drawn words: the app's own labels, the server's library names elided to the
    /// column, the header's.
    labels: Vec<CString>,
    /// The header's measured width (its rule starts past it).
    header_w: f32,
    /// Each row's top in document space (`shield_nav::tops`).
    tops: Vec<f32>,
    /// The (server, section) slots library keys are interned against.
    libraries: Vec<(ServerId, i64)>,
    /// The list's scroll: how far it has moved up to keep focus inside the frame.
    scroll: f32,
    /// The directory publication the rows were built from.
    built_for: Option<(Option<u32>, u32, u32, usize, u64)>,
    name: CString,
    initial: CString,
}

impl ShieldNavScreen {
    pub fn new(entry: EntryId, arg: ShieldNavArg, directory: DirectoryView<'_>,
        measure: &dyn plx_machine::machine::Measure) -> Self {
        let name = CString::new(plx_gfx::text::elide_by(&arg.profile.name, shield_nav::NAME_MAX_W, false, |t| {
            measure.width_str(t, shield_nav::LABEL_SIZE, false)
        })).unwrap_or_default();
        let initial = CString::new(arg.profile.initial.clone()).unwrap_or_default();
        let mut s = Self {
            entry, arg, rows: Vec::new(), keys: Vec::new(), labels: Vec::new(), header_w: 0.0,
            tops: Vec::new(), libraries: Vec::new(), scroll: 0.0, built_for: None, name, initial,
        };
        s.rebuild(directory, measure);
        s
    }

    /// What the rows were built from. A Library order moves the presentation order and nothing
    /// else here, a share's owner handle is part of a row's name (as the Library header's
    /// fingerprint reads both), and Live TV's row comes and goes with its channels and its
    /// favourite and moves with the order, so their hash is part of it.
    fn publication(directory: DirectoryView<'_>) -> (Option<u32>, u32, u32, usize, u64) {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        directory.presentation_order().hash(&mut h);
        for (id, source) in directory.sources() { (id.raw(), source.handle.as_str()).hash(&mut h); }
        (directory.has_live_tv(), directory.live_tv_pinned()).hash(&mut h);
        for row in directory.library_order() {
            match row.target {
                OrderTarget::Section(index) => (0u8, index).hash(&mut h),
                OrderTarget::LiveTv => (1u8, 0usize).hash(&mut h),
            }
        }
        (directory.epoch(), directory.sections_gen(), directory.tabs_gen(), directory.section_count(), h.finish())
    }

    /// Re-derive the rows from the directory. Keys are identities, so focus survives a rebuild on
    /// the row it was on; a row that vanished is reconciled to the current page's.
    fn rebuild(&mut self, directory: DirectoryView<'_>, measure: &dyn plx_machine::machine::Measure) {
        self.built_for = Some(Self::publication(directory));
        self.rows = vec![Row::Account, Row::Watchlist, Row::Search, Row::Home];
        let libraries = library_rows(directory, self.arg.current);
        if !libraries.is_empty() {
            self.rows.push(Row::Header);
        }
        let mut titles = Vec::with_capacity(libraries.len());
        for listed in libraries {
            match listed {
                Some((sid, key, kind, title, owner)) => {
                    self.rows.push(Row::Library { sid, key, kind });
                    titles.push((title, owner));
                }
                None => self.rows.push(Row::LiveTv),
            }
        }
        self.rows.push(Row::Settings);
        let mut titles = titles.into_iter();
        let [watchlist, search, home, settings] = own_entry_words();
        self.keys.clear();
        self.labels.clear();
        for i in 0..self.rows.len() {
            let row = self.rows[i].clone();
            let (key, label) = match row {
                Row::Account => (ACCOUNT, String::new()),
                Row::Watchlist => (WATCHLIST, watchlist.to_string()),
                Row::Search => (SEARCH, search.to_string()),
                Row::Home => (HOME, home.to_string()),
                Row::Header => (HEADER, plx_os::i18n::msg::shield_nav_libraries().to_string()),
                Row::Settings => (SETTINGS, settings.to_string()),
                Row::LiveTv => (LIVE_TV, live_tv_word().to_string()),
                Row::Library { sid, key, .. } => {
                    // a library's name is the server's, so it may elide; the app's words never do
                    let (title, owner) = titles.next().unwrap_or_default();
                    (self.library_key(sid, key), fit_library_name(&title, &owner, measure))
                }
            };
            self.keys.push(key);
            self.labels.push(CString::new(label).unwrap_or_default());
        }
        let header = self.rows.iter().position(|row| *row == Row::Header);
        self.header_w = header.map_or(0.0, |i| measure.width(&self.labels[i], shield_nav::HEADER_SIZE, false));
        let lines: Vec<Line> = self.rows.iter().map(Row::line).collect();
        self.tops = shield_nav::tops(&lines);
    }

    fn library_key(&mut self, sid: ServerId, key: i64) -> u32 {
        let slot = self.libraries.iter().position(|&l| l == (sid, key)).unwrap_or_else(|| {
            self.libraries.push((sid, key));
            self.libraries.len() - 1
        });
        LIBRARY_BASE + slot as u32
    }

    fn index_of(&self, elem: u32) -> Option<usize> {
        self.keys.iter().position(|&k| k == elem).filter(|&i| self.rows[i].line().focusable())
    }

    /// The row the panel opens on: the current page's, else Home's.
    fn current_index(&self) -> usize {
        self.rows.iter().position(|row| row.is(self.arg.current))
            .or_else(|| self.rows.iter().position(|row| *row == Row::Home))
            .unwrap_or(0)
    }

    fn row_rect(&self, i: usize) -> Rect {
        shield_nav::line_rect(self.tops[i], self.rows[i].line(), self.scroll)
    }

    /// Keep the focused row inside the frame.
    fn reveal(&mut self, elem: u32) {
        if let Some(i) = self.index_of(elem) {
            self.scroll = shield_nav::scroll_for(self.tops[i], self.rows[i].line().height(), self.scroll);
        }
    }

    fn profile(&self) -> ProfileChipRead<'_> {
        ProfileChipRead { src: self.arg.profile.src, thumb: &self.arg.profile.thumb,
            initial: &self.initial, name: &self.name, name_w: 0.0 }
    }

    /// OK on a row: ask the application to go there, and dismiss.
    fn activate<H: DirectoryLike>(&mut self, elem: u32, fx: &mut Effects<'_, H>) {
        if let Some(go) = self.index_of(elem).and_then(|i| self.rows[i].go()) {
            fx.push(Fx::App(AppFx::Loop(LoopReq::ShieldNav(go))));
        }
        fx.push(Fx::Nav(NavOp::Dismiss(self.entry)));
    }

    /// The focused row's index, for a probe or a test: a READ of the cursor the engine holds.
    pub fn focused_row(&self, focus: Option<FocusKey<u32>>) -> Option<usize> {
        focus.filter(|k| k.entry == self.entry).and_then(|k| self.index_of(k.elem))
    }

    /// Where focused row `i` would send the application, for a test.
    #[cfg(any(test, feature = "test-support"))]
    pub fn go_at(&self, i: usize) -> Option<Go> {
        self.rows.get(i).and_then(Row::go)
    }

    /// The focus key of the row that goes to `go`, for a test or a scripted walk.
    #[cfg(any(test, feature = "test-support"))]
    pub fn key_of(&self, go: Go) -> Option<u32> {
        self.rows.iter().position(|row| row.go() == Some(go)).map(|i| self.keys[i])
    }

    /// Row `i`'s drawn words, for a test.
    #[cfg(any(test, feature = "test-support"))]
    pub fn label_at(&self, i: usize) -> Option<&str> {
        self.labels.get(i).and_then(|label| label.to_str().ok())
    }

    /// Each row's drawn rect at the current scroll, for a geometry test.
    #[cfg(any(test, feature = "test-support"))]
    pub fn row_rects(&self) -> Vec<Rect> {
        (0..self.rows.len()).map(|i| self.row_rect(i)).collect()
    }
}

impl<H: DirectoryLike> Machine<H> for ShieldNavScreen {
    type Ev = ScreenEvent<H>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        match ev {
            ScreenEvent::Tick(_) => {
                let directory = H::directory(cx);
                if self.built_for != Some(Self::publication(directory)) {
                    self.rebuild(directory, cx.measure);
                    fx.invalidate(plx_machine::present::Provenance::Landing(fx.from()));
                }
                if let Some(key) = cx.focus.current.filter(|key| key.entry == self.entry) {
                    self.reveal(key.elem);
                }
            }
            ScreenEvent::FocusMoved { to, .. } => {
                self.reveal(to.elem);
                fx.invalidate(plx_machine::present::Provenance::Input);
            }
            ScreenEvent::Activate(elem) => self.activate(*elem, fx),
            ScreenEvent::PressCommit(_) => {
                if let Some(key) = cx.focus.current.filter(|key| key.entry == self.entry) {
                    self.activate(key.elem, fx);
                }
            }
            ScreenEvent::Input(input) => {
                if let InputKind::Key { key, edge: Edge::Down, .. } = input.kind {
                    match key {
                        // BACK closes, and focus returns to the page where it was
                        Key::Back => {
                            fx.push(Fx::Nav(NavOp::Dismiss(self.entry)));
                            return Handled::Yes;
                        }
                        // RIGHT closes too, except on the profile row, which it opens like OK
                        Key::Right => {
                            match cx.focus.current.filter(|key| key.entry == self.entry) {
                                Some(focus) if focus.elem == ACCOUNT => self.activate(ACCOUNT, fx),
                                _ => fx.push(Fx::Nav(NavOp::Dismiss(self.entry))),
                            }
                            return Handled::Yes;
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Handled::No
    }
}

impl<H: DirectoryLike> Focusable<H> for ShieldNavScreen {
    fn groups(&self, _cx: &Cx<'_, H>, out: &mut Vec<GroupSpec>) {
        out.push(GroupSpec {
            id: GroupId(0),
            kind: GroupKind::Column,
            seat: Seat::Remembered,
            reachable: AxisMask::BOTH,
            edge: [EdgeRule::Stop; 4],
            extent: shield_nav::PANEL,
            len: self.rows.iter().filter(|row| row.line().focusable()).count(),
            elem: ElemKind::Bare,
        });
    }
    fn group_of(&self, elem: &u32, _: &Cx<'_, H>) -> Option<GroupId> {
        self.index_of(*elem).map(|_| GroupId(0))
    }
    /// UP and DOWN walk the rows, skipping the header; LEFT and RIGHT never move.
    fn neighbour(&self, key: FocusKey<u32>, dir: Dir, _: &Cx<'_, H>) -> Step<u32> {
        let Some(i) = self.index_of(key.elem) else { return Step::Edge };
        let next = match dir {
            Dir::Up => (0..i).rev().find(|&j| self.rows[j].line().focusable()),
            Dir::Down => (i + 1..self.rows.len()).find(|&j| self.rows[j].line().focusable()),
            Dir::Left | Dir::Right => None,
        };
        next.map_or(Step::Edge, |j| Step::Move(FocusKey { entry: self.entry, elem: self.keys[j] }))
    }
    fn place(&self, elem: &u32, _: &Cx<'_, H>, _: At) -> Option<Placed> {
        let i = self.index_of(*elem)?;
        let rect = self.row_rect(i);
        Some(Placed { rect, rest_rect: rect, clip: shield_nav::PANEL_CLIP, index: Some(i as u32) })
    }
    fn reconcile(&self, want: FocusKey<u32>, _: &Cx<'_, H>) -> FocusKey<u32> {
        if self.index_of(want.elem).is_some() {
            want
        } else {
            FocusKey { entry: self.entry, elem: self.keys[self.current_index()] }
        }
    }
    /// The panel opens on the current page's row: Home on Home, the library inside one.
    fn seat(&self, _: GroupId, _: Placed, _: &Cx<'_, H>) -> FocusKey<u32> {
        FocusKey { entry: self.entry, elem: self.keys[self.current_index()] }
    }
    /// The panel is the Shield layout's navigation, so a row answers the strip's own name for its
    /// destination in the `nav` namespace (`nav.home`, `nav.search`, `nav.watchlist`, `nav.profile`),
    /// Settings `nav.settings`, Live TV `nav.livetv` (the page's own word) and a library
    /// `nav.library.<n>`, its place among the panel's libraries.
    fn a11y(&self, elem: &u32, _: &Cx<'_, H>) -> Option<A11y<'_>> {
        let i = self.index_of(*elem)?;
        let path = A11yPath::new();
        let path = match &self.rows[i] {
            Row::Account => path.name("profile"),
            Row::Watchlist => path.name("watchlist"),
            Row::Search => path.name("search"),
            Row::Home => path.name("home"),
            Row::Settings => path.name("settings"),
            Row::LiveTv => path.name("livetv"),
            Row::Library { .. } => path.name("library")
                .index(self.rows[..i].iter().filter(|row| matches!(row, Row::Library { .. })).count()),
            Row::Header => return None,
        };
        let label = self.labels.get(i).map(|label| label.to_string_lossy());
        Some(match label {
            Some(label) => A11y::new(path, Role::Row).with_label(label),
            None => A11y::new(path, Role::Row),
        })
    }
    fn a11y_elems(&self, g: GroupId, _: &Cx<'_, H>, out: &mut Vec<u32>) {
        if g == GroupId(0) {
            out.extend(self.keys.iter().enumerate().filter(|(i, _)| self.rows[*i].line().focusable()).map(|(_, key)| *key));
        }
    }
}

impl<H: DirectoryLike> Screen<H> for ShieldNavScreen {
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
    fn name(&self) -> &'static str {
        crate::registry::word::SHIELD_NAV
    }
    /// The strip's namespace: in the Shield layout the panel stands where the strip would.
    fn a11y_ns(&self) -> &'static str {
        "nav"
    }
    fn state(&self) -> &dyn LogicalState {
        self
    }
    fn crumb(&self, _: &Cx<'_, H>) -> Option<Cow<'_, str>> {
        None
    }
    /// The page behind is dimmed to half; the panel itself is opaque, so nothing is lifted out of
    /// the dim.
    fn scrim(&self) -> Scrim {
        Scrim::dim(plx_ui::theme::underlay::DIM_SHEET)
    }
    fn prepare(&mut self, _: &mut Budget, _: &Cx<'_, H>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        let p = f.painter.alpha(f.page_alpha);
        shield_nav::draw_ground(p);
        let focus = f.cx.focus.current.filter(|key| key.entry == self.entry).map(|key| key.elem);
        let mut stops = Vec::new();
        {
            let _clip = f.clip(p, shield_nav::PANEL_CLIP);
            for i in 0..self.rows.len() {
                let r = self.row_rect(i);
                if r.y + r.h < shield_nav::PANEL_CLIP.y || r.y > shield_nav::PANEL_CLIP.y + shield_nav::PANEL_CLIP.h {
                    continue;
                }
                let row = &self.rows[i];
                let state = if focus == Some(self.keys[i]) {
                    State::Focused
                } else if row.is(self.arg.current) {
                    State::Current
                } else {
                    State::Idle
                };
                match row {
                    Row::Header => shield_nav::draw_header(p, r.y, &self.labels[i], self.header_w),
                    Row::Account => shield_nav::draw_account(p, r, self.profile(), state),
                    _ => shield_nav::draw_item(p, r, row.glyph(), &self.labels[i], state),
                }
                if row.line().focusable() {
                    stops.push(Stop {
                        key: FocusKey { entry: self.entry, elem: self.keys[i] },
                        rect: r,
                        rest_rect: r,
                        clip: shield_nav::PANEL_CLIP,
                        hover: Hover::Focus,
                        activate: Activate::Immediate,
                    });
                }
            }
        }
        for stop in stops {
            f.stop(p, stop);
        }
    }
    fn render(&self) -> RenderStrategy {
        RenderStrategy::Page
    }
}

impl LogicalState for ShieldNavScreen {
    fn write(&self, c: &mut Canon) {
        c.seq(self.keys.len());
        for &key in &self.keys {
            c.u32(key);
        }
        c.seq(self.libraries.len());
        for &(sid, key) in &self.libraries {
            c.u32(sid.raw() as u32).u64(key as u64);
        }
        c.f32(self.scroll);
    }
    fn probe(&self, out: &mut String) {
        out.push_str("shield_nav");
    }
}

#[cfg(test)]
#[path = "shield_nav_tests.rs"]
pub(crate) mod tests;
