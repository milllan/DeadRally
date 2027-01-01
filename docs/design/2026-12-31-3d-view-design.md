# A view of the race in 3D: design

- **Date:** 2026-12-31
- **Status:** step A1 of issue #112: one circuit, the practice by day, and the measurement that decides whether the way holds. The plan is the council's.
- **Scope:** beyond the original, in HD games.

## 1. Goal

V in an HD race steps the camera: from above, the HD picture as it is and the default, then views in 3D. The race is the same tick by tick, and who never presses V has the same picture in the same time.

## 2. How it is made

1. **The core gives data** (`crates/core/src/world.rs`). While a frontend asks for it, the pass that paints the picture from above (`Hd::paint_moment`) paints no track and makes a `World` from the same `Between`: cars, ghost, people, the view's place, for the very moment. A pause goes to the whole tick and stands there. The intro and the race's end tilt the picture from above, which is painted for them again.
2. **The ground is state.** Each tile of 64x64 of the HD ground has a number that grows as it changes (`race/hd/world/tiles.rs`). The view asks for what is newer than what it has, so V in the middle of a race and a lost chip are no special cases. The tire marks of the tick under way are not in the ground yet: the core puts them into copies of their tiles with the painter's own code and gives those for this frame alone. A test holds the ground so put together against the painter's picture, pixel by pixel at the app's frames.
3. **Two steps to get there.** `Game::prepare_world` has the rest of the ground made, three ticks' shares in each; `Game::world_ground` then gives it, and the view takes 32 tiles a frame over while the picture from above still shows; `Game::show_world` changes over once all is there. Nothing waits. A race that starts with the view in 3D makes its ground while it loads.
4. **The boards** are painted by their own painters onto a clear picture (`race/hd/world/boards.rs`). Clear is an entry of the palette no board has; the painters mix a letter's soft edge with what is under it, so a pixel is see-through by as much as it is that. The frontend gets only the parts that have changed.
5. **`crates/view3d`** draws with wgpu, off the screen, 4 samples a pixel, and reads the frame back; SDL shows it, and the boards over it, as any other picture. No `unsafe`, only Vulkan, Direct3D 12 and Metal. Textures and target are sRGB, so light adds up as light. Tiles lie on a grid of their size, so each brings its own smaller copies, and the chain ends where a tile is one pixel.
6. **The cameras** (`crates/view3d/src/camera`) have a note of their own: [2027-01-01-3d-cameras-design.md](2027-01-01-3d-cameras-design.md). The middle of each view is that of what the status bar leaves free. What is near the line between the eye and the car, or the road just before it, covers one of a pixel's four samples and more of them further from the line: that is the dithering, without dots, and two walls one behind the other hide no more than one. The scene's faces have one side, as the original draws them.
7. **What shows** is worked out for every frame in `crates/deadrally/src/race3d.rs`: the wish (`HdPicture::camera`), the race, the chip, F11. An error gives the picture from above, painted for that same frame, with a note; the next race tries again. A software adapter counts as none.

## 3. Looks

The original's colours: the ground's own, its dark a little lifted and never quite black, so that the road can be told from its side in a shadow; the scene's flat colours and corner lights, darker towards a wall's foot. Past the track's edge its picture goes on in the mirror, more and more blurred, into its sides' colour. Cars are lit from where the original's buildings are, and lose light in the painted shadows.

