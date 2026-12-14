//! The four card shelves of [`super::DetailScreen`] (Related, the member collection, Extras and
//! Cast), and in the Shield layout a show's season posters, as content for `plx_ui::cards::Shelf`:
//! each shelf's cards read over the published [`Detail`] and the page's element interning. The screen keeps what is not a card — the
//! headings, the vertical flow, the focus groups and the press actions.
use std::borrow::Cow;
use std::collections::HashMap;

use plx_data::metadata::Detail;
use plx_data::pms::PmsMovie;
use plx_machine::machine::{EntryId, FocusKey, Host, Measure, PressRead};
use plx_ui::a11y::{A11y, A11yPath};
use plx_ui::cards::{self as ui_cards, RowStyle, TileLabel};
use plx_ui::cards::{CardSource, Tile};
use plx_ui::widgets::Art;
use plx_ui::Painter;

use super::{cast, collection, extras, related, season};
use crate::registry::tile_facts;

/// Which of the page's shelves a [`Cards`] reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Which {
    Related,
    Collection,
    Extras,
    Cast,
    /// A show's seasons as captioned posters: the Shield layout's Show tab only
    /// (`super::shield::show`), drawn from the catalog rows [`Cards::with_rows`] hands in.
    Seasons,
}

impl Which {
    /// The shelf's name in the page's accessibility ids (`detail.related.card.3`).
    pub(super) const fn a11y_name(self) -> &'static str {
        match self {
            Which::Related => "related",
            Which::Collection => "collection",
            Which::Extras => "extras",
            Which::Cast => "cast",
            Which::Seasons => "seasons",
        }
    }

    /// The shelf's tile style, the one its group, its placement and its draw all read.
    pub(super) const fn style(self) -> &'static RowStyle {
        match self {
            Which::Related | Which::Collection => &RowStyle::HOME,
            Which::Extras => &RowStyle::EPISODE,
            Which::Cast => &RowStyle::CAST,
            Which::Seasons => &plx_ui::shield_detail::POSTER,
        }
    }
}

/// One shelf's cards. `key_by_local` and `local_by_key` are the page's published projections
/// ([`super::DetailScreen::sync_keys`]): card `i` is the local element `Which`'s `elem(i)` names,
/// shown under the interned engine key the projection maps it to.
pub(super) struct Cards<'a> {
    policy: plx_ui::caption_policy::CaptionPolicy,
    which: Which,
    d: &'a Detail,
    key_by_local: &'a HashMap<u32, u32>,
    local_by_key: &'a HashMap<u32, u32>,
    len: usize,
    /// The top of the tiles and the live press dip, which the cast names under them need.
    row_y: f32,
    entry: EntryId,
    press: PressRead<u32>,
    /// The page wears the Shield dress: every poster and headshot is captioned under it
    /// ([`plx_ui::shield_detail::draw_caption`]) and no focused label block is drawn.
    shield: bool,
    /// The season posters' catalog rows ([`Which::Seasons`]; empty for every other shelf).
    rows: &'a [PmsMovie],
}

impl<'a> Cards<'a> {
    /// **Card `i`'s accessibility projection**, `<shelf>.card.<n>` ([`Which::a11y_name`]), given its
    /// shape by the shared [`card_a11y`](ui_cards::card_a11y): the page composes its own shelves, so it
    /// supplies the section. `n` is the card's place in the shelf's listing (the Related tail's
    /// window pages: [`CardSource::global`](ui_cards::CardSource::global)), so a card off screen has
    /// its id as well and a window that pages never gives one id to another title.
    pub(super) fn a11y_card<H: Host<Elem = u32>>(&self, i: usize) -> A11y<'static> {
        ui_cards::card_a11y::<H, _>(A11yPath::new().name(self.which.a11y_name()), self, i)
    }

    /// The inverse of [`Self::a11y_card`]'s index: the shelf's window index of the card at listing
    /// position `listing`, or `None` when the window does not hold it.
    pub(super) fn window_index<H: Host<Elem = u32>>(&self, listing: usize) -> Option<usize> {
        ui_cards::card_window_index::<H, _>(self, listing)
    }

    /// How many cards the shelf holds (`CardSource::len`, for a caller with no host type at hand).
    pub(super) fn count(&self) -> usize {
        self.len
    }

    pub(super) fn new(
        which: Which,
        d: &'a Detail,
        policy: plx_ui::caption_policy::CaptionPolicy,
        key_by_local: &'a HashMap<u32, u32>,
        local_by_key: &'a HashMap<u32, u32>,
    ) -> Self {
        let mut cards = Self { policy, which, d, key_by_local, local_by_key, len: 0, row_y: 0.0, entry: EntryId(0), press: PressRead::default(), shield: false, rows: &[] };
        let n = match which {
            Which::Related => d.related.len(),
            Which::Collection => collection::len(d),
            Which::Extras => extras::len(d),
            Which::Cast => d.credits_len(),
            Which::Seasons => d.seasons.len(),
        };
        // The projections are rebuilt on every landing (`StoreChanged` -> `sync_keys`), but the app
        // pumps the Metadata store and then draws in the same loop turn, one frame before that
        // notice reaches the screen (`app::run`: `loop_requests`, then `draw`). For that draw the
        // published list can outrun the keys: show the keyed prefix, never a card with no key and
        // not the whole shelf blanked (which would also snap a focused pop to rest).
        let keyed = |i: usize| cards.local(i).is_some_and(|local| key_by_local.contains_key(&local));
        cards.len = if n == 0 || keyed(n - 1) { n } else { (0..n).take_while(|&i| keyed(i)).count() };
        cards
    }

    /// The season posters' rows ([`Which::Seasons`]), one per season (a card whose row has not been
    /// built yet draws the bare poster).
    pub(super) fn with_rows(mut self, rows: &'a [PmsMovie]) -> Self {
        self.rows = rows;
        self
    }

    /// The cards as the Shield dress draws them ([`Cards::shield`]).
    pub(super) fn shielded(mut self, on: bool) -> Self {
        self.shield = on;
        self
    }

    /// Where the shelf's tiles are drawn (`row_y`, in the painter's space) and the frame's press,
    /// whose dip lands on one tile only: the pressed one, focused or not.
    pub(super) fn drawn_at(mut self, row_y: f32, entry: EntryId, press: PressRead<u32>) -> Self {
        self.row_y = row_y;
        self.entry = entry;
        self.press = press;
        self
    }

    fn local(&self, i: usize) -> Option<u32> {
        match self.which {
            Which::Related => related::elem(i),
            Which::Collection => collection::elem(i),
            Which::Extras => extras::elem(i),
            Which::Cast => cast::elem(i),
            Which::Seasons => season::elem(i),
        }
    }

    fn locate(&self, local: u32) -> Option<usize> {
        match self.which {
            Which::Related => related::locate(local),
            Which::Collection => collection::locate(local),
            Which::Extras => extras::locate(local),
            Which::Cast => cast::locate(local),
            Which::Seasons => season::locate(local),
        }
    }

    /// **A Shield poster's caption** (Related and the collection's members): its name over the
    /// second line the Under posters setting words ([`shield_policy`](crate::registry::captions::shield_policy)).
    pub(super) fn shield_label(&self, i: usize) -> Option<TileLabel> {
        let policy = crate::registry::captions::shield_policy(&self.policy);
        self.movies().get(i).map(|m| crate::registry::captions::label(&policy, &tile_facts::caption_facts(m), None))
    }

    fn movies(&self) -> &'a [PmsMovie] {
        match self.which {
            Which::Related => &self.d.related,
            Which::Collection => collection::members(self.d),
            Which::Seasons => self.rows,
            Which::Extras | Which::Cast => &[],
        }
    }
}

impl<H: Host<Elem = u32>> CardSource<H> for Cards<'_> {
    fn len(&self) -> usize {
        self.len
    }

    /// The Related row is its head, then the listing from its tail window: a tail card sits at
    /// the head's length plus the tail position it was read at.
    fn global(&self, i: usize) -> usize {
        let tail = &self.d.related_tail;
        if self.which != Which::Related || i < tail.head {
            return i;
        }
        tail.head + tail.positions.get(i - tail.head).copied().unwrap_or(tail.offset + i - tail.head)
    }

    fn elem(&self, i: usize) -> u32 {
        let local = self.local(i).unwrap_or_default();
        self.key_by_local.get(&local).copied().unwrap_or(local)
    }

    fn index_of(&self, e: &u32) -> Option<usize> {
        let local = *self.local_by_key.get(e)?;
        self.locate(local).filter(|&i| i < self.len)
    }

    /// The Related row is its head and a window of its tail: away from the tail's start, the
    /// window's first card is not the card after the head's last.
    fn gap_before(&self, i: usize) -> bool {
        let tail = &self.d.related_tail;
        self.which == Which::Related && i > 0 && i == tail.head && tail.offset > 0
    }

    fn art(&self, i: usize) -> Art<'_> {
        match self.which {
            Which::Related | Which::Collection | Which::Seasons => Art::Poster(self.movies().get(i).map(tile_facts::of)),
            Which::Extras => extras::art(self.d, i),
            Which::Cast => cast::art(self.d, i),
        }
    }

    fn label(&self, i: usize) -> TileLabel {
        if self.shield && self.which != Which::Extras {
            // captioned under every card (`overlay`), not as the focused block
            return TileLabel::default();
        }
        match self.which {
            // a poster: the one Under posters builder (a missing index is the nameless tile)
            Which::Related | Which::Collection => match self.movies().get(i) {
                Some(m) => crate::registry::captions::label(&self.policy, &tile_facts::caption_facts(m), None),
                None => TileLabel::default(),
            },
            Which::Extras => extras::label(self.d, i),
            // the names are drawn under every headshot (`overlay`), not as the focused block; a
            // season poster is captioned the same way
            Which::Cast | Which::Seasons => TileLabel::default(),
        }
    }

    /// Only Related has anything behind its cards: the tail of the hubs' own listings.
    fn more(&self) -> bool {
        self.which == Which::Related && self.d.related_tail.more
    }

    fn page_epoch(&self) -> u32 {
        if self.which == Which::Related { self.d.related_tail.epoch } else { 0 }
    }

    fn progress(&self, i: usize) -> Option<f32> {
        match self.which {
            Which::Related | Which::Collection => self.movies().get(i).and_then(|m| m.resume_frac()),
            Which::Extras | Which::Cast | Which::Seasons => None,
        }
    }

    /// The item's own title, whatever the label block shows: the cast's names are drawn under every
    /// headshot (`overlay`), so theirs is the credit's name.
    fn a11y_title(&self, i: usize) -> Option<Cow<'_, str>> {
        let title = match self.which {
            Which::Related | Which::Collection => self.movies().get(i).map(|m| m.title.as_str()),
            Which::Seasons => self.d.seasons.get(i).map(|s| s.title.as_str()),
            Which::Extras => self.d.extras.get(i).map(|e| e.title.as_str()),
            Which::Cast => self.d.credit(i).map(|c| c.tag.as_str()),
        };
        title.map(Cow::Borrowed)
    }

    /// The item's ratingKey: what a by-id press names to stay on the title it read. A headshot has
    /// none (a person is not a ratingKey), and neither has a card whose key the server left empty.
    fn subject(&self, i: usize) -> Option<Cow<'_, str>> {
        let rk = match self.which {
            Which::Related | Which::Collection => self.movies().get(i)?.rk.as_str(),
            Which::Seasons => self.d.seasons.get(i)?.rk.as_str(),
            Which::Extras => self.d.extras.get(i)?.rk.as_str(),
            Which::Cast => return None,
        };
        (!rk.is_empty()).then_some(Cow::Borrowed(rk))
    }

    fn overlay(&self, p: Painter, i: usize, tile: &Tile, measure: &dyn Measure) {
        if self.shield {
            let caption = match self.which {
                Which::Related | Which::Collection => {
                    if let Some(label) = self.shield_label(i) {
                        plx_ui::shield_browse::draw_caption(p, tile.rect, tile.scale, &label, tile.focused, measure);
                    }
                    return;
                }
                Which::Cast => self.d.credit(i).map(|c| (Cow::Borrowed(c.tag.as_str()), Cow::Borrowed(self.d.credit_role(i).unwrap_or("")))),
                // the season's name over its episode count
                Which::Seasons => self.d.seasons.get(i).map(|s| {
                    let count = if s.leaf_count > 0 { plx_os::i18n::msg::browse_detail_episodes(s.leaf_count) } else { String::new() };
                    (Cow::Borrowed(s.title.as_str()), Cow::Owned(count))
                }),
                Which::Extras => None,
            };
            if let Some((title, sub)) = caption {
                plx_ui::shield_detail::draw_caption(p, tile.rect, tile.scale, &title, &sub, tile.focused, measure);
            }
            return;
        }
        if self.which != Which::Cast {
            return;
        }
        // The name sits on the slot's own centre, dropped by the focus pop alone: the tile's scale
        // less the press dip it was drawn with (only the pressed tile carries one).
        let slot = ui_cards::tile_rect(i, plx_ui::consts::MARGIN_X, cast::SLOT, 0.0, 0.0,
            (RowStyle::CAST.w, RowStyle::CAST.h));
        let key = FocusKey { entry: self.entry, elem: CardSource::<H>::elem(self, i) };
        let pop = tile.scale / self.press.dip_of(&key);
        cast::draw_label(p, self.d, i, slot.x + RowStyle::CAST.w * 0.5, self.row_y - p.dy(), tile.focused, pop, measure);
    }
}
