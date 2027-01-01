# A view of the race in 3D: design

- **Date:** 2026-12-31
- **Status:** step A1 of issue #112: one circuit, the practice by day, the tilted camera, and the measurement that decides whether the way holds. The plan is the council's.
- **Scope:** beyond the original, in HD games.

## 1. Goal

V in an HD race steps the camera: from above, the HD picture as it is and the default, then views in 3D. The race is the same tick by tick, and who never presses V has the same picture in the same time.

## 2. How it is made

1. **The core gives data** (`crates/core/src/world.rs`). While a frontend asks for it, the pass that paints the picture from above (`Hd::paint_moment`) paints no track and makes a `World` from the same `Between`: cars, ghost, people, the view's place, for the very moment. A pause goes to the whole tick and stands there. The intro and the race's end tilt the picture from above, which is painted for them again.
2. **The ground is state.** Each tile of 64x64 of the HD ground has a number that grows as it changes (`race/hd/world/tiles.rs`). The view asks for what is newer than what it has, so V in the middle of a race and a lost chip are no special cases. The tire marks of the tick under way are not in the ground yet: the core puts them into copies of their tiles with the painter's own code and gives those for this frame alone. A test holds the ground so put together against the painter's picture, pixel by pixel at the app's frames.
3. **Two steps to get there.** `Game::prepare_world` has the rest of the ground made, three ticks' shares in each; `Game::world_ground` then gives it, and the view takes 32 tiles a frame over while the picture from above still shows; `Game::show_world` changes over once all is there. Nothing waits. A race that starts with the view in 3D makes its ground while it loads.
4. **The boards** are painted by their own painters onto a clear picture (`race/hd/world/boards.rs`). Clear is an entry of the palette no board has; the painters mix a letter's soft edge with what is under it, so a pixel is see-through by as much as it is that. The frontend gets only the parts that have changed.
5. **`crates/view3d`** draws with wgpu, off the screen, 4 samples a pixel, and reads the frame back; SDL shows it, and the boards over it, as any other picture. No `unsafe`, only Vulkan, Direct3D 12 and Metal. Textures and target are sRGB, so light adds up as light. Tiles lie on a grid of their size, so each brings its own smaller copies, and the chain ends where a tile is one pixel.
6. **The camera** is 13 m behind the car, 15 m up, looks 5 m ahead of it, 62 degrees wide, and turns after it with a spring of 0.25 s. The middle of the view is that of what the status bar leaves free. A wall within 1.5 m of the line between camera and car covers one of a pixel's four samples: that is the dithering, without dots, and two walls one behind the other hide no more than one. The scene's faces have one side, as the original draws them, so a house the camera is in is not seen.
7. **What shows** is worked out for every frame in `crates/deadrally/src/race3d.rs`: the wish (`HdPicture::camera`), the race, the chip, F11. An error gives the picture from above, painted for that same frame, with a note; the next race tries again. A software adapter counts as none. The chip is looked for as a race that can show it loads, not in the menus; where there is none the wish goes back to the picture from above, in the config file too.

## 3. Looks

The original's colours: the ground's own, its dark a little lifted and never quite black, so that the road can be told from its side in a shadow; the scene's flat colours and corner lights, darker towards a wall's foot. Past the track's edge its picture goes on in the mirror, more and more blurred, into its sides' colour. Cars are lit from where the original's buildings are, and lose light in the painted shadows.

## 4. The measurement

`deadrally -hd --bench3d` plays a practice on the first circuit in the game's own loop with the computer at the wheel, and takes turns: two laps from above, two tilted, three times each. The gate: 95 % of the frames within 12 ms of work, the wait for the screen left out, and with vsync at most 5 % of them later than 17.5 ms after the last. It holds. On a laptop with an Intel Iris Xe (Core i7-1260P), hot and held down to 1.1 to 1.5 GHz, with other work beside it, three runs with vsync:

| work, in ms | median | 95 % | 99 % | later than 17.5 ms |
|---|---|---|---|---|
| from above | 4.3 to 4.9 | 6.3 to 8.0 | 8.3 to 11.3 | 0.4 to 0.9 % |
| tilted | 7.3 to 7.7 | 10.3 to 11.5 | 13.1 to 14.5 | 0.7 to 1.2 % |
| tilted, four cars, without vsync | 7.4 | 10.6 | 12.8 | 2.0 % |

So a frame in 3D takes some 1.6 times as long as one from above, and a slower computer than this one will need a smaller size (step E). Most of it is the wait for the chip and the boards, 2 ms each, and the boards are painted while the chip draws.

## 5. Not yet

- **A2:** the other circuits looked at one by one, and a drive over all of them as a test.
- **B:** the camera behind the car, sky, the track's edge, and buildings a low camera runs into. The tilted camera never sees the horizon, so there is only a far colour and air.
- **C:** effects: tire smoke is not shown yet, people are the original's flat pictures turned to the camera, and neither damage nor a wreck shows on a car. The white stripe that tells the player's own car is on its pictures and not on the models.
- **D and E:** night, rain, headlights; other sizes than 1536x960 and their choice by a measurement; the row in Configure and the line in the race's help.
