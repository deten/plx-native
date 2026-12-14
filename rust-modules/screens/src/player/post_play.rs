//! **The post-play page** (`layout.post_play`, the built-in Shield HUD's): what the player shows in place of the
//! transport while an episode's credits offer its successor, and holds over the ended stream when the end is the
//! viewer's to choose. Its content and paint are `plx_appkit::post_play`; what a key does on it, when it shows and
//! what the end of the stream does under it are here.
//!
//! - It shows while the control row's occupant is the Up Next offer (the credits, [`ControlSlot::UpNext`]) or the page
//!   is held over the ended stream, a successor is queued, and no failure read-out owns the frame. A package without
//!   `layout.post_play` (classic) never shows it, and keeps its Up Next pair in the row.
//! - Its focus starts on *Up Next*; LEFT and RIGHT walk the two leading cards and the On Deck row, DOWN goes down to
//!   the row and UP back. The Up Next countdown runs only while *Up Next* holds focus: moving off it cancels it, as
//!   taking hold of *Watch Credits* does in the row.
//! - OK plays what the focused card names ([`PostPlayReq`]); BACK over the credits dismisses the offer (the credits
//!   play on under the ordinary transport) and over the ended stream leaves the player.
//! - The end of the stream asks [`eos_hold`]: a running countdown advances as it always has; a cancelled one, or the
//!   *After credits* mode, holds the page, its countdown armed again unless the viewer had cancelled it.

use plx_appkit::player_hud::{self, ControlSlot};
use plx_appkit::post_play::PostPlayModel;
use plx_machine::machine::{Canon, Cx, Edge, Effects, Handled};
use plx_ui::consts;
use plx_ui::shield_postplay::{deck_scroll_for, PostFocus};

use super::{input, PlayerScreen};
use crate::registry::{AppLike, PlayerLike, PlayerReq, PostPlayReq};

/// The page's state on the player's instance.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PostState {
    /// Held over the ended stream ([`EosHold::Open`]).
    pub held: bool,
    /// On screen at the last Tick: the edge that seats its focus.
    pub shown: bool,
    pub focus: PostFocus,
    /// The On Deck row's scroll.
    pub scroll: f32,
    /// What the page shows, re-read each Tick while it is up and replaced only when it changed (a card's artwork is
    /// admitted by the identity of its path).
    pub model: Option<PostPlayModel>,
}

/// What the end of the stream does under the post-play page ([`eos_hold`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EosHold {
    /// The ordinary end: `finish_playback` (advance, or leave).
    Finish,
    /// The page is already held: nothing more.
    Hold,
    /// Hold the page now.
    Open,
}

/// PURE: the end of the stream. `post_play` is the package's `layout.post_play`, `shown`/`held` the page's and `armed`
/// whether its countdown runs. Without the page, with no successor and under *Off* it is the ordinary end.
pub fn eos_hold(post_play: bool, mode: plx_media::route::NextEpisodeMode, has_next: bool, shown: bool, held: bool, armed: bool) -> EosHold {
    use plx_media::route::NextEpisodeMode;
    if !post_play || !has_next || mode == NextEpisodeMode::Off {
        return EosHold::Finish;
    }
    if held {
        return EosHold::Hold;
    }
    match (shown, armed, mode) {
        // the countdown was still running when the credits ran out: the ordinary advance
        (true, true, _) => EosHold::Finish,
        // the viewer cancelled it: the page stays, the choice theirs
        (true, false, _) => EosHold::Open,
        (false, _, NextEpisodeMode::AfterCredits) => EosHold::Open,
        _ => EosHold::Finish,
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
            && (matches!(self.slot, ControlSlot::UpNext(_)) || self.post.held)
            && !player_hud::readout_owns_frame(self.busy)
    }

    /// Is the page held over the ended stream? Its countdown then advances as the row's does (the loop's expiry).
    pub fn post_held(&self) -> bool {
        self.post.held
    }

    /// The end of the stream, asked by the loop ([`eos_hold`] over this instance's state); the loop passes the Next
    /// episode preference it holds, so the screen reads no ambient preference.
    pub fn eos_hold(&self, ps: &plx_media::route::PlaybackSession, mode: plx_media::route::NextEpisodeMode) -> EosHold {
        eos_hold(self.compiled.post_play(), mode, plx_media::route::up_next(ps).is_some(),
            self.post.shown, self.post.held, self.up_next.armed())
    }

    /// **Hold the page over the ended stream**, the loop's answer to [`EosHold::Open`]: it comes up (if it is not
    /// already) on *Up Next*, and its countdown arms on the next Tick unless the viewer had cancelled it.
    pub fn hold_post_play(&mut self) {
        self.post.held = true;
        if !self.post.shown {
            self.post.focus = PostFocus::UpNext;
            self.post.scroll = 0.0;
        }
        self.publish();
    }

    /// The page's half of the Tick, ahead of the countdown: a hold the stream left (a replay, another start) is
    /// released, its focus is seated as it appears, and its content is re-read while it stands.
    pub(super) fn post_tick<H: PlayerLike + crate::registry::MetadataLike>(&mut self, cx: &Cx<'_, H>) {
        if !self.compiled.post_play() {
            return;
        }
        let ps = H::session(cx);
        if self.post.held && plx_media::player::ended(ps) != Some(true) {
            self.post.held = false;
        }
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

    /// May the countdown keep running with the page up? Only on *Up Next*, and not under a panel.
    pub(super) fn post_countdown_may_run(&self) -> bool {
        !self.model.covered && self.post.focus == PostFocus::UpNext
    }

    /// The countdown's refusal: the row's pair is declined as a move onto *Watch Credits* declines it, and a countdown
    /// with no pair under it (the held page) is cancelled outright.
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
                        self.post.focus = to;
                        if let PostFocus::Deck(i) = to {
                            self.post.scroll = deck_scroll_for(i, self.post.scroll);
                        }
                        if to != PostFocus::UpNext && self.up_next.armed() {
                            self.post_decline();
                        }
                        fx.invalidate(plx_machine::present::Provenance::Input);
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
                    if self.post.held {
                        self.leave(fx);
                    } else if let Some(marker) = self.slot.marker() {
                        self.dismiss_offer(marker, now, fx);
                        self.post.shown = false;
                        self.post.model = None;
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
        c.bool(self.post.held).bool(self.post.shown).u32(focus).f32(self.post.scroll);
    }
}
