# A wet road, and a sky for a race: design

- **Date:** 2026-12-31
- **Status:** built for issue #93; the aim is the owner's, the first numbers and the Four Seasons Cup are the council's, the decisions of section 3 were taken while building it.
- **Since then:** "Changing Sky" is the last of the row ["Sky"](2026-12-31-easy-to-find-design.md).
- **Scope:** beyond the original, in HD games, after the [sky](2026-12-31-sky-design.md), the [Quick Race](2026-12-31-quick-race-design.md), its [rules](2026-12-31-race-rules-design.md) and the [cup](2026-12-31-cup-design.md).

## 1. Goal

Rain that says where to drive. The same circuits ask something else, for the player and the opponents alike, and a cup has four kinds of weather in it.

## 2. What it is

1. **S on the Quick Race's page** steps through day, night, rain, storm and a surprise. The box right of the snapshot says which it is, and after the race what the surprise was, as "SURPRISE: RAIN", since the next one is another. The choice is kept until the game is closed, as the rules are.
2. **In rain and storm the road is wet for all four cars,** from the start to the end (`Setup::wet`, `crates/core/src/race/wet.rs`):

   | | wet road | all wheels in a puddle |
   |---|---|---|
   | grip, of a dry road's | 86 % | 62 % |
   | braking, of a dry road's | 86 % | 60 % |
   | speed lost to the water, a tick | none | 16 % from 2.4 pixels a tick on, less below, none under 1.2 |

   With some wheels in it, it is as much of the way between. Each wheel in a puddle pulls the car to its side: the two of one side turn it by some 0.7 degrees a tick, about a quarter to a third of what its steering does, so who steers against it holds it. All four pull nowhere.
3. **Puddles** (`crates/core/src/race/water.rs`) lie at the sharpest place of each bend on its inside, 104 pixels of road apart at least, and at one side of straights of 176 pixels. The middle of the road and all round the start stay dry. So there is a way round each, and it is the longer one. They are on the same places in every race.
4. **Seen and heard:** a wheel in a puddle throws up more water than a wet road does, to the side too, and is heard, the others' from their side and the fainter the further away. The sound is made from noise as the rain's.
5. **Two mines for everybody,** where the race's rules give none.
6. **WET ROAD** is written over the start, and again as N or F11 change the look; a lap's time and what the race's rules say come first, and it waits for them.
7. **The Four Seasons Cup,** C on the cup's page: by day, in the rain, by night, in a storm. The forecast is beside each circuit, in words until it is raced and as a small picture throughout.
8. **"Changing Sky"** on the page "Game" gives each race of the campaign another sky than the last. It is off by itself, and a look alone.

## 3. Decisions

1. **One map of the water, made in the core** from the track's mask and the way round it, and never from the picture. The race drives by it, and the HD picture, its rain's rings, its spray and the opponents are given the same. So what slows a car is what is seen. The skies of the campaign and the practice show it too, where it does nothing; the puddles of the sky's first design lay anywhere, also from edge to edge of a road.
2. **A dry look does not hide them.** Turned to day or night, a wet race keeps its puddles and its spray, without drops. F11's picture has them painted into its track, as near as its palette allows. Without that the player would drive into what cannot be seen.
3. **A puddle costs more than the short way is worth.** It lies on the inside of a bend, so through it is the shorter way, and its pull, to that side, even helps a car round. A first drag of 2.6 % a tick was made up by the engine at once: one car alone, driven well for three laps on all 18 circuits in each of the six cars, was 0.1 s a lap faster straight through than round. Now a mean lap is 19.81 s past the puddles' edges, 19.92 s well round them all and 19.93 s straight through; dry it is 18.96 s.
4. **The water brakes only who is fast.** With 8 % at any speed a car under full power was held so slow that its turning circle fitted into a puddle, and two of the original's opponents went round in one until the race was given up. So there is no drag and no pull at a crawl.
5. **The opponents** know it. The smart ones take their line round the puddles and count one in a lane as something to miss, take bends at 87 % and brake earlier. That number sets how hard a wet race is: at 92 % a very good driver won no more than by chance, at 86 % a plain one won most races in the slowest car. The original's cannot see a puddle; they aim for 95 % of their speeds, and the dry middle is where their guide leads them anyway. Night takes nothing from anybody, as the council had it.
6. **It goes with all rules.** The mine run keeps its six mines. No combination was found that spoils a race.
7. **The sky is the race's own.** N changes it for that race alone and does not touch what is set for all, and F7 no longer sets it back. An ordinary cup stays as it was: dry, under the sky the player has set.
8. **The page has its keys in two rows,** as the cup's page has. What S chose is said where the race is described and not on its box, as with R.
9. **C goes round** from the single race to the cup, to the Four Seasons Cup and back; the box says where it leads. A key of its own would have needed a third row.
10. **The Four Seasons' wins are counted apart,** since it is another thing to win, in `seasons.dat`, a file like `cups.dat`. That stays as it was, so an older DeadRally still reads it.
11. **No record is touched:** a Quick Race keeps none, wet or dry, and the practice has no wet road.
12. **The campaign's sky** is taken from its `rand()`, which is only looked at, and the circuit. The row is on the page "Game", as "HD Picture" is full.

## 4. How it comes out

`deadrally-headless races --quick --seeds 5 --sky day` and `rain`: five races on each of the 18 circuits with each car, 540 for each column and 4320 in all, nobody playing. How many the player wins, driven by a very good driver (`good`) or by a plain one that follows the road's middle (`simple`), in percent, dry and wet:

| | good, original | simple, original | good, smart | simple, smart |
|---|---|---|---|---|
| Vagabond | 62, 41 | 50, 73 | 47, 29 | 10, 43 |
| Dervish | 72, 68 | 48, 49 | 49, 23 | 9, 19 |
| Sentinel | 71, 67 | 44, 48 | 60, 28 | 10, 20 |
| Shrieker | 81, 61 | 50, 38 | 62, 56 | 21, 28 |
| Wraith | 67, 41 | 26, 18 | 50, 43 | 8, 10 |
| Deliverator | 60, 36 | 18, 11 | 53, 18 | 17, 4 |
| all | 69, 52 | 39, 39 | 54, 33 | 12, 21 |
| the player wrecked | 6, 9 | 24, 24 | 7, 6 | 25, 21 |
| the others wrecked | 43, 42 | 16, 9 | 9, 8 | 3, 1 |
| the time at a wall | 0.5, 0.3 | 0.7, 0.4 | 0.1, 0.1 | 0.2, 0.1 |
| the player's time with a wheel in a puddle | 0, 9 | 0, 9 | 0, 7 | 0, 8 |

By chance alone 25 % would be won. What that says:

- **Slower everywhere:** a wet lap takes 4 to 11 % longer, 7 % in the mean, on each of the 18 circuits and for both sides.
- **Harder for who was ahead:** the road's middle is dry and the inside of the bends is not, so the very good driver loses some of what it had, and starts last, behind six mines. The plain one is in the middle anyway: it wins as often as before against the original's opponents and more often against the smart ones, most of all in the slowest car.
- **The uneven ones:** the Deliverator is the hardest race there is, dry too, and in the rain more so against the smart opponents, with 18 and 4 %.
- **Nobody stands still for it:** no smart opponent was held up for 2 seconds at once, and no player for 4. The original's opponents stand at a wall now and then. For more than 8 seconds they did in 11 of 3240 wet drives, 30 at most, and in 36 dry ones, up to 252.
- **Everybody gets home or is wrecked:** in the rain in all 2160 races. On a dry road six opponents did not in seven minutes: five of the original's, which lose themselves on circuits 1, 8 and 17, and one of the smart ones, pushed by the player's car (#111).

**The other rules** (`--rules knockout`, `mines` and `last`, a race on each circuit with each car, 18 for each number) end as on a dry road: with the very good driver 11 to 72 % of the knockouts are won, 6 to 61 % of the mine runs and 28 to 94 % of the last cars standing. The last car standing ended after 36 to 152 seconds.

**The Four Seasons Cup** (`--seasons --seeds 20`, twenty cups with each car): how many the player wins, in percent.

| | good, original | simple, original | good, smart | simple, smart |
|---|---|---|---|---|
| Vagabond | 40 | 80 | 30 | 20 |
| Dervish | 85 | 70 | 20 | 5 |
| Sentinel | 90 | 50 | 55 | 0 |
| Shrieker | 85 | 45 | 80 | 10 |
| Wraith | 85 | 10 | 55 | 10 |
| Deliverator | 60 | 0 | 25 | 0 |

Nobody has driven these races but the drivers above, who are no people.

## 5. Tests

- **The same race** under every look: driven with N, F7 and F11 pressed and without, tick by tick; and dry by day and by night the same.
- **The campaign** with "Changing Sky" and without, through a race and its results: the same at every tick, with its files.
- **All circuits** in the rain against both kinds of opponents: slower than dry, nobody left standing, everybody home or wrecked. Each of the other rules on a wet road too.
- **The pull:** the wheels of either side in the water turn the car to that side, whichever way it faces, all four do not, and steering against it wins.
- **WET ROAD** makes way for a lap's time and for the knockout's warning, and is said after the lap's time.
- **The puddles:** the middle of the road and the start dry, a side wet here and there.
- **The cups:** each season under its sky, wet or dry; won ones counted by their kind.
- **A surprise:** more than one sky, and mines with the wet ones alone.
- **No trace:** a Quick Race given up, left and wrecked in the rain leaves the campaign, the records and the files as they were.
- **By eye and in the real game:** the pages, a wet race under every look, and a whole Four Seasons Cup.

## 6. Not in it

- A dawn race that begins dark and ends in low light, as the council suggested for later.
- Standing water that grows as it rains, and a road that dries.
