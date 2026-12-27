# HD races: design

- **Date:** 2026-12-26
- **Status:** built for issue #2, the movement between ticks for issue #9; the decisions below were taken while building them.
- **Scope:** beyond the original, after the widescreen races: the race drawn at 4 times the original's size each way, from the player's own copy of the game. Off by default (`-hd`, `hd = true`).

## 1. Goal

A race looks sharp on a modern screen and moves smoothly, and is the same race: the same seed and keys give the same cars, damage, money, `rand()`, sound, saved games and `dr.cfg`.

## 2. How it is built

1. **A second picture beside the original's.** The race's `Buffer` can hold an `Hd` picture (`crates/core/src/race/hd`). Every layer draws the original's picture as before and then, if there is an HD one, puts down what that shows and where, from the same state (2.10). So what the original's drawing moves on (the fires' and the flames' pictures, the puffs' ages, the blasts, the sparks) moves on once, and the race never asks for anything from the HD picture. Painting the HD picture from a copy of the state in one place was the alternative; it would have repeated each layer's rules for which picture shows.
2. **One grid of quarter pixels.** The camera, the cars and everything on the track are put on the HD picture's own pixels once, before they are taken from each other. Nothing shakes against the track, and the player's car stands still in the picture while the track moves by less than one of the original's pixels.
3. **The view's lead without its rounding.** The original moves the view ahead of the car in whole pixels. The HD view uses the same targets and steps unrounded, so it can be a few of the original's pixels off the original's view for a moment. What is in the original's 4:3 view, which the fires and flames depend on, is still decided by the original's view.
4. **Buildings from the original geometry.** The points are projected without rounding and the triangles filled at the HD size, in the original's order and colours. Two differences: whole objects and triangles are not left out near the view's edges, because the picture cuts them itself; and the first row is filled, which the original leaves out.
5. **Pictures enlarged by index** (`enlarge.rs`). Each new pixel lies between four of the original's. Their colours are blended by nearness, and of the four palette indices the nearest to that blend is taken. No new colours appear, so the fades, headlights, shadows and marks go on working through their tables. Scale2x was not used: it only acts where neighbours are equal, which these shaded pictures seldom have. A wider blend over nine pixels ran the status bar's small letters together.
6. **When they are enlarged.** The track's and the scene's pictures when the race loads; the cars, flag, lights and other small pictures when each first shows; the status bar where it has changed since the last frame.
7. **What is painted into the track.** Skid marks, mines and craters go into the HD track where they go into the original's, the marks from the wheels' unrounded places. The power-ups are drawn over it each frame instead, so nothing has to be put back under them.
8. **The other screens.** The intro's tilt, both ways the race ends, the effect power-up's waves and the pause's box use the HD picture; the original's code only says how far each has got. The help's pages are the original's enlarged.
9. **The player's own car pictures** (issue #7). PNG files in a folder `hd` beside `config.toml` fill the places of the enlarged cars. `deadrally_gamedata::car_pictures` reads them once, at the start, and hands the core palette indices. The race moves the driver's colour and turns the sheet round for a reversed circuit with the same code as for the original's pictures, as it loads. Only an HD race's picture has them: the original's 40x40 pictures are still what the cars touch and are hit by. Only 8-bit indexed files are taken, since colours cannot be turned back into indices.

10. **Movement between ticks** (issue #9). The race runs at 71.4 ticks a second, so a 60 Hz screen used to skip a tick about 11 times a second. The layers now put down a list for each tick (`hd/moment.rs`): the cars' places and angles, the view's lead, and which small pictures show, on the track or on a car. The picture is painted from the last two lists for any moment between them (`hd/between.rs`). Copying or running the race ahead was the alternative; the list is a few kilobytes, and nothing painted from it can reach the race.
    - The cars (turning the short way round), the view's lead, the sliding status bar and what slides in the corner are put between their places at the two ticks, and only then rounded to quarter pixels. The view is worked out from those places, so 2.2 holds between ticks too. Headlights, flames, fires and flashes go with their car.
    - What comes, goes or changes its picture is the nearer tick's. Smoke, sparks, blasts and pedestrians do not move in the original either. Skid marks appear step by step as the wheels get there.
    - A car shows the picture the original takes for its blended direction, which rounds down: the nearest one would differ from the race's own at the ticks.
    - A car that is more than its own length (40 pixels) from where it was has been put there and is not moved between.
    - The effect power-up's waves stand between ticks, while the race under them moves. The intro, the pause, the help and the race's ends step with the ticks as before.
11. **No guessing ahead.** The original draws a frame one tick and shows it the next, so the next tick's list is there while the last one's is on the screen. The picture goes from one to the other in that time. It is always 14 ms behind the race; without the movement it is 14 to 28 ms behind.
12. **When frames are presented** (issue #5, `host::FrameClock`). Without vsync the frontend presents at the screen's own rate: it starts on a frame a little earlier than the slowest of the last 32 took, waits, and presents on the beat. A frame shows the race at its beat, not at the moment the game was woken. A picture that has not changed is not presented again, in the menus and the original's races too. With vsync the present waits for the screen as before, and the clock takes out the unevenness of when it comes back.

## 3. Not in it

- **Half pixels.** What moves is on whole pixels of the HD picture, so the track's steps still differ by one of them.
- **The screen's own beat without vsync.** The game does not know when the screen is refreshed, only how often. If its presents fall right at that moment, a frame can be shown twice or left out until the two clocks have drifted apart.
- **Replacement pictures** for anything but the cars.
- **`-nogl`**, whose picture is always the original's 640x480.

## 4. Costs

On a Core i7-1260P with Iris Xe graphics, the laptop in use (load about 4), 1988 ticks of a race. `deadrally-headless bench` measures them.

| | Tick p50 | p95 | p99 | Race's load | Peak memory |
|---|---|---|---|---|---|
| Original's picture | 0.80 ms | 1.01 ms | 1.07 ms | 36 ms | 73 MB |
| Widescreen, 16:10 | 0.78 ms | 0.90 ms | 1.09 ms | 30 ms | 72 MB |
| HD | 1.51 ms | 2.47 ms | 3.10 ms | 272 ms | 97 MB |
| HD and widescreen, 16:10 | 1.83 ms | 2.50 ms | 3.00 ms | 287 ms | 100 MB |

With the movement between ticks, the HD picture is painted for the screen's frames instead of the ticks. HD and widescreen, 16:10, 60 Hz, the same laptop (load 3 to 4), `bench --hz 60` three times: a tick takes 0.9 to 1.1 ms (p50; 1.9 to 2.0 without), and painting a frame 0.9 to 1.1 ms (p50) and 1.9 ms (p99).

The whole game, HD and widescreen at 2560x1600 with sway's headless output as its screen, three runs of 14 s of a race each (load 2 to 4), in shares of one core. One of the runs with vsync before is left out: other work took the load to 15.

| | Frames a second | Processor before | Processor now |
|---|---|---|---|
| Without vsync | 59 to 60 (before: 270 to 1320) | 100 to 102 % | 26 to 38 % |
| With vsync | 62, that output's own rate | 40 to 44 % | 32 to 36 % |

A tick is 14 ms. The load happens once, while the race's preview stands on the screen.

All 13 sheets of the player's own take 55 to 120 ms to read when the game starts, by how well they compress, and 2560 x 960 x 13 bytes (31 MB) of memory. A race has its own copy of its four cars' (up to 10 MB), so the peak grows by 37 MB. The ticks and the race's load take as long as without them.

### How evenly the track moves

`deadrally-headless motion`, the easy race of the test game with the accelerator held, ticks 3465 to 3535, 59 steps on a 60 Hz screen, in HD pixels moved from frame to frame:

| | Mean | Standard deviation | Least | Most |
|---|---|---|---|---|
| Each frame the last tick | 9.94 | 3.40 | 8.0 | 19.0 |
| Between ticks | 9.98 | 0.47 | 9.0 | 11.0 |

## 5. Tests

- **The same race:** three runs with the game's data (a wreck with its results and the shop, every race key, the whole Arena race), each in HD at 4:3 and 16:9, and at 16:9 also with car pictures unlike the original's, against the original's picture.
- **The movement between ticks:** the same three runs with it, drawn at nine moments of every seventh tick. The race, its sound and its files are the same. At each tick the picture is the one without the movement, and each way to the next tick ends on that tick's picture.
- **No shaking:** the car stands still while the track moves one way, at the ticks and between them, and a wall's foot stays on its pixel of the track wherever the view is.
- **Only the original's indices,** thin lines kept, staircases turned into slopes.
- **Triangles that share an edge** turn each pixel once, so shadows and headlights have no lines in them.
- **By eye:** before and after on four tracks and all the screens in 2.8. The pictures show the game's art, so they are not in the repository.
