# A frame in less time, most of all in the dark: design

- **Date:** 2026-12-31
- **Status:** built for issue #99.
- **Scope:** how an [HD race](2026-12-26-hd-races-design.md) is painted and turned into colours, by day and under the [skies](2026-12-31-sky-design.md). What it looks like does not change by a bit.

## 1. Goal

Night, rain and storm within about a millisecond of the day at the 95th percentile, on a computer that may be ten times as slow as the one it is measured on. So what counts is the work in all, and how much of it can be done side by side.

## 2. What was in the way

Measured part by part on the build server, a storm on Downtown: painting took 0.7 ms longer than by day, turning it into colours 1.3 ms. Of that the lights took 0.3 ms, the drops 0.45, the puddles and the spray 0.35, looking the day's colours up again and adding the light 0.5, finding out which blocks have any of it 0.2, and the buildings' share of the light 0.15.

And one thing no measure showed, as only the game does it and not `deadrally-headless bench`: to tell whether a frame is another one than that on the screen, it kept a copy of each with all the planes that lie over it. That took 0.14 ms by day, 0.27 by night and 0.35 to 0.5 in a storm, and most of it was waiting for the memory.

## 3. What is different

1. **No row needs another one.** `Frame::rows` gives what turns rows into colours (`Rows`), a few at a time and in any order. `Frame::write_rgba` is the same for all of them at once, and all that `deadrally-headless` uses. The core starts no thread; whoever has some gives each a clone.
2. **Lights and drops are put down, not painted.** While a frame is painted, the weather only notes which lamps there are and how far their rays go (`layer/lamps.rs`), and where each drop falls or splashes (`layer/drops.rs`). A row's light and drops are worked out when the row is turned into colours, the drops for 32 rows at once. So this is done side by side too, and there is no plane of drops as large as the picture to be cleared, written and read again. What is painted over the drops later, the panel or a note, is marked, and it stays dry there.
3. **Tilted, turned or wavering,** a picture is made of parts of the one painted. Before that all its lights and drops are worked out (`Layer::settle`), as they were for each frame before. (Wavering needs only its drops worked out since [issue #118](2027-01-01-faster-waves-design.md): the light stays in its place.)
4. **The threads** (`crates/deadrally/src/painters.rs`) live as long as the game and sleep between frames: up to three besides the game's own, fewer where there are fewer processors, none where there is one. Each takes 64 rows at a time, so one that the system holds up holds up few. Only pictures from 1280x800 on are done so. They come from `rayon-core`: threads that stay and still may borrow a frame need `unsafe`, which this workspace forbids itself. **Not taken:** `std::thread::scope`, which makes the threads anew for each frame.
5. **Whether a frame is another one** is now said by the race: `Frame::painting` is another one whenever it has painted. Nothing is copied. The other way round it is a little less exact: a race that is painted again and looks the same, as in the countdown with nothing moving, is shown again.
6. **Smaller things:** a wall and how much of the light it takes are painted in one go instead of two. A puddle is worked out channel by channel, in half the time. Of a splash only the ring is looked at, not the square round it. Blocks that are all roof are left out of the light. The buffers of `Hd::keep_painted`, `Hd::scene`, `Hd::light_shown` and `Hd::show_spray` keep their memory or are gone.

**Tried and left:** a streak of rain eight pixels at a time is no faster, as in a row it is only some seven wide. Neither are the spray and the drops' colours worked out channel by channel.

## 4. Costs

Measured on the build server while others used it, so the least of five runs for each frame, the builds in turns: 1536x800 pixels shown at 16:10, slick look, some 900 frames of a fight on each of the same five circuits. 95 of 100 frames take less than this, in ms: painting, turning into colours and keeping a copy, together. "Before" is the build with the skies (#98).

| | Before | 1 thread | 2 threads | 4 threads |
|---|---|---|---|---|
| Downtown (track 2), day | 2.09 | 1.97 | 1.80 | 1.71 |
| Downtown (track 2), night | 3.36 | 3.06 | 2.43 | 2.15 |
| Downtown (track 2), rain | 4.69 | 3.75 | 2.93 | 2.36 |
| Downtown (track 2), storm | 4.64 | 3.81 | 2.87 | 2.49 |
| Velodrome (track 7), day | 1.73 | 1.53 | 1.44 | 1.33 |
| Velodrome (track 7), night | 3.05 | 2.60 | 1.90 | 1.74 |
| Velodrome (track 7), rain | 3.79 | 3.12 | 2.33 | 2.10 |
| Velodrome (track 7), storm | 4.37 | 3.52 | 2.53 | 2.18 |
| track 8, the darkest, day | 1.89 | 1.67 | 1.49 | 1.43 |
| track 8, the darkest, night | 2.96 | 2.50 | 1.90 | 1.85 |
| track 8, the darkest, rain | 3.88 | 3.13 | 2.50 | 2.10 |
| track 8, the darkest, storm | 3.80 | 3.32 | 2.69 | 2.24 |
| track 4, day | 2.52 | 2.28 | 2.26 | 2.16 |
| track 4, night | 3.70 | 3.57 | 3.04 | 2.94 |
| track 4, rain | 4.47 | 4.31 | 3.34 | 3.02 |
| track 4, storm | 4.53 | 4.02 | 3.29 | 2.91 |
| track 6, day | 2.20 | 2.08 | 1.88 | 2.01 |
| track 6, night | 3.69 | 3.12 | 2.56 | 2.27 |
| track 6, rain | 4.09 | 3.60 | 2.86 | 2.36 |
| track 6, storm | 4.31 | 3.66 | 2.83 | 2.58 |

Painting and colours apart, Downtown, p50 and p95:

| | Painting before | now | Colours before | 1 thread | 2 | 4 | Copy before |
|---|---|---|---|---|---|---|---|
| day | 0.85, 1.37 | 0.85, 1.39 | 0.47, 0.56 | 0.49, 0.61 | 0.27, 0.40 | 0.20, 0.25 | 0.13, 0.17 |
| night | 1.27, 1.83 | 0.98, 1.62 | 1.15, 1.27 | 1.31, 1.46 | 0.69, 0.82 | 0.43, 0.52 | 0.27, 0.33 |
| rain | 1.58, 2.23 | 1.12, 1.77 | 1.63, 1.94 | 1.85, 2.15 | 0.98, 1.18 | 0.58, 0.71 | 0.47, 0.70 |
| storm | 1.58, 2.31 | 1.09, 1.74 | 1.71, 1.91 | 2.00, 2.16 | 1.06, 1.23 | 0.67, 0.81 | 0.41, 0.60 |

More than the day's frame with as many threads: with four a night adds 0.3 to 0.8 ms, rain 0.4 to 0.9 and a storm 0.6 to 0.9, so the aim is reached; with two 0.4 to 0.8, 0.9 to 1.1 and 1.0 to 1.2. With one it is 0.8 to 1.3, 1.5 to 2.0 and 1.6 to 2.0, against 1.1 to 1.5, 1.9 to 2.6 and 1.9 to 2.6 before: there the aim is not reached. With one processor no thread is made or woken, and the colours are made as `write_rgba` makes them. In the dark they take 0.1 to 0.4 ms more than before, as the lights and the drops moved there from the painting, which got shorter by more.

On a laptop with a Core i7-1260P that a power fault holds at 0.8 to 1.9 GHz, with other work beside it (load 8 to 13), the same 250 frames of the storm on Downtown three times each, in turns and as they come: a frame took 19 to 30 ms on average before, 11 to 16 with one thread, 8 to 10 with two and 8 to 9 with four. The whole game at 2560x1600 in sway's headless output, a race in a storm from its start, three times each in turns (load 10 to 17): 15 to 22 frames a second before, 40 to 44 now. A first round, once each while the load rose from 6 to 10, was too uneven to tell anything: 57 before and 44 now in the storm, 56 and 53 in rain, of the 60 there are at most.

## 5. Tests

- **The same pictures** (not in the repository, as it needs both builds): whole runs under every sky (every race key with the pauses, the help, the bar away and back and the race abandoned; mines without the slick look; a wreck with its end at 4:3; the effect power-up; and one whose sky and look change every so often), 34,349 ticks at three moments each, on one thread; and the five fights above from the race's start, 38,200 ticks at four moments each, with four threads. All 255,847 frames are the old build's to the last bit. The first try was not: while the status bar slides in or out, the block of 16 pixels it ends in was lit by the pixels right of it alone, in 17 of those ticks.
- **Rows on their own** (`layer/dark.rs`): with a lamp, a headlight, drops, puddles, spray and something painted over them, a picture turned as a whole, in three parts in another order and after `settle` is the same.
- **Threads** (`painters.rs`): with two and with five a frame is the one that one makes.
- **Another painting** (`host.rs`) is another frame, and so is the same one in another palette.

## 6. Not in it

- Painting itself is done by one thread, as the core has no others: that is now most of a frame. Since then most of it is shared too: [HD races in half the time](2026-12-31-faster-by-day-design.md).
- Fewer drops when frames come late: it would be another picture.
