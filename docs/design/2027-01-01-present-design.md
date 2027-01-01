# The chip shows the game by itself: the plan

- **Date:** 1 January 2027
- **Status:** a plan, for others to read before the rest is built, and a proof behind `--chip-shows`, which is off. Issue #144.
- **Why:** a frame in 3D is drawn on the graphics chip, read back into memory and given to SDL, which sends it to the chip again. The game's thread waits for all of that ([speed](2027-01-01-3d-speed-design.md), § 4).

## 1. The ways, and the one to take

| | What speaks for it | What speaks against it |
|---|---|---|
| **a.** The chip shows everything, or SDL does, chosen once at the start | Nothing ever changes hands while one plays | Menus, films and notes need a second way. It is small: they are all pictures laid over each other |
| **b.** The chip shows the 3D races only, SDL all else, in one window | Menus stay as they are | **It hangs on the owner's own desktop.** In Hyprland 0.57 the first hand-over goes well, and after the second SDL's renderer never shows a frame again, two times of two. In sway and on X11 (Xwayland) twelve in a row went well, each with a gap of 35 to 52 ms and none black. SDL keeps its own surface on the window all the while. On Wayland a window may have only one owner of its timing, and a second one ends the program where both ask for that |
| **c.** SDL and the chip share a frame | No second way at all | Another way for each system (dma-buf, shared handles, IOSurface), each with `unsafe` on both sides. Neither SDL's renderer nor wgpu offers it |

**Taken: a,** with the choice made so that nobody gets it who has no use for it:

- **SDL shows the game,** as today, for whoever has never had the 3D view on. Not a line of that way changes what it shows.
- **The chip shows it** from the next start on, once the 3D view has been on and has worked. The first V still goes by way of memory.
- **`chip_shows = false`** in `config.toml` turns that off for good, and `true` has it from the first start.

## 2. How it is made

1. **One seam** (`crates/deadrally/src/stage.rs`): a picture is made, filled, laid on a part of the screen with so much light, and all is shown. The app's loop, the notes and the 3D view know only that. Behind it are the two ways: the calls to SDL that were there before, and `crates/view3d/src/screen.rs`.
2. **The 3D frame stays on the chip.** Its samples are brought together into a picture there, which is laid like any other. Only a frame that is saved with Insert comes back too.
3. **The same bytes.** The chip mixes colours as SDL does, by their bytes and not by their light.
4. **No `unsafe` of ours.** wgpu's own safe `create_surface` wants a window that other threads may hold, and SDL's may not be. `send_wrapper`, a small library known for just that, holds it: any other thread that touched it would end the program, and none does. The surface owns a share of the window, so the window lives as long.
5. **A thread waits for the window** (`panes.rs`), and the game for 50 ms at most, as SDL does. This is for a fault that was seen: in sway, with the window on another workspace, the driver kept the game's thread for the whole three seconds until the window was back. Compositors without the `fifo-v1` protocol do that; Hyprland has it.

## 3. What can go wrong

| What | What happens | Tried |
|---|---|---|
| No chip, or none for this window | SDL from the start, as today; the 3D view looks for a chip by itself | the code's way only |
| Another size, fullscreen on and off, another screen | The next frame has the window's new size | Alt+Enter, both ways |
| Hidden or minimised | The race's ticks and the sound go on, nothing is drawn | sway and X11; not Windows, not macOS |
| The chip or the surface is lost, or the driver fails | SDL takes over until the game ends. The race goes on from above, with today's note, and the next race tries 3D by way of memory. SDL has to close the window and open it again: 50 to 115 ms, and it is seen | a fault made on purpose, in a race |
| The laptop sleeps | One of the two above | **not yet:** by the owner's hand |
| Without vsync | The newest picture is shown, at the game's own beat | yes |
| Insert | The picture is that of the screen | yes |
| F1's fade | The frame's light goes as before | in the test |
| `hunt3d` | Looks at SDL's way, as before. The chip can show into a picture that is read, which the test uses already | the option for it is missing |

NUMBERS

## 5. What it costs

- **Lines:** LINES
- **Libraries:** `send_wrapper`, and `raw-window-handle`, which wgpu has already.
- **Two ways to keep alike.** `crates/deadrally/tests/ways.rs` draws the same moments by both and compares them.

## 6. What is missing

1. **The choice at the start:** the key in `config.toml`, kept once the 3D view has worked; README and CHANGELOG. Some 60 lines.
2. **The size of the frames.** `pace.rs` goes by the thread's work, in which the chip's time no longer is, so for now the size stays as it was kept. The chip can tell its own time (timestamps, which the measurement above already uses); thread and chip together take the place of today's work, and the rule stays. Then 1200 and 1600 rows join the sizes, up to the screen's own. Some 120 lines.
3. **`hunt3d` by the chip's way,** and all its drives once. Some 30 lines.
4. **Windows and macOS:** it is built for both and nobody has run it there. Until somebody has, they stay with SDL unless `chip_shows = true`.
5. **By the owner's hand:** the laptop put to sleep in a race, another screen plugged in, an evening's play.

## 7. Questions for whoever reads this

1. Is "from the next start on" right, or should the chip show everything from the start for all who have one? That would spare the first evening the slower way, and put everybody on a way that few have tried.
2. A driver that crashes outright at the start would do so every time. Is the key in `config.toml` enough against that, which nobody has seen yet?
3. After a failure the rest of that run goes by way of memory. Is that enough, or should a new surface be tried first?
