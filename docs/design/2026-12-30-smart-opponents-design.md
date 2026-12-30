# Smart opponents: design

- **Date:** 2026-12-30
- **Status:** built for issue #63; the aim is the owner's ("smarter opponents sounds good as long as its optional"), the decisions of section 3 were taken while building it.
- **Scope:** beyond the original, after its [opponents' driving](2026-10-06-m5-race-rest-design.md): a second way for the opponents to drive, which the player chooses. Off at the start, and never as the Windows version.

## 1. Goal

Who knows the game well beats the original's opponents by driving alone. With this on they put up a fight: they drive a line, brake for bends, use the turbo on straights, get round what lies in the way and shoot when it hits. They do not cheat, and a campaign can still be won from the last place with the first car.

## 2. What it is

1. **The choice:** a row of the Start Racing menu, "Opponents: Original" or "Opponents: Smart", with HD and without. Enter, Left and Right change it. It counts from the next race; one under way stays as it is. `smart_opponents` in `config.toml` keeps it, `-smartopponents` and `-nosmartopponents` choose for one start.
2. **The race says so:** "SMART OPPONENTS" at the top of the view while the lights count down.
3. **Off, everything is the original's,** tick by tick with `rand()`: `race/ai.rs` is untouched and draws the only random numbers.
4. **The Adversary** drives as ever, and the practice has no opponents.

## 3. Decisions taken while building

1. **The same cars.** A smart opponent only decides the keys it holds and how sharply it turns, never more sharply than its zone's table and its car allow the original's. Engine, tires, armour, turbo, ammunition and mines are the same (`crates/core/src/race/smart`).
2. **The line** (`line.rs`) is worked out once as a race loads: along the original's own guide map round the road's middle, then out to the road's edges to where it bends least. It knows the track, as a player does. What moves or lies on the track it sees within 120 pixels, which is no more than the original's view shows.
3. **Its driving** (`mod.rs`): it steers for a place on its line ahead, the further the faster it goes, by tapping the key as often as the bend needs instead of holding it: a held key makes the car slide. How fast it may be at each point follows from how sharply the car turns, worked backwards through what the brakes can do. A wall before that place brings it nearer. Held up, it goes back for 22 ticks; the original's lets go of the throttle for 100.
4. **What is in the way** (`lane.rs`) is one rule: of nine lanes beside its line it takes the cheapest, cars it closes in on, mines and the mushroom counting against a lane, and a repair, ammunition or turbo it lacks for it.
5. **Shots and mines** (`weapons.rs`): it shoots when a shot would hit a car still racing, with no wall between, and drops a mine for a car close behind that follows in its track and comes nearer. Whose car it is makes no difference: they race each other as much as the player.
6. **Not all alike** (`driver.rs`): one number, from the place in the ranking (its square, so that only the first few are really good) and the game's difficulty, says how fast it takes bends, how near it keeps to the best line, how much turbo it keeps back, and how often it takes a stretch too fast. Which stretches those are is drawn once a race; what is a driver's own (a lane it likes, how bold it is in bends, how it saves its turbo) comes from its name and stays.
7. **`balance` falls away as a whole,** not only for who leads. The original gives an opponent behind the player 7 to 32 % more engine. With drivers this good that was the one thing that kept a good player from winning, and it is a trick that can be noticed. Races stay as close without it (section 4). So with this on nobody's engine changes in a race.
8. **The choice stands in Start Racing** and not in Configure: it is about the race, not the picture; Configure's page "HD Picture" exists only with HD, and is full.
9. **In the core the row is there only once the host offers the choice** (`Game::set_smart_opponents`), as with the stereo. So the menus' runs against the original stay as they are.

## 4. Measuring

`deadrally-headless races` runs races nobody plays (`crates/core/src/race/trials.rs`): the real race with the field the game's own sign-up gives a player of a rank, every car driven by the game. The same options give the same races. `--even` leaves out the original's `balance`, to compare the driving alone; `--player good` or `simple` puts a very good or a plain driver into the player's car; `--season N` plays whole campaigns with repairs, upgrades and new cars.

RESULTS

## 5. Tests

- **Off:** all manifests of the runs against the original, unchanged; and a race with the choice offered but not taken is the one without it, tick by tick with `rand()`.
- **On:** faster round three different circuits than the original's in the same cars, every car home; the same race each time, and with HD too.
- **The drivers:** the better ranked are better; a driver is the same whatever the race's luck.
- **Weapons:** no shot beside, too far, backwards, into a wall or at a wreck; no mine for who falls back or drives elsewhere.
- **The row:** only when offered, never as the Windows version, beside the practice's; its keys; the file.
