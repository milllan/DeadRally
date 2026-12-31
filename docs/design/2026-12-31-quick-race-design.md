# Races without a campaign: design

- **Date:** 2026-12-31
- **Status:** built for issue #84; the aim is the owner's, the decisions of section 3 were taken while building it.
- **Since then:** C on the page leads to a [cup](2026-12-31-cup-design.md) of four of these races, and the keys at the page's foot are in boxes.
  R there steps through [other rules](2026-12-31-race-rules-design.md), and S through [the skies](2026-12-31-wet-road-design.md); the keys are in two rows, as on the cup's page.
- **Scope:** beyond the original, in HD games, after the [practice](2026-12-28-practice-design.md) and its [medals](2026-12-30-medals-design.md): a race with guns at once, the practice without a campaign, and the way to the next gold.

## 1. Goal

Five minutes of the game without a campaign: any circuit, any of the six cars, three armed opponents who are a match for it, and again with one key. The campaign, if there is one, knows nothing of it.

## 2. What it is

1. **"Quick Race"** is the main menu's second row. Its page is of the personal best's kind: Left and Right choose the circuit, Up and Down the car, Enter races, Escape goes back. It is the results' page too: after a race the same page has the player's place, and everybody's time and best lap in the order they came home; Enter there races again, and an arrow chooses something else.
2. **The race** is the campaign's: guns, damage, pick-ups, wrecks, the pause, the help, all its keys, the stereo, the pause of a window left, the lap times. The opponents drive as "Opponents" in Start Racing says.
3. **The practice** has its row in Start Racing with and without a campaign. Without one there are the six cars as sold.
4. **The golds:** with a car as sold the practice's page says how many of the 19 the player has with it, which of the others is nearest and how much its best lap is too slow; N goes there.

## 3. Decisions

1. **The place is the "Multiplayer" row,** which nobody can choose in the Windows version. So no menu gets longer, every other row stays where it is, with "Continue" above them too, and from the start it is one key away. Start Racing has eight rows with a game on, and is about the campaign. The line at the foot has a sentence for it, the only one in the main menu.
2. **The host asks** (`Game::set_free_races`). `quick_race = false` in `config.toml` brings the grey row back and takes the practice without a campaign away. Off in the core and `deadrally-headless`; never without HD or as the Windows version, whose menus are the original's to the pixel.
3. **The six cars as sold,** also in a game: the player's own can have any upgrades, and there is no field that fits them all. It is the same race for everyone.
4. **Always the same three rivals for a car** (`crates/core/src/rivals.rs`): eighteen of the original's drivers, each in one field, so a player gets to know them, and "again" is a rematch. Duke Nukem stays at home, since his name makes any armour 2.2 times as strong. The player starts last. Nobody carries what the Underground Market sells.
5. **Easy, medium or hard race by the car,** as in a campaign: the laps, and how much the original's opponents are held back or helped. The two dearest have the medium one too: the hard one's six laps made them no better. Section 4 has the fields and how they were found.
6. **No money on the track,** since there is nobody to pay: ammunition lies in its place, and a repair in the big one's.
7. **No records:** no lap is called one, and the lap times' gap is to the race's own best lap.
8. **Everybody's times.** The original keeps the player's alone. `race/timing.rs` takes the others' by the same clock and changes nothing. The race ends for the player some seconds after they are home, or at once with the wreck; the others then drive on unseen, in the black before the page, so that the page has their times.
9. **Leaving with Escape** asks as in a race, and leads to the page without a result.
10. **Its own `rand()` and switches,** which go on from race to race of this start. The first race's seed is taken from the campaign's `rand()`, which is only looked at, and from when the player starts it.
11. **Quick:** the fades are half as long as the practice's, and a key cuts the way to black, the intro and the race's end short, as between the campaign's races. The countdown stays.
12. **Who drives without a campaign:** the player that "Continue" would go on with; or the last game's, ended since the start; or "PLAYER", in the colour every new licence begins with.
13. **The golds are for the cars as sold only,** as the player's own car has other times with each upgrade. They take the place of the game's personal bests on that page, which are of the player's own cars, and which the page still has with the own car. The nearest is the one with the fewest hundredths missing; a circuit never driven comes after all that are.

## 4. The fields

| Your car, as sold | Race | Cars set up as in | Rivals: car (engine, tires, armour), place in the ranking |
|---|---|---|---|
| Vagabond | easy, 4 laps | an easy game | Farmer Ted, Vagabond (1, 0, 0), 15; Bogus Bill, Vagabond (0, 1, 0), 10; Liz Arden, Vagabond (0, 1, 0), 6 |
| Dervish | easy, 4 laps | an easy game | Mic Dair, Vagabond (1, 2, 1), 16; Diesel Joe, Dervish (1, 0, 0), 11; Cher Stone, Dervish (0, 1, 0), 6 |
| Sentinel | medium, 5 laps | a medium game | Mori Sato, Dervish (2, 1, 1), 18; Iron John, Sentinel, 15; Suzy Stock, Sentinel (0, 1, 0), 12 |
| Shrieker | medium, 5 laps | a medium game | Greg Peck, Sentinel (2, 2, 2), 17; Dark Ryder, Shrieker, 13; Lee Vice, Shrieker, 9 |
| Wraith | medium, 5 laps | a medium game | Clint West, Shrieker (2, 2, 2), 16; Matt Miler, Wraith, 11; Mad Mac, Wraith, 6 |
| Deliverator | medium, 5 laps | a medium game | Nasty Nick, Wraith (2, 2, 2), 18; Jane Honda, Deliverator, 16; Sam Speed, Deliverator, 13 |

The place in the ranking counts for the smart opponents alone: how well they drive. So the cars were fitted to the original's opponents, and the places to the smart ones. The hard race would be 6 laps, and nobody in it is slowed down for leading.

**What came out** (`deadrally-headless races --quick --seeds 10`: ten races on each of the 18 circuits, 180 for each number, nobody playing): how often the player wins, with a very good driver in their car (`good`) and with a plain one that follows the road's middle without the turbo (`simple`), and in brackets how often the car is wrecked.

| | good, original | simple, original | good, smart | simple, smart |
|---|---|---|---|---|
| Vagabond | 56 % (0) | 55 % (3) | 47 % (0) | 11 % (2) |
| Dervish | 75 % (3) | 47 % (18) | 51 % (4) | 9 % (11) |
| Sentinel | 71 % (3) | 42 % (15) | 62 % (7) | 7 % (23) |
| Shrieker | 78 % (7) | 41 % (24) | 68 % (7) | 22 % (37) |
| Wraith | 68 % (9) | 24 % (38) | 54 % (8) | 9 % (41) |
| Deliverator | 58 % (16) | 17 % (49) | 50 % (12) | 16 % (37) |

By chance alone 25 % would be won. A race takes 75 to 110 seconds, and the good driver is at the end 0.1 to 1.1 seconds behind the winner in the mean, its own wins as 0. Against the original's opponents both drivers win the Vagabond's race as often: they wait for who falls behind and catch up with who leads, and its gun hardly hurts anybody, so it is decided on the last metres. Nobody has driven these races yet; the drivers above are no people.

## 5. Tests

- **No trace:** a race to its end, one given up, a window left and a wreck, each begun without a game, with one from its shop, and with one between two races, after a sign-up, a race and its results: everything of the campaign with `rand()` and `dr.cfg` is the same, and nothing is given out to be saved, no practice lap either.
- **Again:** one key, the same car on the same grid, another race; the choice is kept.
- **The rivals:** a very good driver wins some races with each car and loses some, and a plain one fewer.
- **The menus:** the row and its sentence; the original's menu without HD, as the Windows version and when it is not asked for; the pages sharp and in the original's letters; the practice before, in and after a game.
- **The golds:** which is the nearest; N goes there, and is no key with the player's own car.
- **By eye:** the pages and the race at 2560x1600.
