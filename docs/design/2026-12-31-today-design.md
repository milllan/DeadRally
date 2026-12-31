# What Continue goes on with, and today's drive: design

- **Date:** 2026-12-31
- **Status:** built for issue #104; the aim is the owner's, the decisions were taken while building it.
- **Scope:** beyond the original, in HD games, after [Continue](2026-12-30-quick-start-design.md), [what is at stake](2026-12-31-stakes-design.md) and [the page with all medals](2026-12-31-medals-page-design.md).

## 1. Goal

The day after, a player remembers what they were fighting for; and with ten minutes there is one thing to try. Nothing asks them to come back: no streak, no currency, no word of it anywhere but on the practice's two pages, and nothing is lost by a day without it.

## 2. What Continue goes on with

1. **The line:** with "Continue" chosen the last line at the foot says "Dervish, rank 4, 12 races won, 23 points to the leader."; or "level with the leader", or "4 points ahead". The driver's name is on the row itself.
2. **From the very save:** Continue loads the automatic save, `DR.SG8`, and never another slot, so the line decodes that same file as it is shown (`Menu::autosave_file`). Nothing else is asked, and nothing kept beside it.
3. **A save with a number no game comes to** there (a rank past the twentieth, wins below none) has no line, but the original's word on the keys.
4. **One line, not two:** the line over it is empty at the start but has the news once a game has been played. The word on the keys gives its place up on DeadRally's other rows too, and the longest line fits that.
5. **"Show Stakes"** turns it off: it is what the sign-up's first line says, a menu earlier.

## 3. Today's drive

1. **What it is:** one medal, at one circuit with one car as it is sold.
2. **The practice's page** has it left of the title: "T: TODAY'S DRIVE" and under it "SILVER, BOGOTA, DER". T goes there, where the line is "SILVER IN 00:21.09"; Enter drives, as ever.
3. **The page with all medals** has a white diamond on its plate, which shows on any medal and beside the nearest gold's blue frame. T moves the frame there. The title is then "TODAY'S DRIVE", the diamond is also on the time to beat, and the line under the best lap is what is missing to that medal, not to the gold.
4. **Once won** the practice's page says "TODAY'S DRIVE: DONE", the other "TODAY: DONE", and there is no mark and no other drive that day. It is won by any lap that is good enough there, however the player came to it.
5. **With all 114 golds** there is nothing of it on either page.

## 4. Which one

`crates/core/src/medals/today.rs`. All lengths of time are in the unit the medals are made of: the room of a circuit, 100 % being what a plain driver loses there. Gold may take 25 %, silver 60 %, bronze 110 %.

1. **The next medal up:** where the player has a silver the gold, with a bronze the silver, with none the bronze; or, at a place never driven, the silver, if their usual lap with that car would win it. So a gold is offered only where they have the silver.
2. **What they can be expected to drive** there is their best lap at the place, or their usual one with that car if it is better or there is none: the middle one of their best laps with it on all circuits.
3. **Within reach** is a medal at most 35 % of the room away from that, as far as silver is from gold: 5 to 12 % of a lap, by the circuit.
4. **A car never driven** comes only for a bronze, and only on a circuit where they have a medal with the next cheaper or dearer car. The Vagabond's bronze is always within reach: it is for a clean lap in the slowest car. So who begins gets that.
5. **Of all within reach** the day chooses one, by a number mixed from it. If nothing is, the nearest; and never yesterday's place, unless it is the only one left.
6. **Laps in the player's own car do not count,** as on the page with all medals: its times change with each upgrade.

Sixty days in a row of three made-up players are a test, which prints them (`cargo test -p deadrally-core --lib sixty_days -- --nocapture`). What they are offered:

| | new, wins each | half way, wins every other | eight golds missing, wins one in ten |
|---|---|---|---|
| none to bronze | 41 | 29 | 0 |
| none to silver | 0 | 9 | 8 |
| bronze to silver | 15 | 13 | 3 |
| silver to gold | 4 | 9 | 49 |
| different places | 41 | 48 | 8 |

The new one begins in the Vagabond and the Dervish and is in the Shrieker after seven weeks.

## 5. The day

1. **The core reads no clock.** The host tells a number that is another each day (`Game::set_today`); without one, as at the start, there is no drive. The game's is the player's own date by their time zone, `deadrally-headless` has a fixed one with `--quick-race` and none without.
2. **It is chosen as the practice opens,** the first time that day, and stays. A choice made anew from day and laps would change with each medal won, so it is kept: `today.dat`, 15 bytes beside `practice.dat`. A lost or damaged one costs nothing, and gives no warning.
3. **Past midnight** the drive on the page stays; the next time the practice opens there is the new day's. The game tells the day once a second, so one left running for days has it too.
4. **`todays_drive = false`** in `config.toml` turns it off. It has no row in Configure, whose pages are full.

## 6. Tests

- **Sixty days** of each player: not won yet, never a gold without the silver, a new car only from the next one, another place each day. The last gold comes again until it is won; one lap far off is not built upon.
- **The same drive** after a restart with other medals won meanwhile; done once won; another on the next day, not before the practice opens again.
- **No day, or every gold:** both pages as they were, and T no key.
- **The line:** as the save has it, none for a damaged one; there from the first moment, gone on the next row, not without HD; within the original's place.
- **By eye:** the pages for a new player, one half way and one nearly done, sharp and in the original's letters, and in the real game.
