# HD races in half the time, their load and their start: design

- **Date:** 2026-12-31
- **Status:** built.
- **Scope:** how an [HD race](2026-12-26-hd-races-design.md) is painted, how it loads and starts, and the films. It goes on from [A frame in less time](2026-12-31-faster-sky-design.md), which made turning a frame into colours faster, most of all in the dark. What anything looks like does not change by a bit.

## 1. Goal

A laptop that a power fault holds at 600 MHz to 1.2 GHz shows an HD race by day at some 40 to 60 frames a second. So all of the work counts, on the game's own thread first, and not only at the 95th percentile. The start of a race, its load and the films had never been measured.

## 2. What took the time

Timed part by part on the laptop at about 2 GHz with other work beside it, by counters round each part and by a profile of the processor's cycles; the tables are in section 4.

- **The buildings** were half of the painting: 2000 triangles and 17,000 rows in a frame, 30 pixels each on average, so what a row costs before its first pixel counts most. Hardly any pixel is painted twice, so painting from the front would gain nothing.
- **The original's picture,** which is painted in each tick beside ours, took as long as a third of our own painting: two thirds of that to copy it pixel by pixel, once from the track and once onto a screen that an HD race does not show.
- **The start:** while the view tilts up it was made anew in each tick, also in the 134 of 177 ticks in which only its colours change.
- **The load,** 340 to 390 ms in one tick, which the player sees as 12 to 26 ticks that are left out: the first view's track, the pedestrians, the cars, the first bar, and 70 ms for the pause's box, which is the same in every race.
- **The films:** 4 ms a tick, all on one thread.

## 3. What is different

1. **A picture's layer is in strips of 64 rows** (`layer/strip.rs`), which share nothing. What it has of the sky for each pixel is the strips' too (`layer/takes.rs`); the lamps, the drops and the air stay the picture's.
2. **Helpers** (`share.rs`). The core has work in pieces that do not need each other and says so: `Helpers::share` is to call it for each piece, in any order and on any thread. The core starts no thread. Without helpers, as in `deadrally-headless`, the pieces are done one after the other. The game lends the threads it had for the colours (`painters.rs`).
3. **The track, its shadows and the buildings in bands** (`race/hd/bands.rs`), one for each strip. The triangles are put down first, in their order, with the bands each is in; then each band paints its own. **Not taken:** all of a frame so. The rest are many small things, each of which would wake the threads.
4. **A triangle's rows eight at a time** (`raster.rs`): their ends are worked out with numbers the compiler does several of at once in plain Rust. So is rounding, without `ceil`, `floor` or a cast that looks for what does not fit.
5. **The original's picture row by row,** not pixel by pixel (`race/buffer.rs`, `race/raster.rs`). **Not taken:** leaving it out until F11 asks for it. What is drawn later reads what was drawn before, and the bar is made from it.
6. **The tilted view and the pause's box** are made once while they stand, and in bands while they move. So the frontend shows nothing new either while the game is paused.
7. **The load and the start:** the squares of the track, the pictures on the buildings, the people, the pick-ups, the cars and the bar are pieces for the helpers, in the load and in the ticks after it. The pause's box and the slick look's shapes are made once for all races, by the threads that make the menus' pictures (`race::hd::ahead_of_races`).
8. **The films:** a tick's rows of a frame are pieces too.
9. **Smaller things:** of the sharp bar only the pixels that are new are made, not all in the rectangle round them. A line of a car without anything in it is passed over at once. Cold parts of smoke and fire make nothing in the layer. Buildings outside the view are left out whole.

## 4. Times

In ms, p50 and p95, with four threads before and after, 1536x800 pixels shown at 16:10, slick look, a fight on Downtown by day. The laptop is the one of section 1 (Core i7-1260P), while its fault let it run at about 2 GHz, with other work beside it (load 7 to 8), four runs each in turns, the median of the runs' numbers. The server (Ryzen 9 7950X3D) had more work than processors at times, five runs each in turns.

| | Laptop before | Laptop now | Server before | Server now |
|---|---|---|---|---|
| **Painting a frame** | 4.94, 7.38 | 2.60, 4.27 | 1.94, 3.19 | 1.31, 4.35 |
| the track | 0.42, 0.64 | 0.24, 0.38 | 0.16, 0.24 | 0.15, 0.40 |
| the buildings | 2.50, 3.67 | 0.73, 1.18 | 0.97, 1.50 | 0.39, 1.01 |
| their shadows | 0.42, 0.66 | 0.17, 0.26 | 0.18, 0.26 | 0.08, 0.19 |
| the cars | 0.35, 0.56 | 0.27, 0.40 | 0.17, 0.21 | 0.14, 0.21 |
| sprites | 0.09, 0.43 | 0.09, 0.44 | 0.05, 0.21 | 0.06, 0.25 |
| smoke, shots and sparks | 0.48, 0.97 | 0.47, 1.05 | 0.17, 0.38 | 0.16, 0.42 |
| the bar | 0.25, 1.37 | 0.28, 1.13 | 0.01, 0.69 | 0.01, 0.59 |
| lamps and notes | 0.17, 0.39 | 0.20, 0.42 | 0.09, 0.17 | 0.10, 0.19 |
| **Turning it into colours** | 0.82, 1.10 | 0.77, 1.22 | 0.50, 1.27 | 0.49, 1.33 |
| **A tick** | 1.58, 2.20 | 0.68, 0.99 | 0.69, 0.82 | 0.25, 0.43 |
| the original's picture, drawn | 0.91, 1.22 | 0.46, 0.68 | 0.32, 0.42 | 0.16, 0.27 |
| the same, copied to its screen | 0.45, 0.77 | under 0.02 | 0.28, 0.30 | under 0.01 |

The audio, with the race's own steps, is what is left of a tick, 0.2 ms on the laptop. Upload and present, measured in the game on the laptop, are 0.9 and 0.3 ms and as before.

**The server's 95th percentile of painting is worse,** 4.35 ms against 3.19: at the lowest priority, with 27 to 50 processes for its 32 processors, a helper is not always let run at once, and the game waits for all of them. Of three runs the least for each frame, painting on five circuits by day (p95): 3.21 to 1.91, 2.15 to 1.64, 2.47 to 2.02, 1.86 to 1.30 and 2.55 to 1.72.

What the game's own thread works in a second of play on the laptop, painting, colours and ticks, 60 frames: by day 439 ms before and 239 now (track 8; 313 with one thread), by night 536 and 275, in rain 625 and 325, in a storm 550 and 293. All threads together by day on Downtown: 490 and 370 ms.

| Laptop, median of the runs | Before | Now |
|---|---|---|
| a race's load | 387 ms | 153 ms |
| its first 88 ticks, p50 and p95 | 4.7, 7.1 | 1.9, 3.7 |
| the next 100 | 5.2, 7.2 | 1.1, 2.0 |
| the films, a tick | 4.1, 6.1 | 1.7, 2.7 |

On the server the load took 186 to 209 ms and takes 106 to 122.

**The whole game** in sway's headless output at 2560x1600, a race from its start, before and now in turns. On a screen of 240 Hz, which no build may pass, frames a second by day: 121 and 223, 170 and 214, 113 and 167; in a storm 111 and 134. Ticks left out at the load: 12 to 23, and 5 to 9 now. Bound to four of the laptop's slow cores at 1.5 GHz, on a screen of 60 Hz: by day 60 and 60, with 33 to 39 ticks left out and 8 to 11 now; in a storm 57 and 60, its first two seconds 10 and 58. The laptop was not held below 1.3 GHz while this was measured.

## 5. Tests

- **The same pictures** (not in the repository, as it needs both builds): 45 whole runs, 231,420 ticks, race ticks at three moments each, 372,696 frames of the old build and as many of the new one without helpers and again with three threads. All are the same to the last bit, and so are the sound and the race's trace. In them: every sky, both looks, the three panels, 4:3 and 352 to 448 columns, the map, the look ahead, the jolts, the pause and the help (also in the intro), a race given up in three ways, a race's end by a wreck and after its laps, the effect's waves, mines, guns, rocket, spikes and pedestrians, a reversed circuit, F11 there and back, a race without the movement between ticks, one whose sky, look, panel and look ahead change every so often, and the menus round them. Apart from those 5000 ticks of the films, with helpers and without.

- **In any order** (`bands.rs`, `making.rs`): with helpers that do the pieces from the last to the first the picture is the same, by day and in the dark, and so is the track.
- **Once** (`painters.rs`): each piece is done once, with one, two and five threads. **Standing** (`screens.rs`): the tilted view and the box are not made again while they stand, and are once the race behind them is painted anew.
- **Rounding** (`race/raster.rs`) is what `floor` and the original's cast give, also at the ends of the numbers; what reaches out of the original's buffer is cut as before (`race/buffer.rs`).

## 6. What is left

- **Upload and present,** 1.2 ms a frame on the laptop, are now as long as half of the painting. The status bar, a sixth of each frame, mostly stays: to send only the rest would take about 0.15 ms off, and needs the frame to say which of its rows have changed.
- **The cars, the smoke, the lamps' light and the bar,** 1.4 ms a frame, are still painted by one thread. To put them down as the triangles are, the pieces of a moment (`between.rs`) must no longer be painted one by one.
- **The load,** 150 ms: what is left is the track's file, the cars' pictures and what the helpers do. To hide it the race would have to be loaded while the page before it shows.
