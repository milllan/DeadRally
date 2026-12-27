# HD races: design

- **Date:** 2026-12-26
- **Status:** built for issue #2, the movement between ticks for issue #9, the true colours for issue #17, the brake lights and the own-car mark for issue #11, the status bar and the text for issue #18, the effects for issue #10 and the visible damage for issue #11; the decisions below were taken while building them.
- **Scope:** beyond the original, after the widescreen races: the race drawn at 4 times the original's size each way, from the player's own copy of the game. Off by default (`-hd`, `hd = true`).

## 1. Goal

A race looks sharp on a modern screen and moves smoothly, and is the same race: the same seed and keys give the same cars, damage, money, `rand()`, sound, saved games and `dr.cfg`.

## 2. How it is built

1. **A second picture beside the original's.** The race's `Buffer` can hold an `Hd` picture (`crates/core/src/race/hd`). Every layer draws the original's picture as before and then, if there is an HD one, puts down what that shows and where, from the same state (2.10). So what the original's drawing moves on (the fires' and the flames' pictures, the puffs' ages, the blasts, the sparks) moves on once, and the race never asks for anything from the HD picture. Painting the HD picture from a copy of the state in one place was the alternative; it would have repeated each layer's rules for which picture shows.
2. **One grid of quarter pixels.** The camera, the cars and everything on the track are put on the HD picture's own pixels once, before they are taken from each other. Nothing shakes against the track, and the player's car stands still in the picture while the track moves by less than one of the original's pixels.
3. **The view's lead without its rounding.** The original moves the view ahead of the car in whole pixels. The HD view uses the same targets and steps unrounded, so it can be a few of the original's pixels off the original's view for a moment. What is in the original's 4:3 view, which the fires and flames depend on, is still decided by the original's view.
4. **Buildings from the original geometry.** The points are projected without rounding and the triangles filled at the HD size, in the original's order and colours. Two differences: whole objects and triangles are not left out near the view's edges, because the picture cuts them itself; and the first row is filled, which the original leaves out.
5. **Pictures enlarged by index** (`enlarge.rs`). Each new pixel lies between four of the original's. Their colours are blended by nearness, and of the four palette indices the nearest to that blend is taken. No new colours appear, so the fades, headlights, shadows and marks go on working through their tables. Scale2x was not used: it only acts where neighbours are equal, which these shaded pictures seldom have. A wider blend over nine pixels ran small letters together.
6. **When they are enlarged.** The track's and the scene's pictures when the race loads; the cars, flag, lights and other small pictures when each first shows.
7. **What is painted into the track.** Skid marks, mines and craters go into the HD track where they go into the original's, the marks from the wheels' unrounded places. The power-ups are drawn over it each frame instead, so nothing has to be put back under them.
8. **The other screens.** The intro's tilt, both ways the race ends, the effect power-up's waves and the pause's box use the HD picture; the original's code only says how far each has got. The help's pages are the original's pictures enlarged; what is written on the page of keys is ours (2.18), and the page of tips has its text in its picture.
9. **The player's own car pictures** (issue #7). PNG files in a folder `hd` beside `config.toml` fill the places of the enlarged cars. `deadrally_gamedata::car_pictures` reads them once, at the start, and hands the core palette indices. The race moves the driver's colour and turns the sheet round for a reversed circuit with the same code as for the original's pictures, as it loads. Only an HD race's picture has them: the original's 40x40 pictures are still what the cars touch and are hit by. Only 8-bit indexed files are taken, since colours cannot be turned back into indices.

10. **Movement between ticks** (issue #9). The race runs at 71.4 ticks a second, so a 60 Hz screen used to skip a tick about 11 times a second. The layers now put down a list for each tick (`hd/moment.rs`): the cars' places and angles, the view's lead, and which small pictures show, on the track or on a car. The picture is painted from the last two lists for any moment between them (`hd/between.rs`). Copying or running the race ahead was the alternative; the list is a few kilobytes, and nothing painted from it can reach the race.
    - The cars (turning the short way round), the view's lead, the sliding status bar and what slides in the corner are put between their places at the two ticks, and only then rounded to quarter pixels. The view is worked out from those places, so 2.2 holds between ticks too. Headlights, flames, fires and flashes go with their car.
    - What comes, goes or changes its picture is the nearer tick's. Smoke, sparks, blasts and pedestrians do not move in the original either. Skid marks appear step by step as the wheels get there.
    - A car shows the picture the original takes for its blended direction, which rounds down: the nearest one would differ from the race's own at the ticks.
    - A car that is more than its own length (40 pixels) from where it was has been put there and is not moved between.
    - The effect power-up's waves stand between ticks, while the race under them moves. The intro, the pause, the help and the race's ends step with the ticks as before.
11. **No guessing ahead.** The original draws a frame one tick and shows it the next, so the next tick's list is there while the last one's is on the screen. The picture goes from one to the other in that time. It is always 14 ms behind the race; without the movement it is 14 to 28 ms behind.
12. **When frames are presented** (issue #5, `host::FrameClock`). Without vsync the frontend presents at the screen's own rate: it starts on a frame a little earlier than the slowest of the last 32 took, waits, and presents on the beat. A frame shows the race at its beat, not at the moment the game was woken. A picture that has not changed is not presented again, in the menus and the original's races too. With vsync the present waits for the screen as before, and the clock takes out the unevenness of when it comes back.
13. **True colours over the indices** (issue #17, `crates/core/src/layer.rs`). 256 colours have no see-through shadow, soft edge or glow. The HD picture stays palette indices, because the fades, the intro's grey, the headlights, the skid marks, the pause and the effect power-up all work on them, and a layer as large lies over it: for each pixel the light it adds and how much it hides of what is under it, `under * (255 - hides) / 255 + light`. That one form is a shadow (no light, hides half), a soft-edged picture and a glow (light, hides nothing). The light is so much of one entry of the palette.
    - `Frame::layer` hands it to the frontend beside the indices, and `Frame::write_rgba` lays it over them as it turns them into colours. So a fade needs nothing of its own: what shows through a shadow is the faded ground, and a light is as faded, grey or bright as the palette has its entry at that moment. Light in red, green and blue was the first form; it needed the intro, its flash and both ends to say how far each had faded, a second time beside the palette that says it already.
    - What is painted opaque into the picture clears the layer there (`hd/picture.rs`), so the order the race paints in is the order that shows: a shadow is over the track and its marks, under the next car, the buildings and the status bar. A headlight's turn leaves it; a building's shadow turns its entries with the picture's, as smoke's greys may be in either.
    - The screens in 2.8 move both together, the layer only where it has something: moved whole, it doubled the intro's ticks.
    - The layer knows for each row which columns may have something. Empty, it is `None` in the frame and costs nothing.
    - The whole picture in 32 bits was the alternative: every table and every fade above would have had to be made again for colours. Darkening through a table, as the skid marks do, would do for this shadow alone, but not for soft edges and light.
14. **The cars' shadows.** Index 255 in the player's own car pictures is the shadow, darkening the ground by 60 %. None of the original's sheets uses 255, and its colour differs from track to track, so no car can want it as its own. A sheet says itself what its shadow is; guessed from the dark pixels, windows and tyres would turn to glass. One shadow in another is no darker, as under one sun. The enlarged original cars keep their black: their shadow is drawn in entries 1 to 4, which are also their windows and outlines, and differently from car to car.
15. **Brake lights** (issue #11). Lit in the ticks the driving slows a car for its brake (`BRAKE` without `MINE`, as the horn sets both; not a wreck, nor a car that has finished), so also while it backs, which is the same key. The race sets a flag where it brakes, the car's entry in the tick's list takes it, and between ticks the nearer tick's shows.
    - The lamps' places are the art's: index 254, dark red (entry 73) until the car brakes, then entry 76, the red that is bright on every track. Its glow is light of the same entry in the layer, over the ground, the car's tail and its shadow, about a third of a car's width round each lamp and round on the screen. It hides nothing, so a mine or a skid mark under it still shows, and what is painted later hides it: the next car, a building. One light in another is the brighter of the two, not their sum.
    - No sheet of the original's uses 254, and its colour differs from track to track.
16. **The mark on the player's car** (issue #11) is a white stripe over the middle, from the nose to the tail. The art has it as the car's colour in ten entries of their own, 244 to 253, and as the race loads they become white on the player's car and paint on the others'. So it turns, tilts and shines with the car, stops at the windows, fades with the palette, and costs nothing while the race runs.
    - Ten entries and not one, so that the light still falls on the stripe, and on the others' paint in its place. The whites are the greys that every track has. The player's paint is always a full colour (`COPPER.PAL`), never white or grey.
    - Tried in packs on a light, a dark and a brown track: **a chevron on the roof** is lost on the small roofs and broken by the pickup's lamps; **a light outline** is the easiest to find, but it reads as something selected in an editor and hides the car's shadow; **a light on the ground** hides the track under it, looks like one more headlight and vanishes on a light road; **two thin stripes** run together from a distance. The broad stripe is found nearly as fast as the outline and is a thing a toy car has.
    - A sheet without these entries, and the enlarged original cars, have no mark: where their roof is would be a guess.
17. **The status bar** (issue #18, `status_bar.rs`, `blank.rs`, `panels.rs`, `dial.rs`, `figures.rs`, `small_board.rs`). The original's drawing works out what it shows (the gauge's marks, the bars' columns, the damage in per cent, the car's picture, the medals' rolling, the names and laps) and hands that on; the tick's list has these values and no longer finished pixels. Nothing is worked out a second time, and at the ticks the bars end where the original's do, to its whole pixel.
    - All of it is shapes drawn by code (`shapes.rs`): soft edges and shades are a second palette entry over the first, in the layer (2.13). So the driver's colours, the fades and the intro's grey need nothing of their own. The entries used are the greys 4 to 14, the four drivers' ramps 15 to 54, and 55 to 85, which are the same or as good as the same on every track. A pixel holds two entries; where three or four meet, the least one goes to the nearest of the others.
    - The boards are drawn twice when the race loads, with all lit and with all dark. A bar, a strip and the gauge take their columns or marks from the one or the other; of the rest only the board that has changed is put together again. Any bar must be the one drawn from nothing, which a test holds over random changes.
    - The needle, the turbo and the weapons bar stand between their places at the two ticks; numbers, places and names are the nearer tick's.
    - The car's picture is the original's, its colours running into each other between its pixels. Its six states for six cars can come from the 3D models later.
    - **Three styles were tried in real frames:** the original's grid with upright letters; a glossy gel in the driver's colour with slanting letters; dark glass with thin edges. The gel's bright bow lies under the name and beside the gauge and takes from both, and slanting small letters are harder to read; the dark glass loses the driver's colour, by which a board is found. The grid is what a player of the original knows, and it is the easiest to read.
    - Different from the original on purpose: the places without a car are dark instead of hatched; the gauge's unlit part shows where the red begins, and the lit part ends in a white needle; the finish's flag ends with its board.
18. **Letters** (`letters.rs`, `letter_shapes.rs`) are DeadRally's own: strokes on a grid of 8 by 10, their corners rounded, drawn at eight sizes. A cell is as wide as the original's, so a name of ten letters, 100 per cent and the lines on the pause's box end where theirs do. No font file and no shape from the game's data. The dark edge round them keeps them readable on any colour. The pause's box, its chequers and "DEATH RALLY" are drawn with them, and the notes of money and repair on the track.
19. **What stays is not painted again.** All in, the bar stays in the picture: the race paints only right of it, and of the bar only the changed rows are taken over. Its colours are worked out ahead for the frontend (`layer/blend.rs`) while the palette stands; when it moves, in the intro and the ends, they are blended as all else. Without this the bar cost 1 to 1.5 ms a frame.
20. **The effects** (issue #10, `effects.rs`, `effect_pictures.rs`, `field.rs`). Smoke, muzzle flashes, sparks, turbo flames, fires and blasts are made from the original's pictures, each when it first shows, and are as large, as bright, as many and as long there as the original's. Nothing about when and where they show has changed.
    - The original draws them in shades that lie next to each other in the palette, the same on every track: greys (5 to 14) and a fire's reds to white (55 to 63). So between two pixels there is the shade between theirs, which is one entry in the picture and the next in the layer (2.13).
    - Two blends of the pixels round a place: one for how much of the effect is there (a quadratic B-spline, whose outline has no corners at the original's steps), one for the shade (Catmull-Rom, which keeps each pixel's own, so a white middle stays white). Where 46 % is there the outline runs: so the area is the original's to 2 %, and the light to 3 %.
    - The edge is a part of the effect over the ground in the layer, and has one shade. Over a car's shadow or another edge both count.
    - **Smoke's outlines are ours:** a disc, a ring and an arc, as wide as the original's, over the original's greys. In eight pixels a ring is mostly steps; blended, its hole came out egg-shaped.
    - **Compared in real frames:** the original's pictures blended, as above; shapes drawn by code (discs, rings, tapered jets, a ragged ball) for smoke, flashes, turbo flames and blasts, with places and sizes from the original's. A blast and a flash drawn so are other effects: the original's are irregular, and that is what one knows them by. Only the smoke was nearer to the original drawn. Fires, sparks and the mine were not tried drawn.
    - **The mine** is painted into the track, which has one entry for each pixel: its body and its light are blended apart, since their shades lie far from each other in the palette, and its edge is hard. It keeps its size, its place and its light. Its shading has few steps, as it has six browns.
    - Craters, skid marks, power-ups and people are as they were.
21. **Visible damage** (issue #11, `damage.rs`). On the track the original shows nothing of a damaged car until it is wrecked; then a fire burns over the same picture. Only the picture of the player's car on the status bar changes, at every fifth of the damage. The HD cars, all four, get scorched paint in three steps, at 40, 60 and 80 % damage, where the status bar's third to fifth pictures begin; a wreck keeps the last.
    - The soot is the darkest grey in the layer, over what of the car's picture is neither shadow, lamp nor black, so it works for any sheet and for the enlarged original cars, and the paint shows through. It has places on the car (the wings and the sides, off the middle, where the player's stripe is) and turns with it; every other car has it the other way round.
    - A brown soot was tried: it reads as rust or mud. More of it than this hid the driver's colour.

## 3. Not in it

- **Half pixels.** What moves is on whole pixels of the HD picture, so the track's steps still differ by one of them.
- **The screen's own beat without vsync.** The game does not know when the screen is refreshed, only how often. If its presents fall right at that moment, a frame can be shown twice or left out until the two clocks have drifted apart.
- **Replacement pictures** for anything but the cars.
- **Sharp pictures** of the start's lights, the finish's flag in the corner and the help's backgrounds: they are pictures, not text, and stay enlarged.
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

With true colours over the picture (2.13), painting an HD frame and turning it into colours takes 1.6 ms instead of 1.3 (p50) with four cars' shadows, and 1.7 instead of 1.3 while the view wavers. The p95 grows by 0.7 and 1.0 ms. Measured frame by frame, 1795 and 1515 of them, HD at 16:10, the fastest of six runs for each frame, the laptop busy. Without shadows nothing is laid over and the times are the same. The three layers take 4 MB each at 16:10 when they are used.

The brake lights and the mark (2.15 and 2.16), measured the same way over 1794 frames of a race whose player brakes 50 ticks of every 120, the fastest of twelve runs for each frame: p50 1.61 ms and p95 2.62 ms, against 1.65 and 2.48 before them.

The status bar (2.17 to 2.19), measured the same way over 1669 frames of a race whose player brakes 50 ticks of every 120, the intro in it, the fastest of six runs for each frame, the laptop hot and at 1 to 2 GHz: p50 1.76 ms and p95 2.86 ms, against 1.85 and 2.77 before it. The p99 is 4.0 instead of 3.1 ms: the frames in which a board is put together again, for another damage or place. The race's load takes about 0.1 s longer (0.46 instead of 0.35 s in the same state).

The effects and the damage (2.20 and 2.21), measured the same way over 1588 frames of a race whose player starts at 45 % damage, fires, drops mines and uses the turbo, on two tracks, the fastest of eight runs for each frame: p95 1.87 ms against 1.98 before them, and 2.54 against 2.44; p50 1.19 against 1.24, and 2.10 against 2.05. Shadows and lights over the picture are now blended many at once, which pays for most of it. A frame made up to be the worst, four damaged, braking cars that all burn, shoot, use their turbo and skid, with four blasts and twelve sparks, takes 1.65 ms instead of 1.3. The race's load takes as long as before.

### How evenly the track moves

`deadrally-headless motion`, the easy race of the test game with the accelerator held, ticks 3465 to 3535, 59 steps on a 60 Hz screen, in HD pixels moved from frame to frame:

| | Mean | Standard deviation | Least | Most |
|---|---|---|---|---|
| Each frame the last tick | 9.94 | 3.40 | 8.0 | 19.0 |
| Between ticks | 9.98 | 0.47 | 9.0 | 11.0 |

## 5. Tests

- **The same race:** three runs with the game's data (a wreck with its results and the shop, every race key, the whole Arena race), each in HD at 4:3 and 16:9, at 16:9 also with car pictures unlike the original's, and at 16:10 with those and the movement between ticks at once, against the original's picture.
- **The movement between ticks:** the same three runs with it, drawn at nine moments of every seventh tick. The race, its sound and its files are the same. At each tick the picture is the one without the movement, and each way to the next tick ends on that tick's picture.
- **No shaking:** the car stands still while the track moves one way, at the ticks and between them, and a wall's foot stays on its pixel of the track wherever the view is.
- **Only the original's indices,** thin lines kept, staircases turned into slopes.
- **Triangles that share an edge** turn each pixel once, so shadows and headlights have no lines in them.
- **The true colours:** what is painted later covers a shadow and what is not opaque leaves it; the intro, the race's ends, the waves, the pause and the help move the layer exactly as the picture; a picture whose shadow alone changed is presented again.
- **Brake lights and mark:** lit for the brake and not for the horn, a wreck or a finished car; the nearer tick's between ticks; the light cut at the picture's sides and hidden by what comes later; only the player's car white, wherever it starts. The runs above have every index in their car pictures, 254 and 244 to 253 too.
- **The status bar:** in three races with the game's data (armed opponents, a wreck, a whole lap with the time) and the Arena's nine laps, at every tick each part of the HD bar and of the small board shows one thing for each thing the original's shows, and another for another; the values handed on are those drawn; every letter and number has its own shape and stays in its cell; a bar that stays is the bar painted anew, and colours worked out ahead are the picture's.
- **The effects:** as large as the original's and none of its pixels lost, only its own shades, the mine's colours not mixed; an edge over a shadow; nothing of an effect or of a scorched car gets into the status bar or past the picture's sides.
- **The damage:** the three steps and where they come; each has the last one's and more, and most of the paint stays clear; only on the body; it turns with the car.
- **By eye:** before and after on four tracks and all the screens in 2.8. The pictures show the game's art, so they are not in the repository.
