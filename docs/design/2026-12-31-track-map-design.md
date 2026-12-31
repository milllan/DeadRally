# The map of the circuit: design

- **Date:** 2026-12-31
- **Status:** built for issue #90; the aim is the owner's, the decisions of section 3 were taken while building it.
- **Since then:** it has [a row in "HD Picture"](2026-12-31-easy-to-find-design.md) as well.
- **Scope:** beyond the original, a part of the [HD races](2026-12-26-hd-races-design.md): a small map of the circuit with the cars on it. Only in HD games, never as the Windows version.

## 1. Goal

The panel says who is 1st to 4th, but not where they are. Whether to spend the turbo, wait with a mine or turn round for a pick-up depends on that, and on the larger circuits a player often drives alone.

## 2. What it is

1. **The map** stands at the bottom right of the track's view: the course as a thin white line in its true shape, turned round where the circuit is, with a stroke across it at the finish line. It is see-through, with a soft dark edge and no box.
2. **The cars** are dots in their own colours, black round them. The player's is larger, ringed in white and over the others. A wreck is a cross. A practice's ghost has a dot in its ice blue while it shows.
3. **In every race:** the campaign, the Quick Race, the practice and the Arena, from the intro to the race's end. The pause's box flies in over it, and the help hides it.
4. **On and off:** on by default in the real game. M turns it in a race, and is on the list of keys there; `map` in `config.toml` keeps it.
5. **Only drawn.** The race, its `rand()` and its sound are the same, and so are the original's picture and the rest of the HD one.

## 3. Decisions taken while building

1. **The course comes from the game's own data:** the opponents' guide (`-LR1.BPK`), which the [smart opponents](2026-12-30-smart-opponents-design.md) already follow round the middle of the road (`race/smart/line.rs`, `road`). It leads round on all 18 circuits and in the Arena; a test holds that. The laps' zones are areas, not a line, but they give the finish line: it is where the course enters the last zone, as the race counts its laps.
2. **The bottom right.** The panel and the small board (TAB) are on the left, the lap times and medals in the middle of the top, and the start's lights and the chequered flag slide in at the top right, as large as the map. At the bottom there is only the list of keys, and the map stands above it, also when that is hidden: so it never moves.
3. **How large and how strong:** compared on twelve circuits, dark and bright, at 2560x1600. A course of up to 288x224 of the HD picture's pixels took much more of the track and told nothing more; 224x176 at the most (373x352 on that screen) still shows the order of four cars in a pack. The scale is as large as the course fits in there. A line that hides half of what is under it was lost on bright ground, and a dark box behind the map hid a whole piece of the track; so the line hides four fifths, and its dark edge does the box's work.
4. **M, and not in "HD Picture".** That page is full at eight rows. M is free: the original does nothing with it in a race. The race reads it itself, as T, and not the frontend, as F7, since a letter can be one of the player's controls, or part of a name. Then it stays that, and the list does not show it.
5. **It is painted into the race's picture,** over the track and what is on it, in the race's palette. So it fades, tilts and wavers with the picture, and the dots move between the ticks as the cars do. It stands still when the view is jolted.
6. **What it costs:** the course is drawn once as the race loads; a frame lays its line and four dots over the picture. That takes about 0.13 ms of the 16.7 a frame has at 60 Hz: 0.08 to paint and 0.05 to turn into colours (`bench --hz 60` with and without `--map`, the medians of 12 runs each on the server).

## 4. Tests

- **The truth of it:** the course's shape, each car's colour at its place, the track untouched between them; the wreck's cross.
- **The same race** with and without it at every tick, with its sound and files; both pictures the same but for the corner; the original's the same.
- **M** turns it once a press, in the next race too, and drives the car of a player who has put it on a control.
- **Every circuit and the Arena** has a map.
- **The setting:** its key in the file, on until it is turned off, and its place on the list.
- **By eye** at 2560x1600: twelve circuits, the start, a wreck, the practice with its ghost, the Arena, and the real game.
