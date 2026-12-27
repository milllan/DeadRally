# HD races: design

- **Date:** 2026-12-26
- **Status:** built for issue #2; the decisions below were taken while building it.
- **Scope:** beyond the original, after the widescreen races: the race drawn at 4 times the original's size each way, from the player's own copy of the game. Off by default (`-hd`, `hd = true`).

## 1. Goal

A race looks sharp on a modern screen and moves smoothly, and is the same race: the same seed and keys give the same cars, damage, money, `rand()`, sound, saved games and `dr.cfg`.

## 2. How it is built

1. **A second picture beside the original's.** The race's `Buffer` can hold an `Hd` picture (`crates/core/src/race/hd`). Every layer draws the original's picture as before and then, if there is an HD one, paints that from the same state. So what the original's drawing moves on (the fires' and the flames' pictures, the puffs' ages, the blasts, the sparks) moves on once, and the race never asks for anything from the HD picture. Painting the HD picture from a copy of the state in one place was the alternative; it would have repeated each layer's rules for which picture shows.
2. **One grid of quarter pixels.** The camera, the cars and everything on the track are put on the HD picture's own pixels once, before they are taken from each other. Nothing shakes against the track, and the player's car stands still in the picture while the track moves by less than one of the original's pixels.
3. **The view's lead without its rounding.** The original moves the view ahead of the car in whole pixels. The HD view uses the same targets and steps unrounded, so it can be a few of the original's pixels off the original's view for a moment. What is in the original's 4:3 view, which the fires and flames depend on, is still decided by the original's view.
4. **Buildings from the original geometry.** The points are projected without rounding and the triangles filled at the HD size, in the original's order and colours. Two differences: whole objects and triangles are not left out near the view's edges, because the picture cuts them itself; and the first row is filled, which the original leaves out.
5. **Pictures enlarged by index** (`enlarge.rs`). Each new pixel lies between four of the original's. Their colours are blended by nearness, and of the four palette indices the nearest to that blend is taken. No new colours appear, so the fades, headlights, shadows and marks go on working through their tables. Scale2x was not used: it only acts where neighbours are equal, which these shaded pictures seldom have. A wider blend over nine pixels ran the status bar's small letters together.
6. **When they are enlarged.** The track's and the scene's pictures when the race loads; the cars, flag, lights and other small pictures when each first shows; the status bar where it has changed since the last frame.
7. **What is painted into the track.** Skid marks, mines and craters go into the HD track where they go into the original's, the marks from the wheels' unrounded places. The power-ups are drawn over it each frame instead, so nothing has to be put back under them.
8. **The other screens.** The intro's tilt, both ways the race ends, the effect power-up's waves and the pause's box use the HD picture; the original's code only says how far each has got. The help's pages are the original's enlarged.
9. **The player's own car pictures** (issue #7). PNG files in a folder `hd` beside `config.toml` fill the places of the enlarged cars. `deadrally_gamedata::car_pictures` reads them once, at the start, and hands the core palette indices. The race moves the driver's colour and turns the sheet round for a reversed circuit with the same code as for the original's pictures, as it loads. Only an HD race's picture has them: the original's 40x40 pictures are still what the cars touch and are hit by. Only 8-bit indexed files are taken, since colours cannot be turned back into indices.

## 3. Not in it

- **Movement between ticks.** A frame shows the last tick, as the original does.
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

A tick is 14 ms. The load happens once, while the race's preview stands on the screen.

All 13 sheets of the player's own take 55 to 120 ms to read when the game starts, by how well they compress, and 2560 x 960 x 13 bytes (31 MB) of memory. A race has its own copy of its four cars' (up to 10 MB), so the peak grows by 37 MB. The ticks and the race's load take as long as without them.

## 5. Tests

- **The same race:** three runs with the game's data (a wreck with its results and the shop, every race key, the whole Arena race), each in HD at 4:3 and 16:9, and at 16:9 also with car pictures unlike the original's, against the original's picture.
- **No shaking:** the car stands still while the track moves one way, and a wall's foot stays on its pixel of the track wherever the view is.
- **Only the original's indices,** thin lines kept, staircases turned into slopes.
- **Triangles that share an edge** turn each pixel once, so shadows and headlights have no lines in them.
- **By eye:** before and after on four tracks and all the screens in 2.8. The pictures show the game's art, so they are not in the repository.
