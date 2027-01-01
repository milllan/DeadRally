# Leaving the window, and stereo: design

- **Date:** 2026-12-30
- **Status:** built for issues #58 and #59; the aims are the owner's, the decisions were taken while building.
- **Scope:** beyond the original, with HD and without: a race waits while the player is at another window, and its sounds come from where they are.

## 1. Leaving the window

1. **The player is away** once the window has been without the focus for 18 ticks, a quarter of a second (`host::Focus`). Alt+Enter, a desktop's bar or a shortcut may take it for a moment. A window that never had the focus plays: only losing it counts, so no start is silent.
2. **A state, not an event.** The host tells the core before each frame's ticks whether the player is away (`InputEvent::Away`), and each pass of the race asks. So a race whose intro ends, or whose help is closed, with nobody there waits too, and an open box gets no second one.
3. **The pause is P's** (`Race::game_paused`), box, music, `rand()` and all, whatever is on the P key. Not in the race's first pass, before the intro, and not once the player's car is wrecked or has finished: that race comes to its box by itself.
4. **Silent means zeros.** The game ticks on and its samples are replaced by as many zeros before they go to the audio gate. The queue, the drift correction, the pacing and the statistics see no difference, nothing old is played on the return and no ticks are caught up with. *Cost:* music and menus have moved on meanwhile. One tick fades out and one in, against clicks.
5. **Keys held** are let go by SDL, which sends their release as the focus goes. The pause also forgets those held, as with P.
6. **A limit seen on Wayland:** in a session whose only keyboard came and went, SDL no longer told that the focus was lost, and the race went on as it did before. With a keyboard that stays it always did.

## 2. Stereo

1. **What has a place:** the other cars' shots (channel 10), horns (12 to 14), mines, blasts, pick-ups and the people they run over, and whoever falls to a shot, also the player's. The original gives the others' engines and crashes no sound. The player's own crashes stay in the middle: what they hit touches their car.
2. **The side** is how far left or right of the player's car it is on the track, which from above is never turned on the screen: in a straight line up to 160 of the original's pixels, half its screen, and no further to the side from there. It does not depend on the picture, its width or the look ahead. The views in 3D do turn: the host says by how much with each frame (`Game::set_view_turned`), and the side is that of the view. Before, whoever shot from the right was heard from the left as one drove down the track's picture.
3. **At most two thirds,** where the near ear gets five sixths of the energy, 7 dB more than the far one.
4. **As loud:** left and right are multiplied by the square roots of 1 - side and 1 + side (`effects::to_side`), in whole numbers, so their energy together stays. At 0 both are 1 exactly, so what is in the middle is the original's to the bit.
5. **Far sounds** were quieter in the original already (75 a pixel off the volume, 88 for a horn). Nothing is added.
6. **Set as a sound starts,** as the original sets its volume. A sound does not follow its car, so a horn held down stays on the side it began on.
7. **T turns it,** rather than a row in Configure: it can only be judged while a car shoots, Configure cannot be reached from a race, seven rows are all that fit there, and without HD it stays the original's to the pixel. The core reads the key, since it may be one of the player's controls. A practice has no sound but the player's, so T does nothing there.
8. **Off until a host says so** (`Game::set_stereo`), and T is then a key without a meaning: `deadrally-headless` has the original's sound.

## 3. Tests

- **Leaving:** the same race left alone and paused with P, tick by tick, picture, sound and state; away in the intro, and in each of the three boxes; the host's quarter of a second and its silence.
- **Stereo:** 9000 ticks beside armed opponents with it and without: the same states and the same game at the end, each sound on its side at every tick when all the others were on one, the race as loud. Off, turned off with T, or never offered: the same samples.
- **In the real window,** in an invisible session with its sound written to a file: a start, a workspace changed for 0.1 s, 0.4 s and 3 s, a second client, Alt+Enter; T with HD and without, and `config.toml` after it.
