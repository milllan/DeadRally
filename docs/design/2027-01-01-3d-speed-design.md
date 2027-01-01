# What the 3D view costs, and where that goes

- **Date:** 1 January 2027
- **The view:** [2026-12-31-3d-view-design.md](2026-12-31-3d-view-design.md). Its gate, 95 % of the frames within 12 ms of work, is what the work above all else is measured by; how large a frame is goes by what the screen gets (§ 5).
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
2. **The chip shows the frame itself,** left for later as issue #144. A trial of its own, a picture of 1536x960 with four samples that takes the chip 4 ms, and 3 ms of other work, cost the thread 8.9 ms by way of memory and SDL, and 3.5 ms where wgpu showed it, with the same delay: the wait and the way through memory are both gone. But SDL's renderer cannot draw into such a window. Everything the game draws by it, from the picture from above, the menus and the films to the notes and the status bar, would need a second way by wgpu, and the first one would have to stay for computers without Vulkan, Direct3D 12 or Metal. And SDL's window is none that Rust lets another thread share, so the surface on it takes `unsafe`, which these crates forbid.

## 5. How large a frame is

A race's frames have 640, 800, 960 or 1200 rows (`pace.rs`), and the game finds out from race to race how many. Until now it went by the work: more than 15 of 300 frames over 12 ms were too much, at most 15 over 7 ms were easy. So a laptop that could show 1200 rows in time stayed at 800 or 960.

**What the player sees** is a refresh of the screen without a new frame. For this the compositor was watched from outside, each of its refreshes beside each frame of the game, in towns, the Arena, storms and fights, with all three cameras, 78 races or parts of them of 340 to 1180 frames:

| what the game can know | how well it goes with that |
|---|---|
| work over 12 ms | hardly (correlation 0.7). It said "smaller" in 45 of the 78, and in 42 of these at most one refresh in a hundred was missed, in 26 none |
| frames that come more than 17.5 ms after the last | well (0.97 to 0.99), but they are 2 to 5 of 100 where the screen missed none |
| how far the frames fall behind the screen, added up | 0.997; of 300 frames it is wrong by 0.2. Whether it is more than one in a hundred: right in all 78 |

The last is the rule, as it is as short as the others. SDL hands a frame over once the screen has taken the one before, so each has nearly a refresh to spare: one of 20 ms is in time if the next takes 13.

The sum was worked out afterwards from the recorded frames. Its 0.8 was chosen on a part of them, and only 3 of the 78 missed more than one in a hundred, so there is more to show that it does not come down for nothing than that it always does when it should.

**The rule:**

- **Too late:** what each frame takes longer than a refresh adds up, what it takes less is taken off again, and at 0.8 of a refresh one frame was too late and it begins anew. A frame may take 0.4 % longer than a refresh, for a screen may tell its rate a little wrong.
- **A size smaller** for the next race if more than one frame in a hundred was too late.
- **A size larger** if at most one in a hundred would have been with that size: the same sum, where the wait for the chip and the way back take as much longer as there are more pixels. The chip runs faster when it has more to do, so this is rather too careful.
- **No to and fro:** after a size that was too much, three easy races in a row are wanted for a larger one, and after the next such nine, until the game ends. So where days and storms take turns, at most one race in ten is at a size too large.
- **Within a race** the size never changes. Less than 300 frames say nothing, nor do a pause or a frame that is saved as a picture. After 3600 frames the older ones count half.
- **What the window waits** counts as the player sees it, the driver's own work in a present too: 15 ms of work and 18 of present are 30 frames a second, and too late. Only a wait of 50 ms or more is left out. SDL gives up then where nobody sees the window: on another workspace 99 frames waited 50.3 to 50.9 ms. In a window that is seen no present of 53,610 frames took more than 28 ms.
- **1200 rows** only where the window has as many, which in fullscreen are the screen's own. On an enlarged desktop under Wayland it has them all (#158). At 2560x1600 and 1.6 times that costs the chip 0.3 to 0.4 million cycles more for a frame in 3D, 0.7 to 0.9 ms at 430 MHz, and 0.14 million from above. On a Mac, and as an X11 window on an enlarged desktop, it has the desktop's units, often fewer than 1200, and so there are 960 at the most.
- **Faster screens:** a frame may stay for as many whole refreshes as go into a sixtieth of a second. On 120 and 144 Hz these are two, so 60 and 72 frames a second will do; on 75 Hz each refresh has to have its frame.
- **Without vsync** the game keeps the screen's beat by itself, and the same sum holds. At 1200 rows in a fight in Suburbia's storm it counted none of 412 frames as too late, at 960 rows there alone none of 771. The screen missed 7 and 19 refreshes, of which 7 and 15 because it had 61 a second and the game makes 60. The game's sleeps end 0.05 ms late at the median and at most 1.7 ms in 99 of 100. Where very many frames are late the sum counts too few, at worst half of what the screen missed; that never changed what it said.

**What it gives,** on the laptop, plugged in, with its power-saving profile, 69 to 92 °C and other work beside it, at 2560x1600 and 60 Hz. Three cameras together, the sizes in turns within each race:

| | rows | work, median and 95 %, ms | later than 17.5 ms | refreshes without a new frame | key to picture, ms |
|---|---|---|---|---|---|
| a fight in Suburbia's storm | 640 | 7.5, 11.2 | 2.6 % | 1 of 1943 | 39.1 |
| | 800 | 8.9, 14.8 | 4.1 % | 2 of 1986 | 37.8 |
| | 960 | 9.7, 15.3 | 4.8 % | 6 of 1985 | 38.3 |
| | 1200 | 11.1, 14.9 | 3.3 % | 3 of 1566 | 38.4 |
| Suburbia, storm, alone | 640 | 6.4, 8.9 | 2.1 % | 0 of 1939 | 38.3 |
| | 800 | 7.5, 9.8 | 2.1 % | 0 of 1988 | 39.3 |
| | 960 | 8.7, 11.4 | 2.5 % | 0 of 1991 | 38.2 |
| | 1200 | 10.9, 14.6 | 3.1 % | 1 of 1607 | 39.4 |
| the third circuit, between rocks, day, alone | 640 | 5.4, 7.2 | 1.9 % | 0 of 1975 | 39.1 |
| | 800 | 7.1, 9.2 | 2.3 % | 0 of 1989 | 38.6 |
| | 960 | 7.7, 10.6 | 2.1 % | 1 of 1986 | 39.0 |
| | 1200 | 10.0, 13.1 | 2.9 % | 1 of 1598 | 39.8 |
| Downtown, day, alone | 640 | 6.1, 9.7 | 3.2 % | 1 of 1796 | 38.4 |
| | 800 | 7.8, 11.1 | 2.7 % | 3 of 1976 | 38.5 |
| | 960 | 9.6, 12.7 | 2.3 % | 1 of 1971 | 38.9 |
| | 1200 | 12.2, 16.0 | 4.2 % | 3 of 1615 | 38.1 |
| the Arena, storm, alone | 640 | 6.4, 9.1 | 2.9 % | 2 of 1839 | 38.6 |
| | 800 | 7.8, 11.2 | 2.6 % | 0 of 1991 | 38.3 |
| | 960 | 9.0, 12.9 | 3.0 % | 0 of 1982 | 39.5 |
| | 1200 | 9.8, 13.3 | 2.7 % | 0 of 1584 | 39.3 |

So 1200 rows are in time there for most of the while, and no key is slower. Not always: in other runs, when the laptop gave the game less, 1200 rows missed 1 to 4 % of the refreshes in that storm and up to 0.9 % by day, and 960 up to 0.9 %.

**What it chose** in eight races in a row, each a start of its own from what the last had left: by day 800, 960, 1200; then three fights in the storm: 1200 (0.95 % of the refreshes missed), 960 (0.4 %), 960 (0.9 %); then by day 960 and 1200 again (none, 0.1 %). With 16 threads of another program at work for half of a race, 960 rows stayed in time; 1200 missed 5 % and were 960 in the next. In six Quick Races by day with three opponents, driven by keys, it went from 640 to 800 to 960, from 960 to 1200 where it stayed, and once it stayed at 960 for both races.

**The worst a player meets** is one race at a size too large: after easy ones by day a fight in a storm, where 1 to 4 of 100 refreshes, up to two or three a second, had no new frame. The next race is a size smaller, and a larger one comes only after three easy races in a row, later nine. That count is not kept in the file, where an older version would warn of a word it does not know: so it may happen once after each start, and after that in one race of ten at most. Where 960 rows are too much as well, the race after it is another such one; on the laptop they never were. If another program takes the computer for a moment, nothing changes as long as it spoils less than one frame in a hundred of the race; more, and the next races are a size smaller than they might be, until three were easy.

**Would the smaller size have helped?** One could fear that a busy processor makes frames late at every size, and that a smaller picture is then coarser for nothing. In nine recorded pieces of races with more than one late frame in a hundred, under a load of 6 to 18, the next smaller size would have had a third to nine tenths fewer by the same sum. None was late whatever the size, so the rule does not ask.

**At very low clocks,** with the chip at 100 MHz and the processor held down too, Oasis by day in Tilted took 25, 30, 37 and 50 ms a frame at 640, 800, 960 and 1200 rows, measured beside another program that took a core. 640 rows are right there and still not smooth. Once the clocks were better, an easy race went from 800 to 960 again.

**How much sharper it is:** one moment held, the same at each size, on the screen of 2560x1600, as the mean step of brightness from one pixel to the next:

| rows | storm, Chase | rocks by day, Chase | Downtown by day, Tilted |
|---|---|---|---|
| 640 | 1.25 | 1.08 | 0.81 |
| 800 | 1.31 | 1.28 | 0.87 |
| 960 | 1.55 | 1.59 | 1.01 |
| 1200 | 1.69 | 1.91 | 1.15 |

One sees it in the stones and the grain of the road, in the rain and along slanting edges; cars and houses close by look much the same from 960 up.

**Not measured:** several races without vsync on a laptop at its usual clocks, the laptop on its battery, and a real screen of 120 or 144 Hz; those were the compositor's own, without a screen.
