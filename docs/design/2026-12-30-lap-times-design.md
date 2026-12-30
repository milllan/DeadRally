# Lap times in races: design

- **Date:** 2026-12-30
- **Status:** built for issue #61; the aim is the owner's, the decisions of section 3 were taken while building it.
- **Scope:** beyond the original, after the [practice](2026-12-28-practice-design.md) and the [personal best](2026-10-13-personal-best-design.md): a race of the campaign shows each lap's time and its gap to the best, and the results say what was a new personal best. Only in HD games, never as the Windows version.

## 1. Goal

Even a race for third place can end with something won: the player sees at each line how the lap was, and after the race what they have beaten and by how much.

## 2. What it is

1. **In the race:** as the player ends a lap, its time and under it the gap to the best, green or red, at the top middle of the track's view for 210 ticks, exactly as in a practice. The last lap too.
2. **The best** is the game's personal best lap on this circuit with this car, then the best of this race once that is better. Practice laps do not count: an empty track is easier. Without any best only the time shows.
3. **On the results,** on "Your statistics": "NEW BEST -0.38" under the race's time and under the best lap, each when it beat the player's best before the race.
4. **On and off:** the lap times are on by default in the real game, with a row on Configure's page "HD Picture" and `lap_times` in `config.toml`, and count from the next race on. The words on the results always come in an HD game.

## 3. Decisions taken while building

1. **One code for the practice and the race.** What tells the player something at the top of the view (`crates/core/src/race/told.rs`, and `race/hd/lap_end.rs` for the HD picture) was the practice's and is now both's. A race adds only which best it compares with (`race/lap_times.rs`).
2. **A lap is over when the race's own timing says so:** its clock starts again. The car's count of laps does not change on the last one. So the lap of a player who finishes after the winner shows too.
3. **What the original writes there.** Its calls (the last lap, a record, being lapped) are only heard, and it has no "wrong way". The start's lights and the chequered flag are right of the lap's end, also on a 4:3 screen, the small board left of it, and the race-over box starts 36 rows lower; the player's place is on the status bar. A race without weapons shows the last lap's time on the bar for the same 210 ticks, as a practice does: both stay. Only what a pick-up gave ("$500", "20%") floats over the track and can come there. While it does, the lap's end is not drawn. Each picture decides that for itself, since the HD one's view can be elsewhere.
4. **The gap in the race and the one on the results can differ.** In the race a lap is compared with the best so far, the race's own included; the results compare the whole race with what was the best before it.
5. **A first time says nothing.** There is nothing it is better than, and the results stay the original's.
6. **The word stands under its time, not beside it.** The box has 80 pixels between "Race time" and its colon, and 14 right of the time; "NEW BEST -0.38" takes 126 in the smallest of the menus' fonts that has it. In two lines beside the time it was cramped. So the race's rows above it go up by 7 lines for each such word, into the gap of 40 over the race's heading, and stay where they are without one. A gain of an hour still fits. The circuit's record keeps its row and its words, "Best lap ever".
7. **The page "HD Picture"** has seven rows now. It stands exactly where Configure does with its row for the page, so nothing of either is left on the other.

## 4. Tests

- **The race with and without them:** the same race, `rand()` and sound at every tick; both pictures differ for 210 ticks at the end of each of the four laps, and only at the top middle of the view.
- **The best** before the race, then the race's own; a note of the original's in the way, in both pictures.
- **The results** for a slower best lap, a slower race, both, none before, better ones before, and without HD.
- **The sharp results** beside the same in the original's letters, with a gain of most of an hour.
- **The setting:** its row both ways, its key in the file, on until it is turned off.
