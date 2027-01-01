# The chip shows the game by itself: the plan

- **Date:** 1 January 2027
- **Status:** a plan for others to read before the rest is built, and a proof behind `--chip-shows`, which is off. Issue #144.
- **Why:** a frame in 3D is drawn on the graphics chip, read back into memory and given to SDL, which sends it to the chip again. The game's thread waits for all of that ([speed](2027-01-01-3d-speed-design.md), § 4).

## 1. The ways, and the one to take

- **a. The chip shows everything, or SDL does, chosen once at the start.** Nothing changes hands while one plays. Menus, films and notes need a second way, but that is small: all of them are pictures laid over each other.
- **b. The chip shows 3D races only, SDL all else, in one window.** It hangs on the owner's own desktop: in Hyprland 0.57 SDL never shows a frame again once the window comes back to it, two times of two. In sway and on X11 (Xwayland) eleven hand-overs in a row went well, with gaps of up to 52 ms and none black. SDL keeps its own surface on the window all the while, and Wayland ends a program of which two parts ask to time the same window.
- **c. SDL and the chip share a frame.** That is another way for each system (dma-buf, shared handles, IOSurface), each with `unsafe` on both sides; neither SDL's renderer nor wgpu offers it. Not tried.

**Taken: a,** and nobody gets it who has no use for it:

- **SDL shows the game,** as today, for whoever has never had the 3D view on.
- **The chip shows it** from the next start on, once the 3D view has worked. The first V still goes by way of memory.
- **`chip_shows`** in `config.toml` says yes or no for good.

## 2. How it is made

1. **One seam** (`crates/deadrally/src/stage.rs`): a picture is made, filled, laid on a part of the screen with so much light, and all is shown. The loop, the notes and the 3D view know only that. Behind it are the calls to SDL that were there before, and `crates/view3d/src/screen.rs`.
2. **The 3D frame stays on the chip,** as one of those pictures. Only one that is saved with Insert comes back too. Colours are mixed by their bytes, as SDL does.
3. **No `unsafe` of ours.** wgpu's safe `create_surface` wants a window that other threads may hold, which SDL's is not. `send_wrapper`, a small library for just that, holds it, and would end the program if another thread touched it; none does. The surface owns a share of the window, so that lives as long.
4. **A thread waits for the window** (`panes.rs`), the game for 50 ms at most, as with SDL. That is for a fault that was seen: in sway, with the window on another workspace, the driver kept the game for all three seconds until it was back. Compositors without the `fifo-v1` protocol do that; Hyprland has it.

## 3. What can go wrong

| What | What happens | Tried |
|---|---|---|
| No chip, or none for this window | SDL from the start, as today | without a driver |
| Resized, fullscreen on and off, another screen | The next frame has the new size | Alt+Enter, other resolution and scale |
| Hidden, minimised | Ticks and sound go on, nothing is drawn | sway, X11 |
| Chip or surface lost, driver fails | SDL takes over until the game ends. The race goes on from above with today's note, the next one tries 3D by way of memory. SDL has to close the window and open it again, which is seen: 50 to 115 ms | a fault made in a race |
| The laptop sleeps | One of the two above | **no** |
| No vsync | The newest picture, at the game's own beat | yes |
| Insert; F1's fade | As before | yes |
| `hunt3d` | Looks at SDL's way, as before. The chip can show into a picture that is read, as the test has it | its option is missing |

## 4. The proof, measured

On the laptop (Iris Xe, 2560x1600, 60 Hz, much else running), in a session nobody sees (sway): `--bench3d=race`, four cars in a storm, Chase, with vsync. Two runs each, in turns, in ms; for the chip's own time their mean.

| Rows | By | Thread's work, median | 95 % | Later than 17.5 ms | Refreshes without a new frame | Key to picture, mean | Chip, median and 95 % |
|---|---|---|---|---|---|---|---|
| 800 | SDL | 9.9, 10.3 | 13.8, 14.3 | 2.9, 3.1 % | 3 of 2669 | 40.2, 40.4 | 5.4, 6.6 |
| | chip | **5.1, 5.2** | **8.7, 8.6** | 3.6, 2.7 % | 1 of 2654 | 40.7, 41.1 | 7.1, 9.0 |
| 960 | SDL | 10.7, 9.6 | 15.3, 13.1 | 4.7, 2.2 % | 1 of 2688 | 40.0, 40.6 | 5.8, 7.8 |
| | chip | **4.5, 4.6** | **6.7, 6.8** | 2.1, 2.2 % | 0 of 2680 | 40.5, 41.0 | 6.8, 9.4 |
| 1200 | SDL | 11.4, 10.9 | 15.6, 14.0 | 4.4, 2.4 % | 4 of 2690 | 40.5, 40.4 | 6.6, 8.9 |
| | chip | **5.3, 5.0** | **8.3, 7.4** | 4.2, 2.5 % | 4 of 2666 | 40.2, 40.9 | 8.2, 10.9 |

Refreshes and keys are those of the compositor's screen, looked at from outside; 60 keys a run, at any moment.

- **Won:** the thread works half as long, and hardly longer for a larger frame. The keys are as quick as before.
- **Not won:** fewer late frames. On that screen today's way was in time too, even at 1200 rows.
- **The chip** has 1 to 2 ms more to do: it also makes the frame as large as the screen, which OpenGL does for SDL, uncounted here. So a frame is finished only a little sooner.
- **From above** SDL's way takes what it took (6.0 and 6.5 ms, on master 6.5 and 6.8). The chip's takes 8.3 to 8.5, as the picture is copied twice.
- **The same pictures** at 2560x1600, on Intel and AMD: films, two circuits, a note and F1's fade. No colour is off by more than 1 of 255 but in one column of pixels: in 3D at the status bar's edge, by up to 11, and on AMD one in the middle of unsmoothed pictures.

## 5. What it costs

Some 830 new lines and 175 more in what was there, a test of 250 that compares both ways (`crates/deadrally/tests/ways.rs`), and `send_wrapper`. And two ways to keep alike.

## 6. What is missing

1. **The choice at the start,** with its key, README and CHANGELOG: some 60 lines.
2. **The size of the frames.** `pace.rs` goes by the thread's work, which no longer has the chip's time in it, so by the chip's way the size never changes. The chip tells its time itself, as it did for § 4; both together take the place of today's work. Then 1200 and 1600 rows join the sizes, up to the screen's own. Some 120 lines.
3. **The picture from above** written where the chip reads it, without the second copy: some 60 lines.
4. **`hunt3d` by the chip's way,** all its drives once: some 30 lines.
5. **Windows and macOS:** nobody has run it there. Until somebody has, they stay with SDL unless `config.toml` says yes.
6. **By the owner's hand:** the laptop asleep in a race, another screen plugged in, an evening's play on Hyprland.

## 7. Questions for whoever reads this

1. Is it worth it? Today's way breaks the rule of 12 ms of work already at 800 rows, and yet was in time at 1200. A kinder rule would give the size without all this, but not the room for a slower moment.
2. Is "from the next start on" right, or should all who have a chip get it at once?
3. A driver that crashes at the start would do so every time. Nobody has seen one. Is the key in `config.toml` enough?
4. After a failure that run goes on by way of memory. Or should a new surface be tried first?
