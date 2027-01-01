# What the 3D view costs, and where that goes

- **Date:** 1 January 2027
- **The view:** [2026-12-31-3d-view-design.md](2026-12-31-3d-view-design.md). Its gate stays: 95 % of the frames within 12 ms of work.
- **The computer:** an Intel Iris Xe (Core i7-1260P), often hot, with other work beside the game.

## 1. How it was measured

A build of its own, not in the repository, writes the chip's clock between the parts of a frame and draws every frame by another variant than the last, in turns, in the game's own loop (`--bench3d`, 1536x960). So two variants see the same road within a sixtieth of a second, and a part's time is known to some 0.02 ms, where whole runs differ by a millisecond and more.

**The chip does not run fast.** It can do 1400 MHz, and while it is awake in a race it does 450 for most of the time: its own control holds it there as long as it gets done within a frame. So its time is a matter of how much it has to do.

A frame in Chase, in Suburbia's storm, before any of what follows, median in ms:

| the chip, 6.2 in all | | the processor | |
|---|---|---|---|
| houses, trees, lamps | 1.7 | the race's ticks | 0.6 |
| the ground | 1.3 | the scene handed over | 1.5 |
| copied out | 1.0 | the boards, while the chip draws | 1.6 |
| the player's car | 0.5 | the frame to SDL | 1.0 |
| samples made into pixels | 0.4 | | |
| rain and words | 0.4 | | |
| all else | 0.9 | | |

## 2. What was done

1. **The way back in one pass** (`gather.rs`). A compute shader brings each pixel's four samples together and writes the colour right into memory that the processor reads, where the chip shares that with it; else the bytes are copied once more. The two steps before took 1.3 to 1.4 ms, this 0.7. On 252 pictures, of all circuits, cameras and skies and of four fights, no pixel is off by more than 1 of 256.
2. **Shapes first, then colours** (`looks/mod.rs`, `scene.wgsl`). A camera over a town looks through several houses, one behind the other, each of which covers one of a pixel's four samples and the same one: the colours of all of them were worked out, and those of one were seen. Now all the scene is drawn first without colours, by a shader that only says which samples it covers, and then the colours where the depth is exactly that. In Downtown by day, in Tilted, the chip takes 0.4 ms less for a frame at the median and 1.2 ms in the worst twentieth, in Suburbia's storm in Chase 0.3 and 0.5. The shapes have a pass of their own without a picture for colours: as part of the other one, which was tried first, the driver lost all that came after them in half of the frames, on the real chip alone. So whatever is done here is looked at on one, frame by frame, and not only by lavapipe.
3. **The first V** (`kit.rs`, `cars.rs`, `chip.rs`). It took 4.8 seconds on the laptop, one thing after the other: the chip and all there is to draw with 2.6, the track's signs 0.1, its ground 1.2, its looks 0.9. The chip itself is there in some hundredths of a second, so the track begins then, beside the rest. Of the player's models only those of the cars in the race are read, 3 files in a practice instead of 21. The grain is made in a fifth of the work, by tables of its hills' heights, the map of the lines in less than half the time, smaller copies of pictures in half. Together some two seconds, and 2.3 to 2.4 with the clean road that came in the meantime, where it would have been 5.0.
4. **A race that begins in 3D** lost 21 to 26 ticks, for its ground was made in one go while it loads. Now it is made like that of a race that V comes into, a share with each tick, and none is lost.
5. **No long frame on the way there.** The system clears memory as the chip uses it first, a whole block at once, and whoever gives the chip something to do waits for that. wgpu asks for blocks of 128 MB, which took 60 to 90 ms of a frame; now they have 8. What is to be drawn on is used once before the race needs it, pictures go over in bands of 1 MB, and no thread waits for the chip in a way that keeps the others from it. The longest frame while it loads is some 30 ms, as they come now and then on that laptop all the same.
6. **Less asked of each pixel** (`common.wgsl`, `ground.wgsl`, `car.wgsl`), of which a frame has a million and a half before its samples. The size of the ground's pictures comes with the frame's numbers, where each pixel asked the chip for it three times; the chip finds itself how soft a picture is to be looked at; of the lamps' light nothing is worked out on a dry day, nor of the air within 14 metres, where there is none; a car's corners bring the light of the lamps on the track with them. 0.25 to 0.34 ms less for a frame at the median, in Suburbia's storm, in Downtown by day and in a fight. What one sees of it: past a track's side its very last pixel runs out into the land, where it was the last but one. The light of the other cars' lamps stays a matter of each pixel: a pick-up's tailgate has too few corners for it.
   The chip works on sixteen of the ground's pixels at a time as long as its shader is short enough, and else on eight, which takes half as long again. A loop of eight looks at a picture, in a branch that hardly a pixel takes, was enough for that. So a change there is measured on the chip even where it looks like nothing.
7. **The chip begins sooner** (`target.rs`). To write down a frame's draws takes the processor a millisecond and more, and the chip had nothing to do meanwhile. Now it gets the scene's shapes first and is at work on them while the rest is written down: 0.2 ms less for a frame.
8. **Less of the scene is drawn with holes** (`lumps.rs`). What may be in the way of seeing a car is drawn by a dearer shader. That was asked for a ball round each house, and a long house's ball reaches far past it. Now its box is asked: 0.1 to 0.3 ms less of the shapes. A wall's base colour is worked out at its corners: 0.05 to 0.07 ms less, all of it by that.
9. **The ground's changes go to the chip while it draws** (`ground.rs`). In a fight some seven of the ground's tiles change with each frame, most of them old marks in the rain that go out far behind the cars. To work them out and send them took 0.9 ms before each frame. Now that is done for the next frame once the chip is at work on this one, when the race's thread would only wait for it. 0.9 to 1.0 ms less for a frame in a fight at the median.
   - **With the very frame** still comes what is new in a tile with any part within 5 metres of the player's car, for a mark begins at its wheels; a tile with a new picture in it, a crater or a mine, wherever it is; and what holds for one frame alone.
   - **All the rest is late,** by one frame for the six changed tiles nearest to the car. Of the others one within 60 metres and one farther off have their turn in each frame: with a hundred of them that is up to a hundred frames, 1.7 seconds. In a race that goes on these are marks that go out in the rain, and those of cars far off.
   - **Who comes back** to 3D after a while from above gets all at once that has changed and is in sight, and 32 more tiles with each frame of the camera's flight. After 16 seconds of a fight in the storm 241 tiles had changed; the first frame took 30 ms, the others 11 to 18, and all was there after eight. 126 tiles in sight at once add 15 ms to that one frame. Before the first V of a race they come while its looks are still being made.
   - **In a pause** frames are drawn until nothing is left out, with 64 tiles each.

## 3. What was tried and left

- **A frame drawn ahead:** the race's thread hands a frame over and takes the last one, so it never waits. That is by far the largest gain that is left: in a fight in Suburbia's storm, at 1280x800, 8.0 ms of work become 5.6 at the median and 10.6 become 7.7 at the 95th hundredth, and of the late frames an eighth is left. But each key does what it does a frame later, 16.7 ms. A racing game should not take that from its player unasked.
- **SDL's other ways to the screen:** to hand the frame over by Vulkan or by SDL's GPU interface (`SDL_RENDER_DRIVER`) takes 3.7 ms where OpenGL, which it takes by itself, needs 1.5.
- **Two samples for each pixel in place of four:** 1 ms less of the chip's time of 4, but edges in two steps, and a wall in the way could only be half there or not at all. With all of the above there is no need for it.
- **Leaving out the houses beside the picture** and not only those behind the camera: nothing. A track has some 10,000 corners, and what a frame takes is its pixels.
- **A tile's smaller copies by other sums:** 15 % less, as most of it is the way to the memory. It halved the time for the cars' pictures, so it stayed.
- **Link-time optimisation and no overflow checks in the libraries:** nothing that can be measured.
- **The houses' shader apart from that of all else:** nothing, though it lets the chip work on twice as many pixels in one go: it does as many sums as before.
- **Leaving out of the houses' shader what is not seen at a pixel,** panes outside their windows, pipes far from the wall's end, bricks far off: nothing either.
- **A finer model for cars near by, between the whole one and that for afar:** a car has some 14,000 triangles, and with 1 cm of freedom it loses a tenth to a third of them. Even the one for afar, 5 cm off, for all cars would only bring 0.2 ms.

## 4. What is left

**Where a frame goes now,** in a fight in Suburbia's storm in Chase, at 1280x800, median in ms, 8.4 in all: the race's ticks 0.8, the scene handed over until the chip begins 1.0, the chip 4.5 from then on, the frame to SDL 0.7, and between all that some small things. The boards and the ground's tiles for the next frame, 1.9, fall into the chip's time. The chip has 2 million cycles to do and runs at 400 MHz.

**The wait for the chip** is so the largest part. Two ways lead past it:

1. **A frame drawn ahead** (above): 2.4 ms less at the median, for a frame's delay of every key. It is ruled out for that.
2. **The chip shows the frame itself,** issue #144, for which there is [a plan](2027-01-01-present-design.md). A trial of its own, a picture of 1536x960 with four samples that takes the chip 4 ms, and 3 ms of other work, cost the thread 8.9 ms by way of memory and SDL, and 3.5 ms where wgpu showed it, with the same delay: the wait and the way through memory are both gone. But SDL's renderer cannot draw into such a window. Everything the game draws by it, from the picture from above, the menus and the films to the notes and the status bar, would need a second way by wgpu, and the first one would have to stay for computers without Vulkan, Direct3D 12 or Metal. And SDL's window is none that Rust lets another thread share, so the surface on it takes `unsafe`, which these crates forbid.
