# Practice: design

- **Date:** 2026-12-28
- **Status:** built for issue #21; the plan is the owner's, the decisions of section 3 were taken while building it.
- **Scope:** beyond the original, after the [HD menus](2026-12-28-hd-menus-design.md): any circuit alone, lap after lap, with a quick retry and the gap to the best lap. Only with `-hd`.

## 1. Goal

A player can practise a circuit without a race of the campaign: see at each lap's end how it compares with their best, and start again at once. The campaign knows nothing of it.

## 2. The owner's decisions

1. **The way in.** A row "Practice" in the Start Racing menu, only with a game on and HD races, so that without them the menu and its pinned runs stay the original's. It leads to a page for each circuit and the Arena, as the [personal best's](2026-10-13-personal-best-design.md): Left and Right, the snapshot, the player's times, and the best practice lap with the player's car. Enter drives, Escape goes back to the menu. All 18 circuits and the Arena are open.
2. **The race.** The player's own car with its upgrades, repaired, alone. No weapons, pick-ups or damage. The turbo is full at each start of a lap, since only pick-ups refill it in a race; so laps compare. Laps have no end. There is no welcome box, no last-lap or record call and no race-over box. Escape asks nothing and goes back to the page.
3. **The retry.** Backspace: the car is back on the grid at once with a fresh lap clock and a short start, and nothing is loaded or enlarged again. Skid marks stay. If one of the player's own controls is Backspace, that control wins. The pause and the help stay as they are.
4. **The gap.** As a lap ends, its time and the gap to the best before it, green or red, for the 210 ticks the original shows a lap's time; the first lap ever only its time. At the top middle of the track's view, never on the status bar. The lap from the standing start counts as in any race.
5. **The best** is the faster of the game's personal best and the best practice lap, on this circuit with this car. Practice laps are kept in a file of their own, never in the saved game, `dr.cfg`, the records or the personal best: an empty track is easier.
6. **Nothing else is touched:** money, damage, saves, records, the sign-up under way, headlines, `rand()`, what the last race left. The menus come back with their music where it was.

Not now: a ghost of the best lap, gaps within a lap.

## 3. Decisions taken while building

1. **The same race.** A practice is a `Race` with one car and the places of the pick-ups left out (`crates/core/src/race/practice.rs`), not a mode of its own: the driving, the walls, the pedestrians, the pause, the help and the race's keys are the race's code, and so are both pictures of it.
2. **Its own random numbers.** The race runs on a copy of `rand()` taken as it starts, thrown away with it. The race's switches (Tab, F2 to F5) start as the last race left them, are kept from one practice to the next, and never go back to the campaign.
3. **The retry puts back what the race had on the grid:** the car, the people on the track and the clocks, which are copied as the race loads. The track keeps its picture, with the skid marks, in both sizes. The countdown goes on at its second light, so the race's own lights and sounds give the start 60 ticks, 0.84 seconds, later. Held down, Backspace counts once. It works in the intro too, which it ends.
4. **People on the track** are there as in a race, and a car that runs one over is slowed as in a race, but not damaged. A retry brings them back, so that every start is the same.
5. **The gap is taken from the times as they show,** to the hundredth, so that the lap's time and the best before it differ by just the gap. No gap shows as "0.00" in white.
6. **Both pictures.** The gap is drawn into the original's picture and into the HD one, by the same rule of where it goes. In the original's it is lettered in its small font and its big digits, whose missing signs are drawn in their style; in the HD one in DeadRally's letters for them ([HD races](2026-12-26-hd-races-design.md)). Both have a dark line round each letter, wider in the HD one, so that they read on a white roof as on dark rock. Green and red are the turbo bar's, which every track has. It is no part of the status bar: it is centred between the bar, wherever it is, and the view's right side.
7. **The status bar** shows the lap without "of", nothing in the place's box, and an empty panel where the other drivers' boards are. Past 99 the count of laps stays.
8. **The page** has the player's car and its best practice lap in two boxes beside the snapshot, and opens on the circuit practised last.
9. **Leaving is fast:** no view tilting away, and the page comes in in 25 ticks. The way in keeps the race's intro and its whole countdown, while the track's HD picture is still being made.
10. **The file** is `practice.dat` beside `dr.cfg`: a tag and 19 times 6 laps in hundredths, for all games together. It is written whole beside its place and then renamed, as saved games are, when a lap is kept. One that is broken counts as empty, with a warning at the start; none at all is how every player begins, and is not worth one. It is read only when races are HD.
11. **As the Windows version** there is no practice, as there is no personal best.

## 4. Costs

- **Backspace** takes 0.6 ms of the tick it is seen in (a tick has 14), since nothing is loaded. The car shows on the grid with that tick and may drive 60 ticks after the key: 0.84 seconds.
- **A race of the campaign** costs what it did: ticks, frames and colours are within the spread from run to run of the build before.

## 5. Tests

- **The campaign:** before and after a practice with laps, a retry and the race's switches turned, everything of the game under way and `dr.cfg` are the same, `rand()` included, and nothing is saved.
- **The race:** alone, no damage, full turbo with each lap, no end, no call but the start's; the pause and the help still work.
- **The retry:** the car and the clocks are as at the start until the cars may drive, and with the same keys the car is then as fast at each tick (the wheels' spin turns it by chance); how long it takes; not with Backspace as a control.
- **The gap:** its sign, its colour, how long it shows, both pictures, never over the status bar, with the bar away.
- **The menu:** the row only with HD and a game on; the other rows still do what they did.
- **The file:** read back as written; broken or missing it is empty.
- **By eye:** the row, the page, the bar and the gap on light and dark circuits.
