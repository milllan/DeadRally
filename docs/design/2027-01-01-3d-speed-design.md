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

## 3. What was tried and left

- **Link-time optimisation and no overflow checks in the libraries:** nothing that can be measured.
- **The houses' shader apart from that of all else:** nothing, though it lets the chip work on twice as many pixels in one go: it does as many sums as before.
- **Leaving out of the houses' shader what is not seen at a pixel,** panes outside their windows, pipes far from the wall's end, bricks far off: nothing either.
