# The automatic save: design

- **Date:** 2026-12-30
- **Status:** built for issue #51; the aim is the owner's, the decisions of section 3 were taken while building it.
- **Scope:** beyond the original, after [saved games](2026-10-06-m3b-saves-shop-design.md) and the [personal best](2026-10-13-personal-best-design.md): the game saves itself after each race, into a slot of its own.

## 1. Goal

Whoever forgets to save, or whose game stops on a fault, loses at most the race under way. Saving is not felt: no pause, no question, no sound.

## 2. The owner's decisions

1. **After each race of a game,** also one the player did not enter, abandoned or was wrecked in, once its money and points are settled.
2. **A slot of its own,** never one of the player's or the quicksave. One automatic save, the last.
3. **Loaded from "Load Game"** as the others, by a row that says what it is. It cannot be saved into.
4. **Off as the Windows version,** so that the runs checked against the original stay as they are.

## 3. Decisions taken while building

1. **When:** the first wait of the shop's loop after a race's results. It is the first moment at which the game's F2 works, and the first at which a file is good:
   - the race's books settle the money and draw the news as the race ends, but each race's points are added page by page in the results, and the standings are sorted after the last;
   - the shop's popups after them pay the sponsors, settle the drug run and the hit and take the loan due. A saved game has no room for one still to come, so a file from before them would lose it, and one from between them would hold the money of some.

   Every way out of the results comes there: with or without weapons (the market fades out first), after the Adversary's animation, after no race and after Escape on the Adversary's screen. Nothing has been bought yet. *Cost if wrong:* a player who closes the window on the results' pages has the save from the race before.
2. **A game that is over is not saved:** a won Arena never comes back to the shop, and the end of the road, the popup that ends the game, is looked at before saving. The last automatic save stays, as the player's own do, until another game's race.
3. **The file** is `DR.SG8`, beside the eight. It is a saved game named "Autosave", then the personal best, as DeadRally saves any game, and at its end `DRAS` and 15 bytes: what a saved game leaves out and the game that goes on has.
   - They are the sponsors' wins in a row, the hitman's chance, the circuits offered last, the sign-up's border, the market's stock, whether the player led already (else the Adversary's animation plays again), and which of a new game's hints are still to come.
   - So the game loaded is the one that went on. Games saved by hand stay as they were, and lose these as the original's do.
   - Not kept, as with any saved game: `rand()`, the news in the bottom panel, and the race's switches (TAB, F2 to F5).
4. **The key** the file is encrypted with is the one a save by hand would draw next, but `rand()` stays where it is, so the game's drivers and races are the same with and without the automatic save.
5. **Written as the others:** beside its place and then renamed, 4 KB at once. The host may run several ticks before it writes, so the games to write wait in a line: F2 held as the shop comes back saves right after it, and neither is lost.
6. **The row** is the ninth, "Autosave" and the driver's name, cut where the box ends. Nine rows of the original's 28 lines would reach over the part of the screen that the menus and the shop restore, so the menu with it has rows of 27 and starts 18 lines higher. Without an automatic save, and in "Save Game", the menu is the original's.
7. **A damaged file is as good as none:** it has no row. Cut short, it lacks its end; else the player's record must hold numbers a game can have, as for the other slots. It is read only from DeadRally's own folder.
8. **`autosave = false`** in `config.toml` turns it off: nothing is saved and there is no row. A file already there is left alone. There is no option on the command line, since it is not something to change from start to start.
9. **`deadrally-headless`** does not save by itself. `render --deadrally --save 8:FILE` shows the menu with an automatic save.

## 4. Tests

- **The same game** with it and without, tick by tick, through a race won that makes the player the leader, one abandoned, one that ends in a wreck, and a round without a race: the picture, the sound, the campaign with `rand()`, `dr.cfg`; one save, and none as the Windows version.
- **Loaded:** the campaign is the one that went on, field by field but for those of 3.3; and the file holds what F2 saves at that moment.
- **The row:** with and without HD; nothing of it left on the menu or the shop after it; not in "Save Game"; none for a damaged file.
- **The files:** the automatic save never from or into the game folder, nothing half-written left; `autosave` in `config.toml`.
- **By eye:** the row with a short name and the widest.
