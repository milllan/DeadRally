//! Whether the player is at the game's window: for a frontend that has the game wait and be quiet
//! while they are not ([`crate::InputEvent::Away`]).

use crate::{AUDIO_CHANNELS, AUDIO_FRAMES_PER_TICK};

/// How long the window has to be without the focus before the player counts as away, in ticks: a
/// quarter of a second. Going fullscreen, or a bar or a shortcut of the desktop's, may take the
/// focus for a moment.
const AWAY_AFTER: u32 = 18;

/// The player at the window, as at the start, until it has lost the focus for good.
#[derive(Clone, Copy, Debug, Default)]
pub struct Focus {
    /// The ticks since the window lost the focus, while it is without.
    lost: Option<u32>,
    /// Whether the last tick's sound was silenced.
    silent: bool,
}

impl Focus {
    /// The window has the focus now, or has lost it.
    pub fn set(&mut self, focused: bool) {
        self.lost = (!focused).then(|| self.lost.unwrap_or(0));
    }

    /// `ticks` are about to run; whether the player is away.
    pub fn pass(&mut self, ticks: u32) -> bool {
        if let Some(lost) = &mut self.lost {
            *lost = lost.saturating_add(ticks);
        }
        self.away()
    }

    fn away(&self) -> bool {
        self.lost.is_some_and(|lost| lost >= AWAY_AFTER)
    }

    /// Silences one tick's `samples` (interleaved stereo) while the player is away. There are as
    /// many as before, so the sound's queue and the pacing go on as they do; the first tick of the
    /// silence fades out and the first after it fades in, so that neither clicks.
    pub fn quieten(&mut self, samples: &mut [i16]) {
        let was = self.silent;
        self.silent = self.away();
        match (was, self.silent) {
            (false, false) => {}
            (true, true) => samples.fill(0),
            (_, out) => {
                let whole = AUDIO_FRAMES_PER_TICK as i32;
                for (at, frame) in samples.chunks_mut(AUDIO_CHANNELS).enumerate() {
                    let past = (at as i32).min(whole);
                    let gain = if out { whole - past } else { past };
                    for sample in frame {
                        *sample = (i32::from(*sample) * gain / whole) as i16;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tick of sound, one level throughout.
    fn heard(focus: &mut Focus) -> Vec<i16> {
        let mut samples = vec![10_000; AUDIO_FRAMES_PER_TICK * AUDIO_CHANNELS];
        focus.quieten(&mut samples);
        samples
    }

    /// Alt+Enter and the desktop's own bars take the focus and give it back: a race must not stop
    /// for that, nor the sound drop out, however often it happens.
    #[test]
    fn a_focus_lost_for_a_moment_is_not_noticed() {
        let mut focus = Focus::default();
        assert!(
            !focus.pass(1_000),
            "a window that never had the focus plays"
        );
        for _ in 0..5 {
            focus.set(false);
            for _ in 0..AWAY_AFTER - 1 {
                assert!(!focus.pass(1));
                assert!(heard(&mut focus).iter().all(|&sample| sample == 10_000));
            }
            focus.set(true);
            assert!(!focus.pass(1));
        }
    }

    /// Away, there is silence of the same length, for the queue; and no click at either end.
    #[test]
    fn it_is_silent_until_the_player_is_back() {
        let mut focus = Focus::default();
        focus.set(false);
        assert!(focus.pass(AWAY_AFTER));
        // A system may say it twice.
        focus.set(false);
        assert!(focus.pass(0));
        let out = heard(&mut focus);
        assert_eq!(out.len(), AUDIO_FRAMES_PER_TICK * AUDIO_CHANNELS);
        assert_eq!(out[..2], [10_000; 2]);
        assert!(out.windows(2).all(|pair| pair[1] <= pair[0]) && out[out.len() - 1] < 50);
        assert!(heard(&mut focus).iter().all(|&sample| sample == 0));
        focus.set(true);
        assert!(!focus.pass(1));
        let back = heard(&mut focus);
        assert_eq!(back[..2], [0; 2]);
        assert!(back.windows(2).all(|pair| pair[1] >= pair[0]));
        assert!(heard(&mut focus).iter().all(|&sample| sample == 10_000));
    }
}
