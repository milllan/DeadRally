# The quick screens: design

- **Date:** 2026-12-30
- **Status:** built for issue #69; the aim is the owner's, the decisions of section 3 were taken while building it.
- **Scope:** beyond the original, with HD and without, after [the quick start](2026-12-30-quick-start-design.md): a key goes on at once where the original waits between the shop and a race, and on the way back.

## 1. The waits of a round

Measured in a round with weapons, through the Underground Market, from the last Enter in the shop to the next shop. A tick is 14 ms.

| Wait | Ticks | Seconds | A key in it, in the original | With the quick screens |
|---|---|---|---|---|
| Shop out, market in | 51 + 50 | 1.41 | acts in the market, once that is in | 11 ticks |
| Sign-up wiped in | 43 | 0.60 | dropped | 5 |
| The other places fill | 56 here, by `rand()` | 0.78 | ends the next wait | 6, and the next wait |
| The full sign-up stands | 280 | 3.92 | ends it | 1 |
| An offer, before its question (not every round) | 70 | 0.98 | answers the question unseen | 1, and answers nothing |
| "Prepare to race" wiped in | 43 | 0.60 | dropped | 5 |
| It stands, then to black | 1 + 143 + 41 | 2.59 | nothing | 6 |
| The race's intro | 176 | 2.46 | nothing; Escape held until its end pauses | 18 |
| The countdown and its lights | 190 | 2.66 | as in the race | stays |
| The race-over box flies apart, the view tilts away | 62 + 41 | 1.44 | dropped (the Windows version keeps it) | 11 |
| Results in | 50 | 0.70 | goes on from the first page as it is in | 5 |
| Results out, market out, shop in | 51 + 51 + 50 | 2.13 | acts in the shop, or closes its popup | 11 |
| **All but the countdown and the offer** | **1189** | **16.6** | | **about 80 ticks, 1.1 s** |

So a player who presses at once saves some 15 seconds a round; 3.9 of them the original gives to a key too. Without weapons there is no market: 2.1 seconds of waits fewer. The results' pages, the news, the popups, the race-over box and the welcome wait for a key as ever.

## 2. How

**Nothing is skipped.** A press runs the original's ticks that are left of the wait, several in one of ours (`menu/quick.rs`): ten a tick in what moves, all at once in what stands. Every step of the original is taken, so `rand()`, the money, the drivers, what is loaded, the palette's moves and the automatic save come out the same, and so does the clock the sabotage seeds `rand()` from, which counts those ticks (`Game::ticks_gone_by`). A fade is seen as five steps of 20 %.

## 3. Decisions

1. **The keys** are Enter, Space, Escape and any button of a gamepad that is switched on. Only a key going down counts, not one held or repeated, so the Enter that led to a screen cannot cut it short.
2. **One press, one step.** A press cuts one stretch short, between two places where there is something to read or to choose, and is then used up: dropped, not repeated, and the menus do not read a gamepad's button until it is let go. The original keeps a key pressed during a fade for the next screen; with the quick screens that key has done its work. A second press during the few quick ticks is used up too.
3. **The sign-up filling and the wait after it are one step,** as one key does for both in the original. If the sabotage's popup or an offer comes instead, the key ends there.
4. **The preview is a page:** a press during its wipe brings it in, the next one ends it.
5. **Escape is no longer held** once it has cut something, or it would pause the race that starts. Enter, Space and a gamepad's buttons stay held, since they may be the player's controls: who holds the accelerator through the intro starts with it.
6. **The intro in HD** is over in 18 ticks too (issue #76). The track's picture, which is made a little in each tick, is not waited for: the first view is made as the race loads, and the countdown goes on with the rest, nearest to the view first, and the race with what is left then ([the HD races' design](2026-12-26-hd-races-design.md), 2.24). Before, a press made four times as much in each tick and waited for all of it: on a laptop saving power, three seconds at 7 to 36 frames a second and some 130 ticks lost. The quick ticks themselves make nothing, as each does the work of ten of the intro's.
7. **The music plays on** over what is cut short, without a jump. Where the game asks for its order, to come back to it, or sends it elsewhere, it first takes up the time nobody heard, without a sound (`Sound::pass_over`). So it comes back to the order it would have.
8. **Left alone:** the shop's first load, the menus and the practice, which are not between races; the animations, which a key ends already; the Adversary's screen, where Enter and Escape choose; and the countdown.
9. **The host asks** (`Game::set_quick_screens`); `quick_screens = false` in `config.toml` says no. Not part of `quick_start`: who wants the original's intro may still want this. Off in the core and `deadrally-headless`, always off as the Windows version. No text on the screens.

## 4. Tests

- **Whole rounds twice,** without and with keys that cut the waits short, each held for 0.8 s: at every one of the original's ticks both come to, the picture to the pixel, the campaign with `rand()`, the race, `dr.cfg`, the music's kept order and the automatic save are the same. With weapons through a race that ends in a wreck, plain and in HD; the sabotage by the clock; an offer; out of the market and back; a round without a race; a new game's first race, whose welcome box waits.
- **The presses:** each key and a gamepad's button, tapped and held, does nothing in the market it leads to; a key held since the shop and other keys cut nothing; nothing while it is off, or as the Windows version.
- **The music** passed over is where the same music played would be.
