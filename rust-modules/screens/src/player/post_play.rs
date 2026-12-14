//! **The post-play page** (`layout.post_play`, the built-in Shield HUD's): what the player shows in place of the
//! transport while an episode's credits offer its successor. Its content and paint are `plx_appkit::post_play`; what a
//! key does on it and when it shows are here.
//!
//! - It shows while the control row's occupant is the Up Next offer (the credits, [`ControlSlot::UpNext`]), a
//!   successor is queued, and no failure read-out owns the frame. A package without `layout.post_play` (classic) never
//!   shows it, and keeps its Up Next pair in the row.
//! - Its focus starts on *Up Next*; LEFT and RIGHT walk the two leading cards and the On Deck row, DOWN goes down to
//!   the row and UP back. The Up Next countdown runs only while *Up Next* holds focus: moving off it cancels it, as
//!   taking hold of *Watch Credits* does in the row.
//! - OK plays what the focused card names ([`PostPlayReq`]); BACK dismisses the offer (the credits play on under the
//!   ordinary transport).
//! - While it stands its cards are the page's only stops ([`GROUP_POST`]): the transport's scrubber, row and tabs are
//!   not drawn and are not declared, a pointer click on a card focuses it and plays it, and the accessibility ids are
//!   `postplay.just_played`, `postplay.up_next` and `postplay.deck.<i>`, each naming the title its OK starts.
//! - The end of the stream is the ordinary end under every package (`app::playback::finish_playback`): the successor
//!   starts unless Next episode is *Off* or Passout protection holds the advance back, which leave the player. The page
//!   never holds the ended stream, so nothing can leave a viewer on it once the episode is over.

use plx_appkit::player_hud::{self, ControlSlot};
use plx_appkit::post_play::PostPlayModel;
use plx_machine::machine::{By, Canon, Cx, Edge, Effects, GroupId, Handled};
use plx_ui::a11y::{A11y, A11yPath, Role};
use plx_ui::consts;
use plx_ui::screen::{AxisMask, EdgeRule, GroupKind, GroupSpec, Placed, Seat};
use plx_ui::shield_postplay::{deck_scroll_for, PostFocus};
use plx_ui::Rect;

use super::{input, PlayerScreen};
use crate::registry::{AppLike, PlayerLike, PlayerReq, PostPlayReq};

/// The page's state on the player's instance.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PostState {
    /// On screen at the last Tick: the edge that seats its focus.
    pub shown: bool,
    pub focus: PostFocus,
    /// The On Deck row's scroll.
    pub scroll: f32,
    /// What the page shows, re-read each Tick while it is up and replaced only when it changed (a card's artwork is
    /// admitted by the identity of its path).
    pub model: Option<PostPlayModel>,
}

/// **The page's focus group**, the only one declared while it stands: its cards, addressed [`post_elem`]. The page
/// walks them itself (`post_key`), so the engine only holds the card the page has focused, for a by-id focus or press,
/// a pointer click and the accessibility projection.
pub(super) const GROUP_POST: GroupId = GroupId(7);
/// The first card's address: *Just Played*, then *Up Next*, then the On Deck row's cards in order.
pub(super) const ELEM_POST_BASE: u32 = 50_000;
const ELEM_POST_END: u32 = ELEM_POST_BASE + 2 + plx_appkit::post_play::DECK_MAX as u32;

/// The element that holds `focus`.
pub(super) fn post_elem(focus: PostFocus) -> u32 {
    ELEM_POST_BASE
        + match focus {
            PostFocus::JustPlayed => 0,
            PostFocus::UpNext => 1,
            PostFocus::Deck(i) => 2 + i as u32,
        }
}

/// The card element `elem` addresses, `None` for an element that is not one of the page's.
pub(super) fn post_focus_of(elem: u32) -> Option<PostFocus> {
    match elem {
        ELEM_POST_BASE => Some(PostFocus::JustPlayed),
        e if e == ELEM_POST_BASE + 1 => Some(PostFocus::UpNext),
        e if (ELEM_POST_BASE + 2..ELEM_POST_END).contains(&e) => Some(PostFocus::Deck((e - ELEM_POST_BASE - 2) as usize)),
        _ => None,
    }
}

/// PURE: where a direction moves the page's focus, the On Deck row `n` cards long.
pub fn post_move(focus: PostFocus, key: consts::Key, n: usize) -> PostFocus {
    use consts::Key;
    match (focus, key) {
        (PostFocus::Deck(0), Key::Up) => PostFocus::JustPlayed,
        (PostFocus::Deck(_), Key::Up) => PostFocus::UpNext,
        (PostFocus::Deck(i), Key::Left { .. }) => PostFocus::Deck(i.saturating_sub(1)),
        (PostFocus::Deck(i), Key::Right { .. }) => PostFocus::Deck((i + 1).min(n.saturating_sub(1))),
        (PostFocus::JustPlayed, Key::Down) if n > 0 => PostFocus::Deck(0),
        (PostFocus::UpNext, Key::Down) if n > 0 => PostFocus::Deck(1.min(n - 1)),
        (PostFocus::UpNext, Key::Left { .. }) => PostFocus::JustPlayed,
        (PostFocus::JustPlayed, Key::Right { .. }) => PostFocus::UpNext,
        (f, _) => f,
    }
}

impl PlayerScreen {
    /// Is the post-play page on screen (the gates in the module doc)?
    pub fn post_play_up(&self, ps: &plx_media::route::PlaybackSession) -> bool {
        self.compiled.post_play()
            && !plx_media::route::is_live(ps)
            && plx_media::route::up_next(ps).is_some()
            && matches!(self.slot, ControlSlot::UpNext(_))
            && !player_hud::readout_owns_frame(self.busy)
    }

    /// The page's half of the Tick, ahead of the countdown: its focus is seated as it appears, and its content is
    /// re-read while it stands.
    pub(super) fn post_tick<H: PlayerLike + crate::registry::MetadataLike>(&mut self, cx: &Cx<'_, H>) {
        if !self.compiled.post_play() {
            return;
        }
        let ps = H::session(cx);
        let up = self.post_play_up(ps);
        if up && !self.post.shown {
            self.post.focus = PostFocus::UpNext;
            self.post.scroll = 0.0;
        }
        self.post.shown = up;
        if up {
            let model = plx_appkit::post_play::model(ps, H::metadata(cx), H::on_deck_hubs(cx));
            if model != self.post.model {
                self.post.model = model;
            }
            let n = self.deck_len();
            if let PostFocus::Deck(i) = self.post.focus {
                if n == 0 {
                    self.post.focus = PostFocus::UpNext;
                } else if i >= n {
                    self.post.focus = PostFocus::Deck(n - 1);
                }
            }
        } else {
            self.post.model = None;
        }
    }

    fn deck_len(&self) -> usize {
        self.post.model.as_ref().map_or(0, |m| m.deck.len())
    }

    /// The page's content while it stands.
    fn post_model(&self) -> Option<&PostPlayModel> {
        self.post.model.as_ref().filter(|_| self.post.shown)
    }

    /// **The page's group**, while it stands: its two leading cards and the On Deck row.
    pub(super) fn post_group(&self) -> Option<GroupSpec> {
        let model = self.post_model()?;
        let len = 2 + model.deck.len();
        let extent = (0..len as u32).filter_map(|i| self.post_place(ELEM_POST_BASE + i)).map(|p| p.rect).reduce(|a, b| a.union(b))?;
        Some(GroupSpec {
            id: GROUP_POST,
            kind: GroupKind::Free,
            seat: Seat::First,
            reachable: AxisMask::BOTH,
            // every direction is the page's own (`post_key` answers it before the engine is asked)
            edge: [EdgeRule::Screen; 4],
            extent,
            len,
            elem: plx_ui::screen::ElemKind::Control,
        })
    }

    /// Where card `elem` is drawn (`plx_ui::shield_postplay`'s rects, the focused one popped), while the page stands.
    pub(super) fn post_place(&self, elem: u32) -> Option<Placed> {
        let model = self.post_model()?;
        let focus = post_focus_of(elem)?;
        let rest = match focus {
            PostFocus::JustPlayed => plx_ui::shield_postplay::just_played_rect(),
            PostFocus::UpNext => plx_ui::shield_postplay::up_next_rect(),
            PostFocus::Deck(i) if i < model.deck.len() => plx_ui::shield_postplay::deck_rect(i, self.post.scroll),
            PostFocus::Deck(_) => return None,
        };
        let rect = plx_ui::shield_postplay::drawn(rest, focus == self.post.focus);
        Some(Placed { rect, rest_rect: rest, clip: Rect::FULL, index: None })
    }

    /// The page's cards in index order, while it stands.
    pub(super) fn post_elems(&self, out: &mut Vec<u32>) {
        if let Some(model) = self.post_model() {
            out.extend((0..2 + model.deck.len() as u32).map(|i| ELEM_POST_BASE + i));
        }
    }

    /// **A card's accessibility projection**: `postplay.just_played`, `postplay.up_next`, `postplay.deck.<i>`, labelled
    /// with the card's title and naming as its subject the title its OK starts (the ended episode again, which is the
    /// item playing when its descriptor has not landed, its successor, the On Deck item).
    pub(super) fn post_a11y(&self, elem: u32, ps: &plx_media::route::PlaybackSession) -> Option<A11y<'_>> {
        let model = self.post_model()?;
        let path = A11yPath::new().name("postplay");
        let (path, card) = match post_focus_of(elem)? {
            PostFocus::JustPlayed => (path.name("just_played"), &model.just_played),
            PostFocus::UpNext => (path.name("up_next"), &model.up_next),
            PostFocus::Deck(i) => (path.name("deck").index(i), model.deck.get(i)?),
        };
        let item = A11y::new(path, Role::Card).with_label(card.title.as_str());
        let rk = Some(card.rk.clone()).filter(|rk| !rk.is_empty());
        let rk = if post_focus_of(elem) == Some(PostFocus::JustPlayed) { rk.or_else(|| super::playing_rk(ps)) } else { rk };
        Some(super::with_rk(item, rk))
    }

    /// The engine's focus arrived on card `focus` (a by-id focus or press, a pointer click, the page's own re-seat): the
    /// page's focus follows it, and leaving *Up Next* declines the countdown as a direction does.
    pub(super) fn post_focus_moved<H: AppLike>(&mut self, focus: PostFocus, by: By, fx: &mut Effects<'_, H>) {
        if focus == self.post.focus || !self.post.shown {
            return;
        }
        self.post.focus = focus;
        if let PostFocus::Deck(i) = focus {
            self.post.scroll = deck_scroll_for(i, self.post.scroll);
        }
        if focus != PostFocus::UpNext && self.up_next.armed() && matches!(by, By::Dir | By::Pointer | By::Script) {
            self.post_decline();
        }
        fx.invalidate(plx_machine::present::Provenance::Input);
    }

    /// **A pointer click while the page stands**: on a card it focuses that card and plays it, as OK on it does;
    /// anywhere else it is swallowed (not the picture's play/pause).
    pub(super) fn post_click<H: AppLike>(&mut self, hit: Option<u32>, fx: &mut Effects<'_, H>) -> Handled {
        if let Some(focus) = hit.and_then(post_focus_of).filter(|_| self.post_model().is_some()) {
            self.post_focus_moved(focus, By::Pointer, fx);
            self.seat_elem(fx, post_elem(focus));
            self.post_ok(fx);
        }
        Handled::Yes
    }

    /// May the countdown keep running with the page up? Only on *Up Next*, and not under a panel.
    pub(super) fn post_countdown_may_run(&self) -> bool {
        !self.model.covered && self.post.focus == PostFocus::UpNext
    }

    /// The countdown's refusal: the row's pair is declined as a move onto *Watch Credits* declines it.
    pub(super) fn post_decline(&mut self) {
        self.decline_pair();
        self.up_next.cancel();
    }

    /// **The page's keys**, ahead of the transport's: `None` leaves the key to the transport's ladder (play/pause,
    /// STOP, EXIT).
    pub(super) fn post_key<H: AppLike>(&mut self, key: consts::Key, edge: Edge, now: u32, fx: &mut Effects<'_, H>) -> Option<Handled> {
        use consts::Key;
        if !self.post.shown {
            return None;
        }
        match key {
            // the D-pad's; FAST-FORWARD and REWIND (`alt`) are the transport's and fall through to its seek
            Key::Up | Key::Down | Key::Left { alt: false } | Key::Right { alt: false } => {
                if edge != Edge::Up {
                    let to = post_move(self.post.focus, key, self.deck_len());
                    if to != self.post.focus {
                        self.post_focus_moved(to, By::Dir, fx);
                        self.seat_elem(fx, post_elem(to));
                    }
                }
                Some(Handled::Yes)
            }
            Key::Ok => {
                if edge == Edge::Down {
                    self.post_ok(fx);
                }
                Some(Handled::Yes)
            }
            Key::Back => {
                if edge == Edge::Down {
                    if let Some(marker) = self.slot.marker() {
                        self.dismiss_offer(marker, now, fx);
                        self.post.shown = false;
                        self.post.model = None;
                        Self::repair_focus(fx, self.rest_group());
                    }
                }
                Some(Handled::Yes)
            }
            _ => None,
        }
    }

    /// OK on the focused card.
    fn post_ok<H: AppLike>(&mut self, fx: &mut Effects<'_, H>) {
        let req = match self.post.focus {
            PostFocus::UpNext => PostPlayReq::PlayNext,
            PostFocus::JustPlayed => PostPlayReq::Replay,
            PostFocus::Deck(i) => {
                let Some(card) = self.post.model.as_ref().and_then(|m| m.deck.get(i)) else { return };
                PostPlayReq::Play { sid: card.sid, rk: card.rk.clone() }
            }
        };
        Self::ask(fx, PlayerReq::PostPlay(req));
        self.hud.extend(0, input::HUD_LINGER_MS);
    }

    /// The page over the whole frame, when it stands.
    pub(super) fn draw_post_play(&self, now: u32, measure: &dyn plx_machine::machine::Measure) -> bool {
        let Some(model) = self.post.model.as_ref().filter(|_| self.post.shown) else { return false };
        plx_appkit::post_play::draw(model, self.up_next.seconds_left(now), self.post.focus, self.post.scroll, measure);
        true
    }

    /// The page's term of the frame fingerprint: its focus, its row's scroll and the countdown's second.
    pub(super) fn post_fingerprint(&self, now: u32) -> u64 {
        if !self.post.shown {
            return 0;
        }
        let focus = match self.post.focus {
            PostFocus::JustPlayed => 1,
            PostFocus::UpNext => 2,
            PostFocus::Deck(i) => 3 + i as u64,
        };
        let model = self.post.model.as_ref().map_or(0, |m| m.deck.len() as u64 + 1);
        1 + focus * 31 + u64::from(self.post.scroll.to_bits()) * 7 + u64::from(self.up_next.seconds_left(now).unwrap_or(99)) * 131 + model * 977
    }

    /// The page's logical state, written only under a package that has it.
    pub(super) fn write_post(&self, c: &mut Canon) {
        let focus = match self.post.focus {
            PostFocus::JustPlayed => 0,
            PostFocus::UpNext => 1,
            PostFocus::Deck(i) => 2 + i as u32,
        };
        c.bool(self.post.shown).u32(focus).f32(self.post.scroll);
    }
}
