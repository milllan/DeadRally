# The mushroom's waves in less time: design

- **Date:** 2027-01-01
- **Status:** built for [issue #118](https://github.com/milllan/DeadRally/issues/118).
- **Scope:** the view of an [HD race](2026-12-26-hd-races-design.md) from above while the effect power-up makes it waver. What it looks like does not change by a bit. The [view in 3D](2026-12-31-3d-view-design.md) sways in a way of its own, which takes no time worth speaking of.

## 1. What took the time

The original pulls its view apart in squares of 2x2 pixels, so the HD picture is pulled apart in some 16,000 squares of 8x8, each from a row and a column of its own. Each of a square's rows was taken by itself, 128,000 of them, and each asked every plane of the layer over the picture whether it has anything there: the edges, the shade, two lights, and in the dark what takes the light and the drops. All of the picture was copied before that, and the status bar's colours, which other frames have worked out ahead, were blended anew in each frame.

## 2. What is different

1. **Plane by plane** (`layer/pulled.rs`, `race/hd/wavering.rs`). Where each plane has something is put down once a frame, a bit for each block of 16 pixels in eight rows, so one look tells whether a square may have some of it. Then each plane takes all such squares of eight rows, one after the other and each whole, straight from its numbers.
2. **In bands** of 64 rows, as the track and the buildings are, so the game's threads share it.
3. **The status bar stays** in the wavering picture as it does in the other one (2.19 of the HD races' design): only its rows that have changed are taken, and its colours are worked out ahead for whichever of the two shows. Another screen made in the picture's place, another sky or another panel has all of the bar taken anew.
4. **The lamps' light is not worked out for it.** It stays where it is while the picture under it is pulled, so it is done as the rows are turned into colours, as for any frame. The drops do go with the picture and are still drawn before, by the threads too.

**Not taken: to pull the finished colours,** as the issue proposes. In the dark the light and the puddles stay in their places on the screen while the picture is pulled, so it would be another picture.

## 3. Times

In ms, median and 95 %, on one thread, 1536x800 pixels shown at 16:10: the same frames of whole races in both builds, the least of six or seven runs of each frame, the builds in turns. The build server had much other work (load 15 to 50 for its 32 processors), which the wavering frames feel more than others, so the numbers are higher than on a server at rest. A frame is its ticks, its picture and its colours.

| | Painting before | now | other frames | Whole frame before | now | other frames |
|---|---|---|---|---|---|---|
| day, plain | 2.3, 2.6 | 1.0, 1.2 | 0.6, 1.1 | 3.3, 3.9 | 1.6, 1.9 | 1.1, 2.5 |
| day, slick | 6.2, 6.9 | 1.5, 1.8 | 0.9, 1.3 | 7.5, 8.7 | 2.3, 2.8 | 1.6, 2.9 |
| night, plain | 8.0, 14.4 | 2.4, 4.6 | 1.0, 2.1 | 11.2, 18.4 | 4.5, 7.7 | 2.5, 4.6 |
| night, slick | 8.5, 14.6 | 2.3, 4.2 | 1.2, 2.0 | 11.7, 18.8 | 4.3, 7.4 | 3.0, 4.5 |
| rain, plain | 7.3, 13.2 | 3.1, 5.2 | 1.6, 2.4 | 10.1, 17.0 | 5.8, 9.4 | 3.8, 5.5 |
| rain, slick | 11.7, 16.1 | 3.3, 5.0 | 1.6, 2.4 | 15.1, 20.8 | 6.0, 8.6 | 3.9, 5.6 |
| storm, plain | 10.9, 14.4 | 2.9, 4.5 | 1.0, 2.2 | 14.9, 19.2 | 5.3, 7.7 | 2.9, 4.7 |
| storm, slick | 15.6, 21.0 | 3.3, 5.6 | 1.3, 2.5 | 20.2, 26.6 | 5.9, 9.3 | 3.5, 5.2 |

Painting has all that the waves add but for the colours; in the rain the drops are drawn there too, which other frames do with the colours. What the bands gain from the game's threads is not in the table.

The waves alone, over and over on one picture with walls, lights, edges and, in the storm, drops: 0.19 ms by day and 0.38 in a storm in the plain look, 0.52 and 0.91 in the slick one. Square by square it was 1 to 2, 3 to 4, 4 to 5 and 7 to 15.

The command in the issue, circuit 17 in the first car in a storm, meets no mushroom any more, as the computer has driven a little differently since. These do: `deadrally-headless drives --circuit 6 --car 2 --rules laps`, by night from tick 731 and by day from 4268; the same with `--rules mines --sky storm` from 6330; and `--circuit 2 --car 4 --rules laps --sky rain` from 1173.

## 4. Tests

- **Every wave** (`wavering.rs`): the 120 steps the waves take to come round, under each sky and in both looks, with the status bar in, away and sliding, and walls, lamps' light, shadows, edges, drops and a map in the picture. With helpers that do the bands from the last to the first and without, the picture and its colours are those of the old way, which is kept in the test alone.
- **The bar beside the waves** is as it is now when they begin and end, after another screen, in another palette and as the sky and the panel change.
- **The same races** (not in the repository, as it needs both builds): whole races from those drives with a mushroom under each sky, in both looks, 25,350 frames and 3,378 of them wavering. Every one has the same colours to the last bit in the build before and in this one, on one thread and with four.

## 5. What is left

A wavering frame still writes a second picture with all its planes, and most of what it takes now is to wait for the memory. To leave that out, the squares would have to be pulled as the rows are turned into colours, by everything that reads a frame.
