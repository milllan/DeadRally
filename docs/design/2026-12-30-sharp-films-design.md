# Sharp films, and a key that saves a picture: design

- **Date:** 2026-12-30
- **Status:** built for issue #75; the decisions below were taken while building it.
- **Scope:** beyond the original, with `-hd`: the intro, the Adversary's animation and the end's are sharp, which the [HD menus](2026-12-28-hd-menus-design.md) left out (section 2, point 8), and Insert saves a picture.

## 1. The films

1. **What they are:** 320x120 frames, 1626 in the intro, 383 and 368 in the others, each with a palette of its own, one every 2 to 7 ticks. They were rendered and brought down to 240 colours without any dither. So there is no noise to enlarge, but the road's grain goes by and is another one in each frame.
2. **Four ways were looked at** at the size they have on a 2560x1600 screen, beside the original's:
   - *As the menus:* straight edges, but where a colour lies between two, the nearest of the frame's 240 is another hue: green and pink specks in the grain, at other places in each frame.
   - *As a race's track, in true colours:* the best edges, and no specks. But the grain's short streaks are taken for lines and drawn out like brush strokes, which wriggle.
   - *A cubic alone,* or what F12 does: a blur, and every slope keeps its steps.
   - *As the track, but more gently:* built. Only edges that stand out are followed as lines (`Manner::RENDERED`), all else is a plain cubic.
3. **Does it crawl?** Two measures over ten seconds of each film. The mean change of brightness from frame to frame is the original's: 3.70 for 3.69, 5.68 for 5.72 and 2.31 for 2.32. And one row of the picture, laid out over time, has edges that run straight.
4. **Four times the size,** 1280x800 as a race's picture; the menus' twice is as much for their 640x480. The letterbox's two bars are made in the same way, once at the start.
5. **True colours** go out beside the original's frame (`Frame::film`), whose pixels and palette stay in it. So a frontend sees that a frame has changed as before, and F11 and F9 have the original's at hand at every moment.
6. **When a frame is made:** while the one before it shows, its rows shared out over those ticks (`animation/sharp.rs`). What is not ready when it is due is made then, so each shows at the original's tick whatever happens, with its sound. The core starts no thread for it. The last frame, which never shows, is not made.
7. **What it costs:** on the player's laptop, busy with other programs, a tick of the intro with its sound and colours took 5.0 ms in the middle, 7.6 at p95 and 9.0 at p99, of 14. A run before it, minutes after the laptop's restart and as busy, had 5.6, 13.4 and 21.5, with 52 at worst: there a frame may show a tick late. Why it was so much slower was not found out. The frames that show for 2 ticks are mostly letters on black and take half as long as the others. `bench --hd --menus` measures it.

## 2. The picture's key

1. **Insert,** and for keyboards without it the key left of 1. Print is the desktop's on most systems, F1 to F12 are taken, and letters are typed into names. The original's controls know neither key, so nobody can drive with them and they skip no screen.
2. **What is saved** is the frame last shown, before the notes and the list are laid over it: the HD picture, or the original's when F11 shows that. Its shape is that on the screen. A race's and a film's pixels are higher than wide, so their 800 rows are stretched to 960, the menus' number: 1280x960, or as wide as the race is.
3. **Not in the way:** the loop only copies the frame's colours. A thread of its own brings them into shape and writes the PNG, and the game's end waits for it.
4. **The answer** comes when the file is written: "PICTURE SAVED", or "PICTURE NOT SAVED" with the reason on stderr. In a race it shows beside the list of keys, which does not tell it.
5. **On the list** as "INS PHOTO" where there is room at full size: on 16:10 and wider in a race, not on 4:3 nor in a practice.
6. **Its name** has the player's own date and time, which the standard library does not know: hence `jiff`, which brings the time zones for Windows along. A second picture in the same second gets a number.
7. **With `-hd` only,** as DeadRally's other keys for the picture.

## 3. Tests

- **The films:** each frame at the original's tick, F11's the original's to the pixel, and a frame the same whether made in parts or at once. With the game's data: the Adversary's animation from the results and back, and the end's, the same game and sound at every tick and the same colours in every square.
- **The key:** the shape of each kind of frame, three pictures in one second, a folder that cannot be made, and that no control can be on it.
