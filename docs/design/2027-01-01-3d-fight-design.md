# The fight in the 3D view: design

- **Date:** 2027-01-01
- **Status:** step C of issue #112, on the 3D view of [2026-12-31](2026-12-31-3d-view-design.md).
- **Scope:** beyond the original, in HD games.

## 1. Goal

Every HD race can be driven in 3D: all that shoots, burns, smokes, lies on the track or stands beside it is there, at the moment and the place it has in the picture from above, and what can hurt the car is never hidden. The race is the same tick by tick.

## 2. What the core tells

1. **Births are state** (`crates/core/src/world/fight.rs`, `race/hd/world/fight.rs`). A shot shows for one tick, and at 60 Hz one frame in six runs two: read off the picture's pieces, some would be missed. So the race tells each puff, shot, hit, spark, blast and splash as it happens, and the world has all of the last ticks, each with the tick it was born in. A view keeps none of them: a slow computer, a pause, V in the middle of a race and a lost chip are no special cases.
2. **Each family once.** The picture has most things twice, for the usual look and for the slick one. The births come from one place in the race each. A shot that hurts a car is a hit; one that meets a wall, or a car it cannot hurt, is a spark, never both.
3. **States, wherever they are.** The picture from above leaves out a wreck's fire outside its view. The world has the car's state: wrecked and since when, damaged, braking, its lamps, its rocket, its spikes, and whether the rules still show it. All armed mines, power-ups and people are in it.
4. **Nobody asks, nothing is done.** The births are gathered only while a frontend wants the world. Tests drive the same race four times, unasked, asked at every tick, at every ninth and from the middle on: the same race and the same births.

## 3. What the view makes of it

1. **Effects** (`crates/view3d/src/effects/`) are functions of a birth and the time since. Only the cars' last 150 ticks are kept, for the smoke and dust they leave behind. All are flat pictures drawn by code, in the palette's own fire and smoke, sorted and drawn in one go. The light they throw is a small picture of the ground from above that every shader reads, so a light costs the same whatever it falls on.
2. **Bodies** (`bodies.rs`, `cars.rs`, `things.rs`) are the player's own models or simple ones; power-ups without one are the original's pictures, turned to the camera. The original's pictures of people show them from straight above, which stood up is a blot: the simple ones (`people.rs`) have its colours and sway as they do, and fall. A damaged car goes from its clean pictures to its worn ones place by place; one without those gets soot. From 12 m away, which is all the tilted camera sees, a model has fewer triangles (`coarser.rs`), its corners missed by less than a pixel: a car of 20,000 has some 5,000. The pictures of the cars are half as large on the chip as in the files, 23 MB a car and not 90; the player's own gets them in full, on a thread of their own once the race says which car that is (`sharp.rs`). People go from pose to pose by the two poses' corners mixed in the shader.
3. **What matters to the driver** is not thinned by the camera: people, power-ups, mines, their lamps, sparks and shots. Smoke is, round the line to the player's car and close to the camera. Words stand over their place, as large from anywhere, with nothing before them.
4. **The mushroom** pulls the original's picture apart in waves. Here the whole view leans, pulls and swells by the same waves for as long (`sway.rs`).

## 4. What it costs

`deadrally -hd -novsync --bench3d=race` drives Quick Races of four cars and takes turns between the picture from above and the tilted camera. On the laptop of the first design (Intel Iris Xe), at 1.2 to 1.5 GHz with other work beside it:

| work, in ms | median | 95 % | 99 % | later than 17.5 ms |
|---|---|---|---|---|
| from above | 3.9 | 6.1 | 8.7 | 0.4 % |
| tilted | 10.1 | 13.1 | 16.2 | 1.1 % |
| from above, without vsync | 3.9 | 5.9 | 8.1 | 1.5 % |
| tilted, without vsync | 10.4 | 13.7 | 16.0 | 2.1 % |

So few frames come late, but the gate of 12 ms for 95 % of them is missed by 1 to 2 ms in a full fight. Half of a frame is the wait for the chip: of its time the cars and things take about 0.6 ms, the effects 0.2, the ground 0.8 and the walls 0.3, measured by leaving each out in turn.
