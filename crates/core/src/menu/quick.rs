//! DeadRally's quick screens (docs/design/2026-12-30-quick-screens-design.md): a key pressed where
//! the original makes the player wait between the shop and a race, or on the way back, goes on at
//! once. Nothing is left out for it. The original's ticks that are left of the wait or the fade
//! run as ever, only several in one, so the game, its `rand()`, its clock and what the screen shows
//! at the end are the same.

use super::hall_of_fame::Wipe;
use super::quick_race;
use super::sign_up::Phase;
use super::{Menu, State};
use crate::race::Passage;

/// How many of the original's ticks run in one while a fade is cut short: one of 50 steps then
/// takes five ticks, and is still seen.
const PACE: u32 = 10;

/// What one press cuts short: waits and fades with nothing to read or to answer between them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stretch {
    /// The fades between the shop, the market and the results.
    Fades,
    /// A screen wiped in.
    Wipe,
    /// The places in the races filling once the player has signed up, and the wait after that.
    SignedUp,
    /// The wait before an offer's question.
    Offer,
    /// The race's preview held and its way out.
    Preview,
    Race(Passage),
}

impl Menu {
    /// The stretch the menu is in, if one can be cut short there.
    fn stretch(&self) -> Option<Stretch> {
        Some(match self.state {
            State::MarketFadeOut { .. }
            | State::MarketFadeIn { .. }
            | State::MarketLeave { .. }
            | State::ShopFadeIn { .. }
            | State::ResultsFadeIn { .. }
            | State::ResultsOut { .. }
            | State::NoSignUpFade { .. }
            | State::AdversaryOut { .. } => Stretch::Fades,
            State::Wipe {
                wipe: Wipe::SignUp | Wipe::Preview | Wipe::Adversary,
                ..
            } => Stretch::Wipe,
            State::SignUp {
                phase: Phase::Filling,
                ..
            }
            | State::Linger { .. } => Stretch::SignedUp,
            State::OfferWait { .. } => Stretch::Offer,
            State::PreviewWait
            | State::PreviewHold { .. }
            | State::ToBlack { .. }
            | State::QuickRace(quick_race::Step::ToBlack { .. }) => Stretch::Preview,
            State::Race { .. } | State::QuickRace(quick_race::Step::Race { .. }) => {
                Stretch::Race(self.race.as_ref()?.passage()?)
            }
            _ => return None,
        })
    }

    /// Whether nothing moves on the screen, so that the wait may end at once.
    fn stands(&self) -> bool {
        match self.state {
            State::Linger { .. } | State::OfferWait { .. } | State::PreviewHold { .. } => true,
            State::ResultsOut { fade, .. } => !fade && !self.newly_leading,
            _ => false,
        }
    }

    /// A key pressed since the last tick cuts the stretch short, if there is one, and does nothing
    /// else: neither held nor repeated does it act on what comes after.
    pub(super) fn cut_short(&mut self) {
        let pressed = self.keys.take_go_on();
        if !pressed || !self.quick_screens || self.campaign.windows_version {
            return;
        }
        if let Some(stretch) = self.stretch() {
            self.keys.end_go_on();
            self.cut = Some(stretch);
        }
    }

    /// After a tick in a stretch cut short, more of its ticks. A race runs its own at that pace.
    pub(super) fn go_faster(&mut self) {
        let mut steps = 1;
        while self.cut.is_some() && self.cut == self.stretch() {
            if matches!(self.cut, Some(Stretch::Race(_))) {
                return;
            }
            if !self.stands() {
                if steps == PACE {
                    return;
                }
                steps += 1;
            }
            self.sound.pass_over(1);
            self.step();
        }
        self.cut = None;
    }

    /// How many of its waits the race runs in a tick.
    pub(super) fn race_pace(&self) -> u32 {
        if matches!(self.cut, Some(Stretch::Race(_))) {
            PACE
        } else {
            1
        }
    }
}
