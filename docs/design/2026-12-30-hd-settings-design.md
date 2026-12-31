# The page for the HD picture: design

- **Date:** 2026-12-30
- **Status:** built for issue #49, and since #81 with [a second page and a line that explains the rows](2026-12-31-menu-help-design.md); the aim is the owner's, the decisions of section 3 were taken while building it.
- **Since then:** the map has a ninth row, and the sky one on the page "Game" ([#103](2026-12-31-easy-to-find-design.md)), so what 3.2 and 3.3 say against them no longer holds.
- **Scope:** beyond the original, after the [HD races](2026-12-26-hd-races-design.md) and [menus](2026-12-28-hd-menus-design.md): how HD races look is set in the game, on a page in Configure or with the keys, and kept for the next start.

## 1. Goal

A player finds what there is to choose without knowing the keys, sees what each is now, and never has to edit a file. What they had last is there at the next start.

## 2. The owner's decisions

1. **In HD games only.** Without HD, with `-nogl` and as the Windows version Configure is the original's to the pixel.
2. **In the menus' own style:** the original's frames, letters, cursor and sounds, sharp as the other menus.
3. **The keys go on working** everywhere, on the page too, which shows at once what they change.
4. **Kept in `config.toml`,** from the page and from F6, F7, F8 and F10. The original's picture (F9, F11) is for comparing and is not kept: a start is always HD.
5. **The command line's value** holds for that start and is not written, unless the player changes that very setting.
6. **The rest of the file** stays as it is: other keys, comments, order.

## 3. Decisions taken while building

1. **One place for the settings.** `HdPicture` holds them all, and the menu in the core has it. The keys set it from outside (`Game::set_hd_picture`), the page from inside, and the frontend asks for it after its ticks (`Game::hd_picture`). So the page, the list in a race, the race itself and the file cannot disagree.
2. **The rows** (`crates/core/src/menu/picture.rs`): slick look, status bar, look ahead, smooth motion, list of keys, since #61 the [lap times](2026-12-30-lap-times-design.md), and since #68 the shake of the view. The [sky](2026-12-31-sky-design.md) is in `HdPicture` too, but has no row: the page is full, and it is N that turns it in a race. Smooth motion and the lap times count from the next race on, and there is none under way in Configure. Left out:
    - *The whole screen (`wide`):* its key in the file also says how races without HD look, so setting it here would change those.
    - *The [map](2026-12-31-track-map-design.md):* there is no room for a ninth row (3), and M in a race sets it where it shows.
    - *The automatic save:* it is no part of the picture, and a player without HD has it too but would not find it here.
    - *Fullscreen:* Alt+Enter switches it, and the desktop can too, behind the page's back.
    - *Vsync:* what it does depends on the system's driver, and whether it causes the stutter of issue #13 is still open.
3. **Configure's row** is the last but one, "HD Picture", and the menu grows downwards by one row. The other rows and the popups over them stay where they are. The page ends where Configure does and, with its eighth row (#68), begins a row above it. It covers Configure whole but for the shadows of the corners, which no menu covers, so Configure is not drawn under it. A second page, or two settings in one row, would have hidden settings to save 28 lines there is room for. A ninth row there is not: the page would begin above what a submenu puts back of the background.
4. **Left goes back, Right and Enter go on,** round and round. F8 and F10 go round too.
5. **Written when it has settled,** half a second after the last change, or as the game ends, also on an error. A held arrow therefore writes once. If the computer itself stops within that half second, the change is lost.
6. **On the game's own thread.** Reading, changing and renaming the file took 0.3 to 1.2 ms in five writes during a race on the player's laptop, where a frame at 60 Hz has 16.7. There is no thread to wait for at the end.
7. **Only the value's own characters are replaced** (`crates/gamedata/src/config_file.rs`). `toml`, which reads the file already, says where each value begins and ends, so no new dependency is needed and a `#` in a path is no trouble. A key that is not there yet becomes a line at the end. In a file with tables that line goes to the top, since at the end it would belong to the last table.
8. **Written whole beside its place, then renamed,** as saved games are. A file that is a link to one kept elsewhere stays a link.
9. **A broken file** is left alone. The change holds for this start, with one warning on the terminal; the window about the broken file has already shown at the start.
10. **The folder chosen at the first start** (`data_path`) is written the same way now. Until now that lost the file's comments.

`rand()`, `dr.cfg` and the saved games know nothing of the page: it opens from Configure and goes back there, and only leaving Configure writes `dr.cfg`, as before.

## 4. Tests

- **Configure without HD and as the Windows version,** beside the original's, with the highlight on each row: the same pixels.
- **The page:** each row both ways, its sounds, a key of the host's while it shows, the campaign with `rand()` and `dr.cfg` untouched.
- **The file:** comments, order, spacing, unknown keys and both kinds of line ends stay; a missing file, one with tables, a broken one, a link.
- **When it is written:** not before it has settled, only what has changed, and as the game ends.
- **The sharp page** beside the same in the original's letters, on one tick in 37, with every row changed; Configure's own rows are compared as the Windows version.
- **By eye** in the real window at 2560x1600: every row changed, F7, F8 and F11 on the page, the game closed right after F10 and started again, F6 and F8 in a practice race, options on the command line, a broken file, and Configure without HD and with `-nogl`.
