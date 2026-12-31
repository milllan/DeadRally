# Medals in the practice: design

- **Date:** 2026-12-30
- **Since then:** M on the practice's page shows [all of them](2026-12-31-medals-page-design.md).
- **Status:** built for issue #74; the aim is the owner's, the decisions of section 3 were taken while building it.
- **Scope:** beyond the original, after the [practice](2026-12-28-practice-design.md): a gold, a silver and a bronze time for each circuit and the Arena with each car. Only in the practice, so only with `-hd`.

## 1. Goal

Once a player's own best on a circuit is good there is nothing left to aim for. Three times for each circuit and car give every one of them a reason to come back.

## 2. What it is

1. **On the page:** under the car, the snapshot and the last laps a line "YOUR MEDAL: GOLD: SILVER: BRONZE:", with the medal the best practice lap is worth and the three times. The table of the game's personal bests moves down for it, its rows closer together.
2. **In the practice:** a lap that wins a medal better than the one the player has says "GOLD MEDAL" (or the other two) under its time and gap, as long as those show, in both pictures. A lap that wins nothing new shows what it did before.
3. **Nothing else:** the file, the ghost, the gaps, the campaign, its records and races are as they were.

## 3. Decisions taken while building

1. **What is measured is a practice lap:** the real race alone, undamaged, without pick-ups, the turbo full with each lap, each car at each of its engine's and tires' upgrades (`crates/core/src/race/trials/alone.rs`). Its time is the one the player would read. Armour makes no lap faster.
2. **The driver was not good enough for it, and was made better for laps alone.** The smart opponents' driver at its best takes the line with the widest bends. Most cars go flat out round most bends, and then the shortest way wins. On circuit 1 it was up to 21 % slower than it can be. The original's own default records gave that away: they were 12 % faster than it there. So for a lap alone the driver now
    - tries 13 mixes of how short its way is and how bold it is in bends, three laps each, and the fastest lap counts;
    - on the seventh track also tries the way over the strips that speed a car up, which it had driven past;
    - uses all of its turbo, and never lets go of the accelerator but for a bend.

   As an opponent it drives as before, tick by tick.
3. **Its laps are good ones.** In the same cars with all upgrades the original's records, which are the same for every player, are at the best 0.9 % faster than its laps. Its way was looked at on all ten tracks. A lap that touches a wall counts only where none of its laps is clean: 27 of the 1,672 cars and circuits, all in the two fastest cars on tracks 5 and 8, where the car brushes a bare wall's end inside a bend and is none the slower.
4. **A circuit and the same one turned round have the same times.** Over all cars the two differ by 0.5 % or less in the middle, and the original's records by about 1 %. What single cars differ by, up to 7 % in the fastest, is the driver's luck, so the faster of the two counts for both. For the same reason a car's time is never slower than with fewer upgrades.
5. **How much slower each medal may be depends on the track,** since tracks leave a player very different room. A plain driver (along the road's middle, no turbo, no line) loses 15 % on one and 35 % on another. One factor for all would nearly hand out silver for that on the first, and give no bronze for a clean lap on the second. That room, the middle one of all cars on the track, is the measure:
    - **bronze** 110 % of it: for someone who gets round cleanly. The plain driver wins it in the three cheaper cars nearly everywhere (29 misses in 513), and in 72 % of all; in the fastest ones it runs into walls.
    - **silver** 60 %: it takes the short way or the turbo, and most of the time both.
    - **gold** 25 %: 4 to 9 % behind the driver's best lap, 0.8 seconds in the middle. Hard, since that lap is the best of some eighty and a person makes mistakes; possible, since the driver does it in each car, and 10 of the original's 18 records for the first car would win it even against the one with all upgrades, the other 8 silver.
6. **The player's own car has the times of its model with the engine and tires it has now.** They are measured, not worked out from a formula: there are 88 cars in all, which is few enough for a table. So an upgrade makes the times faster, and a medal won before it can become a lesser one until the player uses the new engine. The other ways were worse: with the times of the car as sold an upgraded one wins gold by itself, and with those of the finished car the first one could win nothing. `practice.dat` has one best lap for a model whatever upgrades it had, so a best from another game with a better car counts too.
7. **The table is in the source** (`crates/core/src/medals/laps.rs`, 10 tracks with 88 times each). `deadrally-headless medals` drives it, in three quarters of an hour on 12 threads of a busy server. The game only looks a time up.
8. **A medal is no more than the best lap's worth.** It is not kept anywhere, so laps from before count, and no file changes.
9. **The words are white,** in the letters the lap's time has: the tracks' palettes have no gold or silver of their own.

## 4. The times

The first car as it is sold and the last with all its upgrades, in seconds:

| circuit | a plain driver loses | Vagabond as sold: driver | gold | silver | bronze | Deliverator, all upgrades: driver | gold | silver | bronze |
|---|---|---|---|---|---|---|---|---|---|
| 1 and 10 | 30 % | 16.61 | 17.84 | 19.56 | 22.03 | 8.86 | 9.51 | 10.43 | 11.75 |
| 2 and 11 | 22 % | 19.69 | 20.79 | 22.33 | 24.54 | 10.11 | 10.67 | 11.46 | 12.60 |
| 3 and 12 | 16 % | 29.44 | 30.58 | 32.19 | 34.49 | 15.51 | 16.11 | 16.96 | 18.17 |
| 4 and 13 | 35 % | 13.32 | 14.48 | 16.11 | 18.44 | 6.79 | 7.38 | 8.21 | 9.40 |
| 5 and 14 | 15 % | 27.97 | 28.99 | 30.43 | 32.49 | 15.45 | 16.01 | 16.81 | 17.94 |
| 6 and 15 | 25 % | 13.58 | 14.41 | 15.58 | 17.25 | 6.85 | 7.27 | 7.86 | 8.70 |
| 7 and 16 | 27 % | 16.95 | 18.08 | 19.66 | 21.92 | 8.96 | 9.55 | 10.39 | 11.59 |
| 8 and 17 | 19 % | 28.48 | 29.81 | 31.67 | 34.33 | 15.92 | 16.66 | 17.70 | 19.19 |
| 9 and 18 | 25 % | 17.46 | 18.53 | 20.03 | 22.18 | 9.21 | 9.77 | 10.56 | 11.70 |
| Arena | 24 % | 15.79 | 16.72 | 18.02 | 19.88 | 8.49 | 8.99 | 9.69 | 10.69 |

Over all cars, with the driver's fastest lap as 1:

| | least | middle | most | seconds behind it, least, middle, most |
|---|---|---|---|---|
| gold | 1.036 | 1.060 | 1.087 | 0.42, 0.77, 1.33 |
| silver | 1.088 | 1.146 | 1.210 | 1.01, 1.85, 3.19 |
| bronze | 1.161 | 1.269 | 1.385 | 1.85, 3.39, 5.85 |

All upgrades together make a car 4 to 36 % faster round a lap than it is sold, 15 % in the middle.

## 5. Tests

- **The table:** each circuit has three times for each car, gold slower than the driver's lap and the plain driver within bronze; no upgrade makes a medal easier; as many upgrades as the shop sells.
- **The table and the game:** two tries of the driver still win gold on every circuit, over all cars as sold and upgraded, and are not much faster than the table. When a circuit, a car or the driver changes too much, this fails, and the table has to be driven anew.
- **A lap** tells a medal once, and only one better than the player had; the word is clear of the time and the gap.
- **The page:** the medal of a lap from the file; an upgraded car and the same one borrowed have other times.
- **By eye:** the page and the word in both pictures.

What no test can say is how hard gold is for a person: nobody has driven for these times yet.
