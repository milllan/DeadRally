# A view of the race in 3D: design

- **Date:** 2026-12-31
- **Status:** steps A, C and D of issue #112: every race on every circuit under every sky, from three cameras. The plan is the council's.
- **Scope:** beyond the original, in HD games.

## 1. Goal

V in an HD race steps the camera: from above, the HD picture as it is and the default, then views in 3D. The race is the same tick by tick, and who never presses V has the same picture in the same time.

## 2. How it is made

1. **The core gives data** (`crates/core/src/world.rs`). While a frontend asks for it, the pass that paints the picture from above (`Hd::paint_moment`) paints no track and makes a `World` from the same `Between`: cars, ghost, people, the view's place, for the very moment. A pause goes to the whole tick and stands there. The intro and the race's end tilt the picture from above, which is painted for them again.
2. **The ground is state.** Each tile of 64x64 of the HD ground has a number that grows as it changes (`race/hd/world/tiles.rs`). The view asks for what is newer than what it has, so V in the middle of a race and a lost chip are no special cases. The tire marks of the tick under way are not in the ground yet: the core puts them into copies of their tiles with the painter's own code and gives those for this frame alone. A test holds the ground so put together against the painter's picture, pixel by pixel at the app's frames.
3. **Two steps to get there.** `Game::prepare_world` has the rest of the ground made, two ticks' shares in each; `Game::world_ground` then gives it, and the view takes some tiles over with each frame while the picture from above still shows; `Game::show_world` changes over once every tile has been there once. What changes meanwhile comes with the frames, some tiles in each and those near the car first: in the rain more changes than a frame could take. What may be late, and by how much, is in the [note on speed](2027-01-01-3d-speed-design.md), § 2. Nothing waits. So does a race that starts with the view in 3D: its start tilts the picture from above for five seconds, and the view is there in less than that.
4. **The boards** are painted by their own painters onto a clear picture (`race/hd/world/boards.rs`). Clear is an entry of the palette no board has; the painters mix a letter's soft edge with what is under it, so a pixel is see-through by as much as it is that. The frontend gets only the parts that have changed. What a power-up gave is written in the world and not on them, so it is in the way of nothing that the player is told there. As F1 fades the race to the help, the boards go dark by their palette and the frame by as much (`Shown3d::light`).
5. **`crates/view3d`** draws with wgpu, off the screen, 4 samples a pixel, and reads the frame back; SDL shows it, and the boards over it, as any other picture. What that costs, and what was done about it, is in [2027-01-01-3d-speed-design.md](2027-01-01-3d-speed-design.md). No `unsafe`, only Vulkan, Direct3D 12 and Metal. Textures and target are sRGB, so light adds up as light. Tiles lie on a grid of their size, so each brings its own smaller copies, and the chain ends where a tile is one pixel.
6. **The cameras** (`crates/view3d/src/camera`) have a note of their own: [2027-01-01-3d-cameras-design.md](2027-01-01-3d-cameras-design.md). The middle of each view is that of what the status bar leaves free. What is near the line between the eye and the car, or the road just before it, covers one of a pixel's four samples and more of them further from the line: that is the dithering, without dots, and two walls one behind the other hide no more than one. The scene's faces have one side, as the original draws them.
7. **What shows** is worked out for every frame in `crates/deadrally/src/race3d.rs`: the wish (`HdPicture::camera`), the race, the chip, F11. An error gives the picture from above, painted for that same frame, with a note; the next race tries again. A software adapter counts as none. The chip is looked for, and the models are read, on a thread once the view is wanted: with one in 3D kept from the last start from the game's start on, else from the first V. Where there is none the wish goes back to the picture from above, in the config file too.
8. **The wait for the first V** is some two seconds on a busy laptop. What frames are drawn with (`kit.rs`), the race's own cars and its track are got ready at the same time, on threads; of the cars only those that race. Nothing of that is done on the race's thread but the ground's tiles, for no more than 3 ms of each frame, and the note on V stays until the view is there. To get the chip and the models ready from above already, before anybody has pressed V, was tried and left: one to seven frames of a race's first ten seconds took longer than 20 ms, where none did without it, and it took 300 to 500 MB.

## 3. Looks

All of the world is made by code from the original's own data (`crates/view3d/src/looks`), on a thread, once a race's ground is there; a second race on the same track has it at once. The picture from above shows until then, which is while the race's start tilts it anyway: no race waits.

1. **The ground** is the track's own picture, lifted by each place's own brightness, so that the road can be read in a painted shadow, with a grain of its own close up. The original mixes its road from dots of a few colours. From above that is asphalt, but a dot is 15 cm wide and from behind a car a blot as large as a plate. So the looks have that picture once more without its dots, at twice the original's size (`looks/clean.rs`): each place takes the mean along those short lines through it that are the most even, which in dots is every way, and on a line, a kerb or a slab only the way that goes. What stands out from the dots over several pixels, a pebble or a stud, stays. How much there was of the dots says how strong the grain is that takes their place. Lines are drawn sharp by a map of their sides, made from that picture too. That and all other looks are made from the track without what the race has left on it, tire marks and craters, however late V comes: the core keeps each tile as it was before the first of them (`Ground::clean`). A tire's mark turns each dot of the road into a darker entry of the palette, blue beside brown. So what shows there is the clean road, as much darker as the mark is over its own width; blood and all that is no darker stays as the race has it. So does a crater, which is as dark as a mark: by its colours alone it cannot be told from one, so the core also keeps the tiles with craters or mines in them as they are without the marks (`Ground::pictured`). What the race leaves is told apart by the texture's alpha, how much of a pixel is the track's own, and there the map does not count. Where the original has a depth in the ground, circuit 6's canyons, the pit of circuit 4 and the shafts of circuit 3, the ground is open: their walls and floors are faces of the scene as all else, and before the ground is drawn they are drawn once more, pressed flat and for their depth alone, so that it is left out there (`Lump::is_pit`). Their pictures, water, lava and lights, have to be drawn before that too. Behind a canyon that is open where it goes on past the track's side is dark earth. A mine can be laid over a canyon's very edge; where the race has painted one into the ground, or its crater, the ground stays. The Arena's embers lie nearly five metres below its road too, but not in a pit, and its picture is black there. So its ground stays whole, for the cars, the mines and the marks, and the embers are drawn on it after it, each where the way from the eye to it goes through the ground: they look and move as what is so deep does (`shaders/embers.wgsl`). They show where there is no ground, and the road's deepest shadows are as black as that. So each track with such embers has it found once as the large parts of the picture that are black and hang together (`Maps::leave_out`), and it is kept in the alpha of a texture that the ground's shader reads anyway.
2. **What stands there:** triangles in one plane are joined into walls, and what is as large as a house gets windows, doors and shutters; F4 takes them off with the signs. Round the track stands more of the same town, a ridge, mesas or trees, so there is no black horizon. The pictures stuck on roofs take the roof's light, and its samples where that is in the way. Many of the original's fences and ramps begin one step of its heights, 12 cm, over the ground: their feet go down to it. A tree's crown, a ball of some 50 facets, is bent round and cut into tufts (`looks/leaves.rs`), and only leaves are left of its outline. In the jungle a car can go through all plants, and its driver's eye with it: leaves that hang, single sheets with open sides (`leaves::hang`) and crowns, thin out from 4 m before the eye and are gone at 1.5 m, by samples as what is in the way of the car is. A hedge, a cactus or a stand is as green, but a closed body, and stays; so does a palm's trunk. Suburbia's garden lamps are white cones in the scene with a picture of the lid above them: they are built anew (`looks/garden.rs`), and that picture is left out. Close up a wall has dents, scratches and stains of its own from the grain's third layer, and all that stands or hangs near the road has some of its light and colour from below.
3. **Group 0 of the shaders** (`frame.rs`, `shaders/common.wgsl`) is what all in the world shares: the camera, the air, the track's pictures, the picture of the lamps' light from above, and the water. `light_at` is all light on a thing.
4. **The skies** (`air.rs`) are numbers for each sky and track. The world carries the sky, the weather's clock, the lightning and the water. The puddles are the core's own map, as from above, also where rain is only a look: V must not move a puddle. Night and rain take colour out of the road as they do from above. A reversed circuit has a palette of its own and so its sky takes the track's hue.
5. **The rain** is drops that stand in the world, lit by the lamps, with splashes where they land. Of the two tried it was the cheaper, and it passes the car as one drives.

**Cost** on an Iris Xe, 1536x960, each variant against the whole within one run: the world is about 2 to 3 ms of the chip's time, the walls 0.5 of it, the ground's shader 1.0, the rain 0.3 to 0.5, the wet road 0.2. A frame that draws the cars alone waits some 3 ms for the chip all the same.

## 4. The measurement

`deadrally -hd --bench3d` plays a practice on the first circuit in the game's own loop with the computer at the wheel, and takes turns: two laps from above, two tilted, three times each. The gate: 95 % of the frames within 12 ms of work, the wait for the screen left out, and with vsync at most 5 % of them later than 17.5 ms after the last. Before the world had its looks it held. On a laptop with an Intel Iris Xe (Core i7-1260P), hot and held down to 1.1 to 1.5 GHz, with other work beside it, three runs with vsync:

| work, in ms | median | 95 % | 99 % | later than 17.5 ms |
|---|---|---|---|---|
| from above | 4.3 to 4.9 | 6.3 to 8.0 | 8.3 to 11.3 | 0.4 to 0.9 % |
| tilted | 7.3 to 7.7 | 10.3 to 11.5 | 13.1 to 14.5 | 0.7 to 1.2 % |
| tilted, four cars, without vsync | 7.4 | 10.6 | 12.8 | 2.0 % |

With the looks it does not hold at 1536x960 there, and it does at 1280x800, but for one of the two halves of Downtown's rain. Both sizes in turns of 150 frames within one run, without vsync, each given as two halves of the frames:

| work, in ms | 1536x960: median | 95 % | 1280x800: median | 95 % |
|---|---|---|---|---|
| Downtown, day | 9.2, 9.4 | 13.2, 13.0 | 7.3, 7.4 | 10.8, 10.1 |
| Downtown, rain | 11.1, 11.5 | 14.9, 15.3 | 9.0, 8.6 | 11.8, 12.3 |
| Suburbia, storm | 10.9, 10.2 | 15.1, 14.3 | 8.4, 8.6 | 10.9, 10.9 |

Most of it is the chip, which draws while the boards are painted. So a race has 960, 800 or 640 rows (`crates/deadrally/src/pace.rs`), and within it the size does not change:

- **One size less** for the next race if more than 15 of 300 frames took longer than 12 ms.
- **One size more** if at no time more than 15 of 300 took longer than 7 ms. The next size has 1.44 or 1.56 times the pixels, so what took 7 ms takes at most 11 there, and a computer does not go to and fro. A race of less than 300 frames says nothing, nor do frames of a pause or one that is saved as a picture.
- **Kept** for the next start as `view_rows` in `config.toml`. Who has none begins at 800: a first race that is smooth is worth more than one that is sharp, and a fast computer goes up after it. What `--bench3d` finds is not kept.

Chase on Suburbia in a storm, the hardest there is so far, on the same laptop, hot and at 1.0 to 1.3 GHz, one run for each size:

| work, in ms | median | 95 % | later than 17.5 ms |
|---|---|---|---|
| 1536x960 | 13.2 | 17.3 | 7.6 % |
| 1280x800 | 10.9 | 13.6 | 1.9 % |
| 1024x640 | 8.3 | 10.8 | 1.8 % |

So there it comes to 640 rows and stays at them: they hold the 12 ms, and are not easy.

At 1024x640, laid on a screen of 2560x1600 with linear scaling, the road and the car are softer and not ugly. The boards are a picture of their own over it and as sharp at every size, also in a picture saved with Insert, which has at least 960 rows.

## 5. Not yet

- **E:** larger sizes than 1536x960; the row in Configure.
