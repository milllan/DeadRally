# Practice: design

- **Date:** 2026-12-28
- **Status:** built for issue #21; the plan is the owner's, the decisions of section 3 were taken while building it. The ghost and the gaps within the lap (section 4) came with issue #50, any car, the way from the sign-up and the last laps (section 5) with issue #67, both 2026-12-30. The medals of issue #74 have a [note of their own](2026-12-30-medals-design.md).
- **Scope:** beyond the original, after the [HD menus](2026-12-28-hd-menus-design.md): any circuit alone, lap after lap, with a quick retry, a ghost of the best lap and the gap to it. Only with `-hd`.

## 1. Goal

A player can practise a circuit without a race of the campaign: see at each lap's end how it compares with their best, and start again at once. The campaign knows nothing of it.

## 2. The owner's decisions

1. **The way in.** A row "Practice" in the Start Racing menu, only with a game on and HD races, so that without them the menu and its pinned runs stay the original's. It leads to a page for each circuit and the Arena, as the [personal best's](2026-10-13-personal-best-design.md): Left and Right, the snapshot, the player's times, and the best practice lap with the player's car. Enter drives, Escape goes back to the menu. All 18 circuits and the Arena are open.
2. **The race.** The player's own car with its upgrades, repaired, alone. No weapons, pick-ups or damage. The turbo is full at each start of a lap, since only pick-ups refill it in a race; so laps compare. Laps have no end. There is no welcome box, no last-lap or record call and no race-over box. Escape asks nothing and goes back to the page.
3. **The retry.** Backspace: the car is back on the grid at once with a fresh lap clock and a short start, and nothing is loaded or enlarged again. Skid marks stay. If one of the player's own controls is Backspace, that control wins. The pause and the help stay as they are.
4. **The gap.** As a lap ends, its time and the gap to the best before it, green or red, for the 210 ticks the original shows a lap's time; the first lap ever only its time. At the top middle of the track's view, never on the status bar. The lap from the standing start counts as in any race.
5. **The best** is the faster of the game's personal best and the best practice lap, on this circuit with this car (since #50 only until there is a ghost, see 4.3). Practice laps are kept in a file of their own, never in the saved game, `dr.cfg`, the records or the personal best: an empty track is easier.
6. **Nothing else is touched:** money, damage, saves, records, the sign-up under way, headlines, `rand()`, what the last race left. The menus come back with their music where it was.

## 3. Decisions taken while building

1. **The same race.** A practice is a `Race` with one car and the places of the pick-ups left out (`crates/core/src/race/practice.rs`), not a mode of its own: the driving, the walls, the pedestrians, the pause, the help and the race's keys are the race's code, and so are both pictures of it.
2. **Its own random numbers.** The race runs on a copy of `rand()` taken as it starts, thrown away with it. The race's switches (Tab, F2 to F5) start as the last race left them, are kept from one practice to the next, and never go back to the campaign.
3. **The retry puts back what the race had on the grid:** the car, the people on the track and the clocks, which are copied as the race loads. The track keeps its picture, with the skid marks, in both sizes. The countdown goes on at its second light, so the race's own lights and sounds give the start 60 ticks, 0.84 seconds, later. Held down, Backspace counts once. It works in the intro too, which it ends.
4. **People on the track** are there as in a race, and a car that runs one over is slowed as in a race, but not damaged. A retry brings them back, so that every start is the same.
5. **The gap is taken from the times as they show,** to the hundredth, so that the lap's time and the best before it differ by just the gap. No gap shows as "0.00" in white.
6. **Both pictures.** The gap is drawn into the original's picture and into the HD one, by the same rule of where it goes. In the original's it is lettered in its small font and its big digits, whose missing signs are drawn in their style; in the HD one in DeadRally's letters for them ([HD races](2026-12-26-hd-races-design.md)). Both have a dark line round each letter, wider in the HD one, so that they read on a white roof as on dark rock. Green and red are the turbo bar's, which every track has. It is no part of the status bar: it is centred between the bar, wherever it is, and the view's right side.
7. **The status bar** shows the lap without "of", nothing in the place's box, and an empty panel where the other drivers' boards are. Past 99 the count of laps stays.
8. **The page** has the car and its practice laps beside the snapshot (see 5.5), and opens on the circuit practised last.
9. **Leaving is fast:** no view tilting away, and the page comes in in 25 ticks. The way in keeps the race's intro and its whole countdown, while the track's HD picture is still being made.
10. **The file** is `practice.dat` beside `dr.cfg`: a tag and 19 times 6 laps in hundredths, for all games together (and since #50 their drives, see 4.5, and since #67 the borrowed cars', see 5.2). It is written whole beside its place and then renamed, as saved games are, when a lap is kept. One that is broken counts as empty, with a warning at the start; none at all is how every player begins, and is not worth one. It is read only when races are HD.
11. **As the Windows version** there is no practice, as there is no personal best.

## 4. The ghost and the gaps within the lap (issue #50)

1. **One ghost, the best practice lap, by the lap's clock.** At each tick it is where that lap was when its clock showed the same (`crates/core/src/race/ghost.rs`), so the two cars are as far apart as the lap is behind or ahead. The clock stands in a pause, and so does the ghost; in the help the race's clock runs on, as the original's does, and the ghost with it.
2. **Standing and flying starts.** The first lap after a start or a retry begins standing, the others flying. The ghost is the best lap, whichever kind it was, with its own start: if it was a flying one, it is over the line and away as the light turns green. A ghost of each kind would be nearer at the start, but then the gap in a first lap would be to another lap than the best, and a player would have to know which.
3. **One rule for every gap: to the ghost's lap,** at the line too, and also while the ghost is hidden. The game's personal best can be faster than any practice lap, but its drive is not known. With the gap at the line to that and the others to the ghost, a lap could be green three times and red at the end, and a word on the screen would have to say why. So the personal best counts only until there is a ghost, for the gap at the line, as it did before; the page still shows it. A best practice time without a drive (from the first files, or a lap of more than two minutes) has no ghost, and no slower lap takes its place: the ghost is always the lap the page shows.
4. **The places** are the starts of the zones a quarter, a half and three quarters round. Every circuit has 17 to 31 zones, as good as evenly spaced: the places are within 3 % of a lap of where they should be. The gap shows for 105 ticks, 1.5 seconds, where the lap's end shows its own and two thirds as large, and takes the place of what still shows there. Before there is a ghost there is none.
5. **The drive** (`crates/gamedata/src/drive.rs`) is a place and an angle for each tick, kept as steps of three bytes: a sixteenth of the original's pixels, a quarter of the HD picture's, and a third of a degree. They are taken from the place kept last, so nothing adds up, and what is too far for a step, more than 7.9 pixels, is caught up with in the next. Beside them are the lap's ticks to the three places.
    - **The file** has a new tag, `DRPD`: the times as before, then the drives, then a sum over it all, since a damaged drive would be a ghost through the walls. The first files, `DRPL`, are read as they are, and written as new ones when the next lap is kept. An older DeadRally takes the new file for a damaged one.
    - **Its size:** 5 KB for a lap of 25 seconds, and 601 KB for all 19 circuits with all 6 cars at that. The laps driven for the checks took 9 to 29 seconds. A lap over two minutes has no drive, so the file can never be larger than 2.9 MB.
6. **How it looks.** The player's own car, in a pale ice blue, over 42 % of the ground. The colour is the second driver's ten entries of the palette, which nobody has in a practice and no track uses, so the fades, the headlights and the shadows change it as they change a car. It has no shadow, soot, lamps, smoke or marks, and is painted before the cars, so the player's car is always over it. It comes within 10 ticks as a lap starts; when its own lap is over it rolls on as it was and is gone after 30. Between ticks it moves as the cars do.
7. **The original's picture** (F11) has it too. 256 colours cannot be mixed, but a brightness can: each of its pixels is the ghost's entry as bright as three parts of the ground and two of the car, so the road's grain shows through it, in blue. That took 40 lines and no second palette. It fades in one step there.
8. **G** hides it and brings it back, unless it is one of the player's controls, and the next practice of this start keeps that. "GHOST OFF" or "GHOST ON" shows for as long as a gap where nothing else does, since the ghost may be out of sight.
9. **Nothing of the race knows of it.** The race hands its car's place to the recorder and gets nothing back; the ghost is no car.

## 5. Any car, the sign-up and the last laps (issue #67)

1. **Seven cars.** The player's own with its upgrades is the first, then the six by their price, each with no upgrades, as the shop sells it, and in the player's colour. A borrowed Dervish is another car than the player's own Dervish, also when that has no upgrades yet.
2. **A borrowed car's laps are its own,** best and ghost: car `c` as sold is car `6 + c` of the file, and nothing else knows of the difference. The other ways were worse: one best for both cars would put the ghost of an upgraded car before one without, or the other way round; and not keeping a borrowed car's laps would take its ghost away with each start. The own car's best stays by model, as before, though its upgrades change.
    - **The file** has a new tag, `DRPS`, and twelve cars where there were six. `DRPD` and `DRPL` files are read as they are, all their laps the own cars'. Full, with laps of 25 seconds, it has 1.2 MB; a player who borrows nothing has 570 bytes more than before.
    - **The gap** in a borrowed car is never to the game's personal best, which was driven in the player's own.
3. **From the sign-up P drives at once,** without the page: the circuit is chosen there already, and the race asks for the player's own car. The page then opens on that circuit and that car the next time. "P - PRACTICE" stands where the shop has "F2 - QUICK SAVE", in that picture's own letters; the P, the R and the T it lacks are drawn in its style (`crates/gamedata/src/practice_hint.rs`).
4. **The sign-up waits as it is** (`crates/core/src/menu/warm_up.rs`). Its state, its palette with what moves in it, all of its sound, and the menu's clock, which gives the sabotage its `rand()`, are put aside as P is read and put back 25 ticks after Escape. The campaign and the screen need not be, since a practice does not touch them. So the sign-up goes on with the very tick it would have had. The way back is silent, because its music goes on from the note it stopped at.
    - **As the screen wipes in,** P is let go of, as every key is there. In a warning or the welcome it does what any other key does.
    - **Once the player is in,** no key is read while the other places fill; P pressed then opens the practice as soon as they have, and it also does during the four seconds the screen still stands. Any other key goes on to the race, as before. When the sabotage or an offer comes instead, P is no key.
5. **The page** shows the car as the shop does, with its name's strip and its picture, so the sharp one and the player's own pictures come by themselves; the strip beside it has the licence's up and down arrows. The heading says "YOUR CAR:" or "CAR AS SOLD:". On the right "BEST" is the best practice lap, and under it "LAST" the last five, the latest first, "<" beside the best of them. All six lines fit between the headings with times of any length the page can write.
6. **The last laps** are in memory only, by circuit and car, those driven from the sign-up too. A lap given up with Backspace or Escape is none.

7. **Without a campaign,** and the way to the next gold: see [the races without a campaign](2026-12-31-quick-race-design.md) (issue #84).

## 6. Costs

- **Backspace** takes 0.6 ms of the tick it is seen in (a tick has 14), since nothing is loaded. The car shows on the grid with that tick and may drive 60 ticks after the key: 0.84 seconds.
- **The ghost** makes a frame it is in 0.03 to 0.04 ms longer: p50 0.95 ms against 0.92 on one circuit and 0.88 against 0.85 on another, p95 1.17 against 1.13 and 1.09 against 1.05 (585 and 387 frames at 16:10, with the colours, the ghost shown and hidden in turns, the fastest of six for each, on the server). The ticks take as long as with it hidden.
- **A better lap's file** takes about 1.1 ms to make and write with all 114 drives in it, 0.6 MB, and 0.8 ms to read at the start (server, the fastest of 20).
- **A race of the campaign** costs what it did: ticks, frames and colours are within the spread from run to run of the build before.

## 7. Tests

- **The campaign:** before and after a practice with laps, a retry and the race's switches turned, everything of the game under way and `dr.cfg` are the same, `rand()` included, and nothing is saved.
- **The race:** alone, no damage, full turbo with each lap, no end, no call but the start's; the pause and the help still work.
- **The retry:** the car and the clocks are as at the start until the cars may drive, and with the same keys the car is then as fast at each tick (the wheels' spin turns it by chance); how long it takes; not with Backspace as a control.
- **The gap:** its sign, its colour, how long it shows, both pictures, never over the status bar, with the bar away.
- **The menu:** the row only with HD and a game on; the other rows still do what they did.
- **The file:** read back as written; broken or missing it is empty; the files of both kinds before are still read, with every lap and ghost in its place.
- **The ghost:** where it is at each tick, its start and its end; a drive is as long as its time; three places on every circuit; under the car, beside the status bar and evenly between ticks; in the original's picture the ground shows through.
- **The ghost changes nothing:** three laps with it shown and three with it hidden are the same at every tick, state, `rand()` and sound.
- **Every gap is to the ghost's lap,** with a faster personal best too, and a time without a drive has no ghost until it is beaten.
- **The next start** shows the ghost of the file, and a hidden one stays hidden in the next practice.
- **From the sign-up:** beside a run without it, every tick after a practice has the same picture, sharp and the original's, the same sound, campaign, `rand()` and palette: while drivers sign up and on to the sabotage; and with the player in, on into the race. Without HD and as the Windows version P does nothing.
- **A borrowed car** is slower than the player's own of the same model, and leaves its best lap, its ghost and the campaign alone.
- **The last laps:** five, by circuit and car, the best marked.
- **By eye:** the ghost on all 19 circuits in both pictures; the row, the page, the bar and the gap on light and dark circuits.
