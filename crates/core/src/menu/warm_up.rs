//! DeadRally's practice from the sign-up (docs/design/2026-12-28-practice-design.md): P there
//! drives the circuit under the cursor in the player's own car, and leaving that comes back to the
//! sign-up as it was left, to the tick: who has signed up, `rand()`, the clock, the palette's moves
//! and the music, as if there had been no practice.

use super::palette::MenuPalette;
use super::practice::Step;
use super::practice_page::Ride;
use super::{CHOOSE_SOUND, Menu, State};
use crate::audio::Sound;
use crate::canvas::{Canvas, WIDTH, at};

/// The hint, where and as the shop has its own on F2 and F3: at the right, its line the second of
/// those.
const HINT_RIGHT: usize = 636;
const HINT_Y: usize = 100;

/// The sign-up as it waits for the player to come back. The campaign and the screen buffer are as
/// they were anyway, since a practice does not touch them.
#[derive(Clone, Debug)]
pub(super) struct Waiting {
    state: State,
    palette: MenuPalette,
    sound: Sound,
    ticks: u32,
}

impl Menu {
    /// P on the sign-up, which would go on with `state`: the practice of the circuit under the
    /// cursor, and `state` after it.
    pub(super) fn warm_up(&mut self, state: State) -> State {
        let sign_up = self.campaign.sign_up.as_ref().expect("a sign-up is on");
        let circuit = sign_up.circuits[self.campaign.selected_race];
        let order = &self.assets.menu.texts.hall_of_fame.circuit_order;
        let page = order
            .iter()
            .position(|&other| usize::from(other) == circuit);
        self.practice.page = page.expect("the sign-up's circuits are of the pages'");
        self.practice.ride = Ride::Own;
        self.practice.waiting = Some(Waiting {
            state,
            palette: self.palette.clone(),
            sound: self.sound.clone(),
            ticks: self.ticks,
        });
        self.sound(CHOOSE_SOUND);
        State::Practice(Step::ToBlack {
            k: self.fade_from_here(),
        })
    }

    /// The practice is over: the sign-up's screen again, black yet, and silence, since its music
    /// goes on from where it was only with the sign-up.
    pub(super) fn show_sign_up_again(&mut self) {
        self.sound.stop();
        self.shown = self.screen.clone();
        self.fade_sign_up(0);
    }

    /// The waiting sign-up's colours at `percent` %.
    pub(super) fn fade_sign_up(&mut self, percent: i64) {
        if let Some(waiting) = &self.practice.waiting {
            self.palette.show(waiting.palette.shown(), percent);
        }
    }

    /// The sign-up goes on, if one waits. Only what the player set in the practice stays, the
    /// stereo; and the keys pressed there are let go of.
    pub(super) fn sign_up_again(&mut self) -> Option<State> {
        let waiting = self.practice.waiting.take()?;
        self.keys.take();
        // The Escape that left it may still be held.
        self.keys.end_escape();
        let stereo = self.sound.stereo;
        self.sound = waiting.sound;
        self.sound.stereo = stereo;
        self.palette = waiting.palette;
        self.ticks = waiting.ticks;
        Some(waiting.state)
    }

    /// The word on it, where there is a practice.
    pub(super) fn draw_practice_hint(&self, canvas: &mut Canvas) {
        if self.has_hd_extras() {
            let hint = &self.assets.menu.practice_hint;
            let left = HINT_RIGHT.min(WIDTH).saturating_sub(hint.width as usize);
            canvas.draw(hint, at(left, HINT_Y), true);
        }
    }
}
