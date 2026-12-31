# A wet road, and a sky for a race: design

- **Date:** 2026-12-31
- **Status:** built for issue #93; the aim is the owner's, the first numbers and the Four Seasons Cup are the council's, the decisions of section 3 were taken while building it.
- **Since then:** "Changing Sky" is the last of the row ["Sky"](2026-12-31-easy-to-find-design.md).
- **Scope:** beyond the original, in HD games, after the [sky](2026-12-31-sky-design.md), the [Quick Race](2026-12-31-quick-race-design.md), its [rules](2026-12-31-race-rules-design.md) and the [cup](2026-12-31-cup-design.md).

## 1. Goal

Rain that says where to drive. The same circuits ask something else, for the player and the opponents alike, and a cup has four kinds of weather in it.

## 2. What it is

1. **S on the Quick Race's page** steps through day, night, rain, storm and a surprise. The box right of the snapshot says which it is, and after the race what the surprise was. The choice is kept until the game is closed, as the rules are.
2. **In rain and storm the road is wet for all four cars,** from the start to the end (`Setup::wet`, `crates/core/src/race/wet.rs`):

   | | wet road | all wheels in a puddle |
   |---|---|---|
   | grip, of a dry road's | 86 % | 62 % |
   | braking, of a dry road's | 86 % | 60 % |
   | speed lost to the water, a tick | none | 2.6 % |

   With some wheels in it, it is as much of the way between. Each wheel in a puddle turns the car a little to its side.
3. **Puddles** (`crates/core/src/race/water.rs`) lie at the sharpest place of each bend on its inside, 104 pixels of road apart at least, and at one side of straights of 176 pixels. The middle of the road and all round the start stay dry. So there is a way round each, and it is the longer one. They are on the same places in every race.
4. **Seen and heard:** a wheel in a puddle throws up more water than a wet road does, to the side too, and is heard, the others' from their side and the fainter the further away. The sound is made from noise as the rain's.
5. **Two mines for everybody,** where the race's rules give none.
6. **WET ROAD** is written over the start, and again as N or F11 change the look.
7. **The Four Seasons Cup,** C on the cup's page: by day, in the rain, by night, in a storm. The forecast is beside each circuit, in words until it is raced and as a small picture throughout.
8. **"Changing Sky"** on the page "Game" gives each race of the campaign another sky than the last. It is off by itself, and a look alone.

## 3. Decisions

1. **One map of the water, made in the core** from the track's mask and the way round it, and never from the picture. The race drives by it, and the HD picture, its rain's rings, its spray and the opponents are given the same. So what slows a car is what is seen. The skies of the campaign and the practice show it too, where it does nothing; the puddles of the sky's first design lay anywhere, also from edge to edge of a road.
2. **A dry look does not hide them.** Turned to day or night, a wet race keeps its puddles and its spray, without drops. F11's picture has them painted into its track, as near as its palette allows. Without that the player would drive into what cannot be seen.
3. **Drag, not only slide.** The council had grip at 90 % on the road and 75 % in a puddle, and brakes at 92 and 80. With the numbers above but 1.6 % of drag, a very good driver was as fast through the puddles as round them. With 2.6 % it won 43 % going round and 35 % going through, in the 324 and 216 races the numbers were set by.
4. **The opponents** know it. The smart ones take their line round the puddles and count one in a lane as something to miss, take bends at 86 % and brake earlier. The original's cannot see a puddle; they aim for 95 % of their speeds, and the dry middle is where their guide leads them anyway. Night takes nothing from anybody, as the council had it.
5. **It goes with all rules.** The mine run keeps its six mines. No combination was found that spoils a race.
6. **The sky is the race's own.** N changes it for that race alone and does not touch what is set for all, and F7 no longer sets it back. An ordinary cup stays as it was: dry, under the sky the player has set.
7. **The page has its keys in two rows,** as the cup's page has. What S chose is said where the race is described and not on its box, as with R.
8. **C goes round** from the single race to the cup, to the Four Seasons Cup and back; the box says where it leads. A key of its own would have needed a third row.
9. **The Four Seasons' wins are counted apart,** since it is another thing to win, in `seasons.dat`, a file like `cups.dat`. That stays as it was, so an older DeadRally still reads it.
10. **No record is touched:** a Quick Race keeps none, wet or dry, and the practice has no wet road.
11. **The campaign's sky** is taken from its `rand()`, which is only looked at, and the circuit. The row is on the page "Game", as "HD Picture" is full.

## 4. How it comes out

`deadrally-headless races --quick --seeds 5 --sky day` and `rain`: five races on each of the 18 circuits with each car, 540 for each column and 4320 in all, nobody playing. How many the player wins, driven by a very good driver (`good`) or by a plain one that follows the road's middle (`simple`), in percent, dry and wet:

| | good, original | simple, original | good, smart | simple, smart |
|---|---|---|---|---|
| Vagabond | 62, 32 | 50, 68 | 47, 39 | 10, 41 |
| Dervish | 72, 64 | 48, 56 | 49, 23 | 9, 19 |
| Sentinel | 71, 68 | 44, 44 | 60, 34 | 10, 23 |
| Shrieker | 81, 69 | 50, 30 | 62, 66 | 21, 39 |
| Wraith | 67, 48 | 26, 12 | 50, 43 | 8, 11 |
| Deliverator | 60, 43 | 18, 14 | 53, 27 | 17, 1 |
| all | 69, 54 | 39, 37 | 54, 39 | 12, 22 |
| the player wrecked | 6, 9 | 24, 29 | 7, 6 | 25, 25 |
| the others wrecked | 43, 48 | 16, 12 | 9, 6 | 3, 1 |
| the time at a wall | 0.6, 0.4 | 0.7, 0.6 | 0.1, 0.1 | 0.2, 0.2 |
| the player's time with a wheel in a puddle | 0, 8 | 0, 8 | 0, 6 | 0, 7 |

By chance alone 25 % would be won. What that says:

- **Slower everywhere:** a wet lap takes 3 to 8 % longer, 6 % in the mean, on each of the 18 circuits and for both sides.
- **Closer:** the road's middle is dry and the inside of the bends is not, so the plain driver gains on the smart ones and the very good one loses some of what it had. Part of that is the mines: it starts last, behind six of them.
- **Nobody stands still for it:** no smart opponent and no player was held up for 5 seconds at once. The original's opponents stand for minutes now and then, on circuits 8 and 17 above all, as they do on a dry road: for more than 8 seconds in 36 of 3240 dry drives and in 19 wet ones.
- **The uneven ones:** a Deliverator driven down the middle hardly wins in the rain against the smart ones, and the Vagabond does so more often than when it is dry. One of them is the hardest race there is and the other the first.

**The other rules** (`--rules knockout`, `mines` and `last`, two races on each circuit with each car, 36 for each number) end as on a dry road: with the very good driver 28 to 72 % of the knockouts are won, 8 to 56 % of the mine runs and 28 to 81 % of the last cars standing. The last car standing ended after 29 to 148 seconds, always with one winner.

**The Four Seasons Cup** (`--seasons --seeds 40`, forty cups with each car): how many the player wins, in percent.

| | good, original | simple, original | good, smart | simple, smart |
|---|---|---|---|---|
| Vagabond | 52 | 65 | 38 | 15 |
| Dervish | 92 | 55 | 20 | 5 |
| Sentinel | 95 | 48 | 52 | 2 |
| Shrieker | 80 | 48 | 88 | 22 |
| Wraith | 80 | 5 | 65 | 2 |
| Deliverator | 72 | 0 | 62 | 2 |

Nobody has driven these races but the drivers above, who are no people.

## 5. Tests

- **The same race** under every look: driven with N, F7 and F11 pressed and without, tick by tick; and dry by day and by night the same.
- **The campaign** with "Changing Sky" and without, through a race and its results: the same at every tick, with its files.
- **All circuits** in the rain against both kinds of opponents: slower than dry, nobody left standing, everybody home or wrecked. Each of the other rules on a wet road too.
- **The puddles:** the middle of the road and the start dry, a side wet here and there.
- **The cups:** each season under its sky, wet or dry; won ones counted by their kind.
- **A surprise:** more than one sky, and mines with the wet ones alone.
- **No trace:** a Quick Race given up, left and wrecked in the rain leaves the campaign, the records and the files as they were.
- **By eye and in the real game:** the pages, a wet race under every look, and a whole Four Seasons Cup.

## 6. Not in it

- A dawn race that begins dark and ends in low light, as the council suggested for later.
- Standing water that grows as it rains, and a road that dries.
