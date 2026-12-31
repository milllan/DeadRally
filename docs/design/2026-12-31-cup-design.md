# A cup of four quick races: design

- **Date:** 2026-12-31
- **Status:** built for issue #91; the aim is the owner's, the decisions of section 3 were taken while building it.
- **Since then:** C on the cup's page leads to the [Four Seasons Cup](2026-12-31-wet-road-design.md), and there back to the single race.
- **Scope:** beyond the original, in HD games, after the [Quick Race](2026-12-31-quick-race-design.md): something with a beginning, an end and a winner, between one race and a campaign.

## 1. Goal

A quarter of an hour that somebody wins. And something new to win: a cup in each of the six cars.

## 2. What it is

1. **C on the Quick Race's page** turns to the cup's page and back; the car is the same on both. Three boxes at the page's foot name the keys.
2. **The page** is put together as the original's results are, on whose panel there is a trophy. Before the cup it has the car, the cups won with each, who takes part, and over the trophy the four circuits. Enter starts.
3. **After each race** it has that race (everybody's time and points), the cup's table, the player's place on each circuit so far, and which is next. Enter alone goes on.
4. **After the last race** the four circuits are gone from the panel. The trophy stands there with the winner at its foot, face and car, and the headline says who it is. If it is the player, the trophy is of gold, the title's music plays, and two lines count the cups won with this car and the cars with a cup.

## 3. Decisions

1. **Points: 10, 7, 4 and 0,** the campaign's hard race's. Of the schemes tried with the same simulated cups, these and 3, 2, 1, 0 are open until the last race most often, and these leave fewer drivers with equal points. The campaign's 5, 3, 1 are open less often. A wreck has the points of its place: it is behind everybody still driving anyway.
2. **Equal points: the last race decides,** in every table. It is one rule, always gives one winner, and makes the last race count. A line under the table says it when it happens.
3. **The circuits** are drawn with the Quick Race's own `rand()`, which only looks at the campaign's. None is the same road as another of the cup turned round, and none was in the cup before.
4. **Giving up** is the last place, behind the wrecks too. The others drive on unseen, which is up to a second and a half of black after a race given up at its start. Who leaves a race after the line, or as a wreck, keeps the place they had.
5. **Leaving** asks on the page, "no" chosen, since one slip would cost the cup. During the cup neither the car nor the single race can be chosen. A cup is not kept over the game's end.
6. **The driver** is the one the cup began with, by name, colour and face, to its end. A cup that is over is gone once the page is left.
7. **`cups.dat`,** a file of its own of 32 bytes. In `practice.dat` it would have been a new kind of that file, which an older DeadRally does not read and then writes over, laps and all.
8. **The rest is the Quick Race's:** the rivals, the laps, the race and its keys, and `quick_race = false`, which takes the cup away too.

## 4. How it comes out

`deadrally-headless races --cup --seeds 100`, a hundred cups with each car, driven by a very good driver (`good`) or a plain one that follows the road's middle without the turbo (`simple`): how many the player wins, in percent.

| | good, original | simple, original | good, smart | simple, smart |
|---|---|---|---|---|
| Vagabond | 48 | 61 | 46 | 3 |
| Dervish | 92 | 58 | 47 | 0 |
| Sentinel | 90 | 52 | 75 | 1 |
| Shrieker | 96 | 38 | 86 | 13 |
| Wraith | 89 | 15 | 66 | 2 |
| Deliverator | 83 | 9 | 60 | 7 |

By chance alone 25 % would be won. The rivals are the single race's, and four races even out its luck: who wins most of them wins nearly every cup, and who wins few hardly any. So against the original's opponents a cup is as hard as its driver is unsteady, and against the smart ones it is something to work for. Nobody has driven these cups yet; the drivers above are no people.

Before the last race somebody else than the leader could still win 78 % of all these cups, with 5, 3, 1, 0 it would be 67 %. The last race changed the winner in 23 %, and decided between equal points in 8 %, against 13 % with 3, 2, 1, 0.

## 5. Tests

- **Whole cups:** some driven by the trials' good driver in the player's place until one is won, which is given out to be kept once and with its car; one with every race given up, which is lost. Nothing else is kept, and the campaign is the same to the byte.
- **Leaving:** Escape asks, "no" changes nothing, "yes" brings other circuits; in between the car and the single race cannot be chosen.
- **The rules:** the circuits, equal points, the last place for who gives up.
- **The file:** none, a whole one, a broken one.
- **By eye:** all pages at 2560x1600.
