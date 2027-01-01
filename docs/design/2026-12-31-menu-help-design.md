# What the menus say, and the page "Game": design

- **Date:** 2026-12-31
- **Status:** built for issue #81; the aim is the owner's, the decisions of section 2 were taken while building it.
- **Since then:** "HD Picture" has nine rows, and "Changing Sky" has become ["Sky"](2026-12-31-easy-to-find-design.md).
- **Scope:** beyond the original, in HD games, after [the page for the HD picture](2026-12-30-hd-settings-design.md): the menus explain what DeadRally added to them, and no setting a player may want to change is in the file alone.

## 1. Goal

A player who does not know what "Look Ahead" is reads it where they choose it. Who does not want the autosave or the pause turns it off without a text editor.

## 2. Decisions

1. **The place** is the original's own word on the keys, the last line of the bottom panel, in its letters and from its first column. No sentence is longer than that word, which a test measures on the screen. The panel's other lines, the news too, stay.
2. **Which rows:** "Practice" and "Opponents" in Start Racing, "HD Picture" and "Game" in Configure, and the settings on both pages. All others, "Previous Menu" too, keep the original's word. So do the slots with "Autosave", which say what they are; but the main menu's "Quick Race" has a sentence ([its design](2026-12-31-quick-race-design.md)), and "Continue" says how its game stands ([its design](2026-12-31-today-design.md)). The shop, the market and the screens round a race are left alone: their news and prompts are there.
3. **What it says** is true for the value now, and changes with it. It names the key a race has for the same: F6, F7, F8, F10 and T, but not T when that is one of the player's controls.
4. **HD games only.** Without HD, with `-nogl` and as the Windows version the panel is not touched. "Opponents", which is there without HD too, is explained in HD alone.
5. **Stateless** (`menu/foot.rs`): each place that draws a menu writes the panel for the row chosen there, and nothing remembers what stood there before. So no sentence can be left over on another menu. Only "Continue" leads from a menu straight to the shop, which writes nothing there: it puts the original's word back itself.
6. **Configure has eight rows.** It ends where it did and begins a row higher, as the HD page had done for its own eighth. The popups over it stay where they are, and cover the rows as before, one further on. A row within "HD Picture" would have hidden the game's settings behind a name that does not fit them. There is no room for a ninth.
7. **The page** (`menu/game_page.rs`) has the names a player knows things by, and goes from what comes in each round to what counts only at the next start:

    | Row | In `config.toml` | Counts |
    |---|---|---|
    | Skip Waits | `quick_screens` | at once |
    | Autosave | `autosave` | at once |
    | Stereo | `stereo` | at once |
    | Pause When Away | `pause_unfocused` | at once |
    | Quick Start | `quick_start` | from the next start, and its sentence says so |

    It is shorter than Configure and lies over it, as Define Keyboard does.
8. **No copy of a setting.** The page shows what the game itself looks at: the sound's stereo, which T turns, the automatic save's own switch. So T and the page cannot disagree. Only the pause and the quick start are the host's; the menu holds those, and the host asks (`Game::game_settings`).
9. **The autosave turned off** also takes away "Continue" and the slots' ninth row at once, as a start without it does. The file stays, and turned on again they are back. For that the host reads the file at the start also when it is off.
10. **The note "STEREO ON"** at the bottom right shows for T in a race and not for the page, whose row says it.
11. **Kept** by the same keeper as the HD picture: half a second after the last change, only what has changed, the rest of the file as it is.
12. **Left in the file:** `wide`, `window`, `smooth`, `nogl` and `vsync`, for the reasons in the HD page's design (3.2), and `hd`, without which there is no page.

## 3. Tests

- **The sentences** on the game's own data: each row with each of its values says something of its own, within the place of the original's word; and that word is back on the original's rows.
- **Which rows** have one, in every menu, with HD and without; Configure without HD and as the Windows version is the original's, its word at the foot too.
- **The page:** each row both ways with its sounds; the stereo changed from outside; the autosave off saves nothing, leaves nothing of its rows on the screen, and comes back.
- **The sharp page** beside the same in the original's letters.
- **By eye** in the real window at 2560x1600.
