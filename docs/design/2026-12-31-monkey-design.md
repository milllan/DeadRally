# A machine that presses keys: design

- **Date:** 2026-12-31
- **Status:** built; what it found is in the pull request.
- **Scope:** `deadrally-headless monkey`, a tool to look for faults. The game is as it was, but for what it found.

## 1. Goal

In three days some forty changes went in, each tested by itself. This crosses them: a real HD game with all of DeadRally's settings on, played by random keys, faster than real time and for as long as one likes. The build has its overflow checks on, so a wrong sum stops the game, for a player as for the monkey.

## 2. How it plays

`crates/headless/src/monkey.rs` and the folder beside it.

1. **It is a frontend** (`host.rs`) that starts the game as `crates/deadrally/src/main.rs` does, in the same order, keeps its files in memory, sends the keys F6 to F11 where the app does, tells the window's shape before each tick, starts the game again when it is left, and takes the sound. It draws a frame about once in 50 ticks, at any moment between two, turns it into colours and works out where the list of keys and a note lie over it: all of the drawing but SDL's. The app's threads that help to paint are one here that does the pieces from the last to the first.
2. **The hand** (`hand.rs`) sees the screen's name. In the menus it presses the keys that do something there, at five paces, one in twenty times two in a tick, one in 25 held long enough to repeat; on the pages of the practice, the Quick Race and the cups more of theirs; in the shop now and then a word it knows; and from the main menu it often goes straight to the Quick Race, the practice or the campaign. Half the races are driven by `Game::drive_player` to their end, the others by random steering or by nobody and given up some time. All the while there is anything at any moment: any key the game has, the gamepad, the window left, another window, another day, and the game started again with a setting or two turned and one of its files gone, cut short, as an older version wrote it, or back. Every third run is a calm one, whose races are all driven to their end and where little else happens, so that laps, cups and the campaign's end come about.
3. **V is left out:** the 3D view is drawn by the graphics chip, and `crates/hunt3d` has the monkey play with it ([design](2027-01-01-3d-hunt-design.md)).
4. **Where it starts** (`campaigns.rs`) goes by the seed: each car, six stages of a campaign from none to one that leads and one with ten million dollars, each sky; and every other time slots full of other campaigns, some cut short, practice laps everywhere, cups, and a `dr.cfg` with controls on any key.
5. **The same seed is the same run.** It has its own random numbers, and nothing goes by the clock.

## 3. What must hold

After each tick (`rules.rs`):

1. No panic, and no tick that takes minutes.
2. Money, points and ranks change only on the screens that may do that: a race's end, the results, the shop, the market, what they lead to, and where a game begins, is loaded or ends.
3. A practice, a Quick Race and a cup leave all of the campaign as it was, its `rand()` and `dr.cfg` too (`Game::campaign_trace`), after each tick and not only at their end.
4. A race the computer drives is over within seven minutes, boxes not counted.
5. From any moment Escape alone leads to the main menu. Where it is no answer the monkey gives one: Y to the box it opens in a race, Enter to an offer after the sign-up and to the paint, as in the original, and yes to leaving a cup.
6. A game that is saved is loaded by another start of the game, through its menus, and is the same campaign of the same difficulty; the other files read back as they were written.
7. A frame has all its pixels and the shape of its race or its window.
8. What lies over the picture is inside it, in any window.
9. Every fourth run is played again with its races without HD: each race's cars, numbers and `rand()`, its own outside the campaign too, and the campaign, are the same after each tick. In both the help has no page of HD keys, as another page to turn makes other keys of those after it.
10. Another fourth is played again with nobody to help with the pictures: each frame is the same to the last bit.

## 4. What it tells

The seed, the tick, the rule or the place of the panic, and a list of acts that still does it, in a file `--keys` plays again. The list is made shorter by leaving out first all acts of a kind, then ever smaller parts, then time between them, for at most twenty minutes; and only for the first of the same fault. At the end there are counts of what was played.

```
deadrally-headless monkey --seeds 48 --jobs 12          # so many runs of 14 minutes of play
deadrally-headless monkey --minutes 60 --seed 5000 --jobs 12
deadrally-headless monkey --seed 1009 --keys captures/monkey/seed-1009.keys
```

New in the core are `Game::screen_trace`, which screen it is and whether a race is over, for the rules; and `Game::drive_player` drives in a practice and against the original's opponents and the Adversary too.

To see that the rules see anything, three faults were put in on purpose: a practice that moves the campaign's `rand()`, an automatic save without one of its fields, and an HD race with a `rand()` more. Each was found within a dozen runs of six minutes of play.

## 5. What it does not see

What a picture looks like and what is heard, only that they are there and of the right size; SDL, the window, the config file and the snapshots; the original's own faults, which stay; and whether a race is a good one.
