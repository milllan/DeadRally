# Smart opponents: design

- **Date:** 2026-12-30
- **Status:** built for issue #63; the aim is the owner's ("smarter opponents sounds good as long as its optional"), the decisions of section 3 were taken while building it.
- **Scope:** beyond the original, after its [opponents' driving](2026-10-06-m5-race-rest-design.md): a second way for the opponents to drive, which the player chooses. Off at the start, and never as the Windows version.

## 1. Goal

Who knows the game well beats the original's opponents by driving alone. With this on they put up a fight: they drive a line, brake for bends, use the turbo on straights, get round what lies in the way and shoot when it hits. They do not cheat, and a campaign can still be won from the last place with the first car.

## 2. What it is

1. **The choice:** a row of the Start Racing menu, "Opponents: Original" or "Opponents: Smart", with HD and without. Enter, Left and Right change it. It counts from the next race; one under way stays as it is. `smart_opponents` in `config.toml` keeps it, `-smartopponents` and `-nosmartopponents` choose for one start.
2. **The race says so:** "SMART OPPONENTS" at the top of the view while the lights count down. A Quick Race with other rules or on a wet road says those there instead; its page has named the opponents before.
3. **Off, everything is the original's,** tick by tick with `rand()`: the driving in `race/ai.rs` is not changed, and nothing else draws a random number.
4. **The Adversary** drives as ever, and the practice has no opponents.

## 3. Decisions taken while building

1. **The same cars.** A smart opponent only decides the keys it holds and how sharply it turns, never more sharply than its zone's table and its car allow the original's. Engine, tires, armour, turbo, ammunition and mines are the same (`crates/core/src/race/smart`).
2. **The line** (`line.rs`) is worked out once as a race loads: along the original's own guide map round the road's middle, then out to the road's edges to where it bends least. It knows the track, as a player does. What moves or lies on the track it sees within 120 pixels, which is no more than the original's view shows.
3. **Its driving** (`mod.rs`): it steers for a place on its line ahead, the further the faster it goes, by tapping the key as often as the bend needs instead of holding it: a held key makes the car slide. How fast it may be at each point follows from how sharply the car turns, worked backwards through what the brakes can do. A wall before that place brings it nearer. Held up, it goes back for 22 ticks; the original's lets go of the throttle for 100. What holds it up and what it does then is in `free.rs` (section 3.1).
4. **What is in the way** (`lane.rs`) is one rule: of nine lanes beside its line it takes the cheapest, cars it closes in on, mines and the mushroom counting against a lane, and a repair, ammunition or turbo it lacks for it.
5. **Shots and mines** (`weapons.rs`): it shoots when a shot would hit a car still racing, with no wall between, and drops a mine for a car close behind that follows in its track and comes nearer. Whose car it is makes no difference: they race each other as much as the player.
6. **Not all alike** (`driver.rs`): one number, from the place in the ranking (its square, so that only the first few are really good) and the game's difficulty (an easy game's drive about as fast as the original's), says how fast it takes bends, how near it keeps to the best line, how much turbo it keeps back, and how often it takes a stretch too fast. Which stretches those are is drawn once a race; what is a driver's own (a lane it likes, how bold it is in bends, how it saves its turbo) comes from its name and stays.
7. **`balance` falls away as a whole,** not only for who leads. The original gives an opponent behind the player 7 to 32 % more engine. That is a trick that can be noticed, and without it a good player does better from the last place, so the opponents may drive better instead. The field finishes about as close as the original's (section 4). So with this on nobody's engine changes in a race.
8. **The choice stands in Start Racing** and not in Configure: it is about the race, not the picture; Configure's page "HD Picture" exists only with HD, and is full.
9. **In the core the row is there only once the host offers the choice** (`Game::set_smart_opponents`), as with the stereo. So the menus' runs against the original stay as they are.

### 3.1 Coming free

1 January 2027, [issue #111](https://github.com/milllan/DeadRally/issues/111). An opponent counted as held up by its speed, and that is the speed the engine gives it, not how far it gets. Two cars that touch push each other, and as long as they touch the original lets neither of them steer. So an opponent that was turned off its way against another car stayed there: it could not turn, and its speed said that it drove. In one race of 540 the player's car, which never let go of the accelerator, pushed one along the edge of the track's picture into its corner, and the two stood there for the seven minutes until the race was given up.

Now an opponent that has faced the wrong way for 130 ticks (1.8 seconds) with its middle within 36 pixels of another car's, the two touching again at least every 45 ticks, goes back until it is clear of it, or for 90 ticks, and then 22 more for the room to turn. Three things were learnt by trying:

- **Not sooner.** After 60 ticks it was clear of the worst cases too, but most cars that touch come free by themselves within three seconds, and going back takes longer: more of them were held up for 3 seconds and more, 182 against 110 in the first half minute of 2160 races.
- **Not both.** Two opponents that go back from each other stay beside each other. So one that already goes back is left to it.
- **More patience with a wreck.** It does not push, and most get round it. Only who has pushed one along for twice as long goes back: that took up to 17 seconds.

In the corner itself little helps against a car that keeps pushing: the original puts a car that moves into another one back to where it was. So it has to be got away from before.

**Before and after,** 8640 Quick Races each on all 18 circuits with each of the six cars, half of them on a wet road and five seeds, with a plain driver in the player's car who never lets go of the accelerator and a very good one (1080 races a cell):

| | wins, % | the player wrecked, % | opponents wrecked, % | an opponent's race, s | the longest an opponent got nowhere, s |
|---|---|---|---|---|---|
| plain, laps | 16.6 → 16.9 | 22.8 → 22.8 | 2.0 → 2.0 | 99.2 → 99.1 | 401.7 → 6.2 |
| plain, knockout | 16.9 → 16.8 | 11.3 → 11.3 | 0.9 → 0.9 | 66.0 → 66.0 | 21.2 → 5.1 |
| plain, mine run | 8.1 → 8.1 | 13.2 → 13.3 | 0.1 → 0.1 | 100.7 → 100.7 | 6.9 → 6.6 |
| plain, last standing | 2.3 → 2.6 | 97.7 → 97.4 | 67.4 → 67.5 | 88.9 → 89.0 | 9.9 → 6.5 |
| good, laps | 43.1 → 43.0 | 6.8 → 6.9 | 8.5 → 8.5 | 96.0 → 96.1 | under 5 |
| good, knockout | 41.8 → 41.6 | 3.7 → 3.8 | 4.8 → 4.8 | 63.0 → 63.1 | under 5 |
| good, mine run | 37.0 → 37.2 | 0.6 → 0.6 | 0.3 → 0.3 | 102.3 → 102.3 | 5.8 → 5.7 |
| good, last standing | 40.9 → 41.0 | 59.1 → 59.0 | 80.3 → 80.3 | 82.0 → 82.0 | 10.5 → 5.8 |

"Got nowhere" is the time it took to get 100 pixels away from a place. More than 5 seconds that took an opponent 23 times in the 8640 races before, and 21 times after. What is left: 8 times a wreck it pushes along, 6 times another opponent, 2 times the player's car, 3 times a spin and the way back out of it, and 2 times a wall, all between 5 and 6.6 seconds and nearly all on the narrow circuits. It goes back like this in 2 of 100 races, and never side by side without touching. None of what is left is common or has a cause of its own, so nothing more was done. In the fields of a campaign (324 races) nothing changed either, and with the original's opponents every race is the same as before.


## 4. Measuring

`deadrally-headless races` runs races nobody plays (`crates/core/src/race/trials.rs`): the real race with the field the game's own sign-up gives a player of a rank, every car driven by the game. The same options give the same races. `--even` leaves out the original's `balance`, to compare the driving alone; `--player good` or `simple` puts a very good or a plain driver into the player's car; `--season N` plays whole campaigns with repairs, upgrades and new cars.

324 races of the original's opponents against 324 of the smart ones, the same fields: six seeds, 18 circuits, the easy race from rank 20, the medium from 10 and the hard from 3, all three difficulties, `--even`:

| | original | smart |
|---|---|---|
| a lap, s | 19.19 | 18.34 |
| at walls, % of the time | 0.23 | 0.07 |
| held up, % | 0.75 | 0.34 |
| at other cars, % | 1.16 | 0.24 |
| wrecked, % of the cars | 6.8 | 3.6 |
| damage at the end, % | 48 | 30 |
| behind the first at the end, s | 10.3 | 11.0 |
| shots a car, and hits among them | 331, 56 % | 175, 82 % |
| turbo, % of the time | 5.4 | 6.9 |
| from left to right at once, in 1000 ticks | 98 | 20 |

They are faster on each of the 18 circuits, by 0.5 to 12 % over all three difficulties and by 3.0 to 13.6 % in medium and hard games. In an easy game they lap as fast as the original's: made faster there, the campaigns below stalled in the middle of the ranking.

**For the player**, over 324 races each, the original's opponents with their `balance`, the mean place of a very good driver (`good`) and of a plain one (`simple`):

| | good, original | good, smart | simple, original | simple, smart |
|---|---|---|---|---|
| easy race from rank 20 | 3.10 | 2.85 | 3.36 | 3.44 |
| medium race from rank 10 | 2.19 | 2.60 | 2.88 | 2.94 |
| hard race from rank 3 | 1.73 | 1.94 | 2.70 | 2.49 |

**Whole campaigns** of at most 140 races, the very good driver from the last place with the first car, repairing and buying by simple rules, four of each difficulty:

| | original | smart |
|---|---|---|
| easy game | leads in all four, after 65, 69, 72 and 83 races | leads in three, after 49, 61 and 101 races; among the first five in the fourth |
| medium game | leads in none; among the first ten in two, broke after 4 races in the other two | leads in none; among the first ten in two, broke after 38 and 43 races in the other two |
| hard game | broke after 7 to 10 races | broke after 8 to 12 races |

So an easy campaign can be won against them, about as fast as against the original's or slower. That driver wins a medium or a hard one against neither, so for those this only says that the two are about as hard for it. It has no mines or spikes, takes no loans and never loads a saved game, all of which a player does.

**Time:** a tick of a race takes as long as before (median 0.45 ms, no difference that can be measured), and a race loads about 30 ms later, for the line.

## 5. Tests

- **Off:** all manifests of the runs against the original, unchanged; and a race with the choice offered but not taken is the one without it, tick by tick with `rand()`.
- **On:** faster round three different circuits than the original's in the same cars, every car home; the same race each time, and with HD too.
- **The drivers:** the better ranked are better; a driver is the same whatever the race's luck.
- **Weapons:** no shot beside, too far, backwards, into a wall or at a wreck; no mine for who falls back or drives elsewhere.
- **The row:** only when offered, never as the Windows version, beside the practice's; its keys; the file.
