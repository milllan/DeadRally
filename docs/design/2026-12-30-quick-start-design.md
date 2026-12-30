# The quick start and the whole repair: design

- **Date:** 2026-12-30
- **Status:** built for issues #57 and #60; the aims are the owner's, the decisions of section 2 were taken while building it.
- **Scope:** beyond the original, after [the automatic save](2026-12-30-autosave-design.md): fewer keys between the start and the next race.

## 1. Goal

Two keys from the start to the shop: Escape, Enter. After a race, one key for the whole repair. The race, and the money it takes to go on, stay the same. As the Windows version nothing of this is there.

## 2. Decisions

1. **The row** "Continue" and the driver's name, cut where the highlight's box ends, stands above the main menu's others, which stay where they are on the screen. The menu then begins at line 96, where the shop puts the background back from. It has a table and texts of its own (`CONTINUE_MENU`), so the original's rows are not renumbered. It is there with an automatic save and without a game on, so also after "End Current Game" or the end of the road; then the highlight stays on "Start Racing".
2. **Enter there** loads as "Load Game" does, but without the "Game loaded" box.
3. **The licence** covers the original's main menu whole, but not a row above it, so the original's menu is drawn under it.
4. **Escape in the startup** (`Game::quick_start`): the intro is cut to black, as by any key; a logo or the title fades out from as bright as it is. Then the menu fades in. The title's sharp picture is not needed on that way, so nobody waits for it.
5. **An Escape too many** on the way is dropped as the menu has faded in: it would move the highlight to "Exit To OS".
6. **The host asks** for the quick start, as for the automatic save, and `quick_start = false` in `config.toml` says no. The row goes with `autosave`.
7. **R repairs all** by the steps Enter takes, one after the other, as long as the money is enough for the next. So money, damage and the car's worth come out the same. It sounds once. Short of the first step it says what Enter says.
8. **The text** has the key and the price on its last line, which the original leaves empty, in the words of "Press Esc for previous menu". The price is what the steps cost. Under ten points with weapons the original's box shows a little less than Enter takes ($126 for $129), because it rounds elsewhere; both stay as they are.
9. **The R of a cheat word** (DRAW, DROOL, DRIVE, DROP) repairs nothing: R right after D is not the repair's.
10. **Neither needs HD.** The repair has no option: a key that is not pressed changes nothing.

## 3. How long an Escape at the start takes

With HD, the menus' sharp pictures are made on four threads from before the window opens. On the player's laptop, with the threads 100 ms ahead of the first tick and Escape 14 ms after it, the menu was there after 0.66 s, which is its fade-in; with no head start at all, after 0.74 s. A picture that is not ready is waited for, never shown half made.

## 4. Tests

- **The row** beside a game without an automatic save on the same keys, through every screen the main menu leads to, plain and sharp; the shop it leads to beside the one from "Load Game".
- **Escape** at each kind of moment before the menu; other keys, and Escape without the quick start, frame by frame as before; the volumes.
- **R** beside Enter eleven times: damage, money and weapons in every mix, the whole record compared; the sound of one press.
