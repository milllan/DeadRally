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

TIMES

## 4. Tests

- **Every wave** (`wavering.rs`): the 120 steps the waves take to come round, under each sky and in both looks, with the status bar in, away and sliding, and walls, lamps' light, shadows, edges, drops and a map in the picture. With helpers that do the bands from the last to the first and without, the picture and its colours are those of the old way, which is kept in the test alone.
- **The bar beside the waves** is as it is now when they begin and end, after another screen, in another palette and as the sky and the panel change.
- **The same races** (not in the repository, as it needs both builds): SAME

## 5. What is left

A wavering frame still writes a second picture with all its planes, and most of what it takes now is to wait for the memory. To leave that out, the squares would have to be pulled as the rows are turned into colours, by everything that reads a frame.
