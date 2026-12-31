# Medals in the practice: design

- **Date:** 2026-12-30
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
3. **Its laps are good ones.** In the same cars with all upgrades the original's records, which are the same for every player, are at the best @REC@ faster than its laps. Its way was looked at on seven of the ten tracks. A lap that touches a wall counts only where none of its laps is clean: @WALLS@ of the 1,672 cars and circuits, nearly all in the two fastest cars on tracks 5 and 8, where the car brushes a bare wall's end inside a bend and is none the slower.
4. **A circuit and the same one turned round have the same times.** Over all cars the two differ by @TWINS@ or less in the middle, and the original's records by about 1 %. What single cars differ by, up to 8 % in the fastest, is the driver's luck, so the faster of the two counts for both. For the same reason a car's time is never slower than with fewer upgrades.
5. **How much slower each medal may be depends on the track,** since tracks leave a player very different room. A plain driver (along the road's middle, no turbo, no line) loses @LEAST@ on one and @MOST@ on another. One factor for all would hand out silver for nothing on the first, and no bronze for a clean lap on the second. That room, the middle one of all cars on the track, is the measure:
    - **bronze** 110 % of it: the plain driver gets it, with a little to spare. For someone who gets round cleanly.
    - **silver** 60 %: it takes the short way or the turbo, and most of the time both.
    - **gold** 25 %: @GOLD@ behind the driver's best lap. Hard, since that lap is the best of some eighty and a person makes mistakes; possible, since the driver does it in each car, and most of the original's records for the first car would win it even with all upgrades.
6. **The player's own car has the times of its model with the engine and tires it has now.** They are measured, not worked out from a formula: there are 88 cars in all, which is few enough for a table. So an upgrade makes the times faster, and a medal won before it can become a lesser one until the player uses the new engine. The other ways were worse: with the times of the car as sold an upgraded one wins gold by itself, and with those of the finished car the first one could win nothing. `practice.dat` has one best lap for a model whatever upgrades it had, so a best from another game with a better car counts too.
7. **The table is in the source** (`crates/core/src/medals/laps.rs`, 10 tracks with 88 times each). `deadrally-headless medals` drives it, in one to two hours of a server's 12 threads. The game only looks a time up.
8. **A medal is no more than the best lap's worth.** It is not kept anywhere, so laps from before count, and no file changes.
9. **The words are white,** in the letters the lap's time has: the tracks' palettes have no gold or silver of their own.

## 4. The times

The first car as it is sold and the last with all its upgrades, in seconds:

@TABLE@

Over all cars, with the driver's fastest lap as 1:

@SPREAD@

## 5. Tests

- **The table:** each circuit has three times for each car, gold slower than the driver's lap and the plain driver within bronze; no upgrade makes a medal easier; as many upgrades as the shop sells.
- **The table and the game:** two tries of the driver still win gold on every circuit, over all cars as sold and upgraded, and are not much faster than the table. When a circuit, a car or the driver changes too much, this fails, and the table has to be driven anew.
- **A lap** tells a medal once, and only one better than the player had; the word is clear of the time and the gap.
- **The page:** the medal of a lap from the file; an upgraded car and the same one borrowed have other times.
- **By eye:** the page and the word in both pictures.

What no test can say is how hard gold is for a person: nobody has driven for these times yet.
