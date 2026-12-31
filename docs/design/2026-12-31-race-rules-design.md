# Other rules for a Quick Race: design

- **Date:** 2026-12-31
- **Status:** built for issue #94; the rules and their order are the council's, the decisions of section 3 were taken while building it.
- **Scope:** beyond the original, in HD games, after the [Quick Race](2026-12-31-quick-race-design.md) and the [cup](2026-12-31-cup-design.md): the same page, circuits, cars and rivals, but another way to win.

## 1. Goal

Three more races on roads the player knows, each with a question of its own: who is last, where are the mines, who is left.

## 2. The rules

R on the Quick Race's page steps through them. The box right of the snapshot says what the race is, and after it the rule stands under the place.

1. **Knockout.** Four start. The first lap is free; each time the leader ends another, the last car still running is out. With two left the first over the line wins. A car wrecked in a lap is the one that is out in it, and then nobody is at the line.
2. **Mine run.** The Quick Race's laps and finish, with six mines for everybody and no ammunition. Where that would lie as a pick-up there is turbo.
3. **Last car standing.** No finish line: the last car still running wins. Full ammunition and two mines each, a quarter of the bar more with each lap, and ammunition in the place of every repair. After a minute, counted down from ten, every car loses 1 % of its health a second. The places on the boards are by health.

**What is said and shown**

- Who is in danger in the knockout, in the last quarter of the leader's lap: a red frame that comes and goes round their board, a red ring round them on the map, and three falling beeps. If it is the player, the top of the view says "LAST - OUT AT THE LINE".
- Who is out: "FARMER TED OUT", or "WRECKED". The car blinks for a second and a half, as the original's pick-ups do before they go, and is gone. From the moment it is out nothing touches it. Its board is crossed out as a wreck's.
- The player's end: "YOU ARE OUT - YOU CAME 3RD" at once, and the box two seconds later. The others drive on unseen for the page, as in a Quick Race.

## 3. Decisions

1. **The first lap is free.** The issue has the first car out as the leader begins the second lap. The player starts last, and a very good driver was then out after 25 seconds in 21 to 38 % of the races against the original's opponents. With a free lap that is 13 to 27 %, and the race is as long as an ordinary one.
2. **A rule is a part of the race's set-up,** the original's by default (`crates/core/src/race/rules.rs`). A cup is of ordinary races whatever the page has. The rule is kept as the circuit and the car are, until the game is closed.
3. **Who is out stays out:** they pick nothing up, which in the original can repair a wreck.
4. **The smart opponents** know the rules a little. In danger they spend the turbo they keep. In a mine run they lay the six over the whole race, also with nobody behind; before that 10 of the 24 were laid. In the last car standing one with nobody ahead for a good piece of the road slows down until the others are there. Without that they drove apart, others took only half of the health a car lost, and 2 to 7 % of the races ended with a wreck instead of with the clock. The original's opponents are not changed.
5. **The beeps** are the start lights' own sound, at three pitches, on a channel no other sound of a race has.
6. **"Most wanted" is not built:** the fastest hunter would be past the player in ten seconds and cannot shoot back.

## 4. How they come out

RESULTS

## 5. Tests

- **Whole races** by each rule against both kinds of opponents: they end, with one winner; the knockout loses one car a lap from the second on, the last one, and their place stays theirs.
- **Out at once:** the box is there within 300 ticks while the others still race.
- **The page:** R steps through four pages, the choice is kept, and the cup's page and races are the same with all.
- **No change without a rule:** all manifests of the original's races.
- **By eye:** the pages, the danger, the end and the winner at 2560x1600, on all three panels and in the original's picture; the beeps in the sound the game gives out.
