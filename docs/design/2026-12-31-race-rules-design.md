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
- Where: in the middle of the view's top, or as far left of it as the longest line needs to end before the start's lights and the end's flag, which come over it. On a 4:3 screen that is most of what is said, on a 16:10 one only the longest. The lines of one telling move together; a lap's time is narrow enough to stay.

## 3. Decisions

1. **The first lap is free.** The issue has the first car out as the leader begins the second lap. The player starts last, and a very good driver was then out after 25 seconds in 21 to 38 % of the races against the original's opponents. With a free lap that is 13 to 27 %, and the race is as long as an ordinary one.
2. **A rule is a part of the race's set-up,** the original's by default (`crates/core/src/race/rules.rs`). A cup is of ordinary races whatever the page has. The rule is kept as the circuit and the car are, until the game is closed.
3. **Who is out stays out:** they pick nothing up, which in the original can repair a wreck.
4. **The smart opponents** know the rules a little. In danger they spend the turbo they keep. In a mine run they lay the six over the whole race, also with nobody behind; before that 10 of the 24 were laid. In the last car standing one with nobody ahead for a good piece of the road slows down until the others are there. Without that they drove apart, others took only half of the health a car lost, and 2 to 7 % of the races ended with a wreck instead of with the clock. The original's opponents are not changed.
5. **The beeps** are the start lights' own sound, at three pitches, on a channel no other sound of a race has.
6. **Nobody lasts by hiding.** A car that stood against a wall away from the others won a last car standing in the first try in the real game. So who passes no zone for 12 seconds loses 5 % of their health a second until they do; the player is told after 8.
7. **"Most wanted" is not built:** the fastest hunter would be past the player in ten seconds and cannot shoot back.

## 4. How they come out

`deadrally-headless races --quick --rules knockout` (`mines`, `last`, and `laps` for the ordinary race): on each of the 18 circuits with each car, ten races for the knockout and five for the others, nobody playing. How many the player wins, driven by a very good driver (`good`) or by a plain one that follows the road's middle without turbo, mines or guns (`simple`); in brackets how often the car is wrecked. The ranges are over the six cars.

**Knockout**

| | good, original | simple, original | good, smart | simple, smart |
|---|---|---|---|---|
| Vagabond | 51 % (0) | 48 % (1) | 51 % (0) | 12 % (0) |
| Dervish | 66 % (2) | 40 % (8) | 50 % (2) | 13 % (11) |
| Sentinel | 61 % (2) | 45 % (6) | 59 % (3) | 5 % (11) |
| Shrieker | 66 % (5) | 37 % (14) | 64 % (7) | 24 % (21) |
| Wraith | 58 % (7) | 18 % (22) | 52 % (6) | 8 % (19) |
| Deliverator | 50 % (12) | 14 % (32) | 51 % (7) | 14 % (19) |
| A race, seconds | 61 to 101 | 67 to 102 | 64 to 93 | 65 to 95 |
| Wrecked by others in a race | 0.0 to 1.1 | 0.0 to 0.5 | 0.0 to 0.4 | 0.0 to 0.3 |
| Most won by one driver, % | 50 to 66 | 37 to 68 | 50 to 64 | 34 to 87 |

**Mine run**

| | good, original | simple, original | good, smart | simple, smart |
|---|---|---|---|---|
| Vagabond | 64 % (0) | 34 % (38) | 43 % (0) | 4 % (38) |
| Dervish | 68 % (10) | 23 % (58) | 37 % (0) | 3 % (39) |
| Sentinel | 53 % (0) | 22 % (18) | 46 % (0) | 1 % (8) |
| Shrieker | 54 % (4) | 36 % (13) | 62 % (0) | 1 % (1) |
| Wraith | 33 % (0) | 7 % (21) | 59 % (0) | 0 % (1) |
| Deliverator | 31 % (1) | 10 % (4) | 36 % (0) | 0 % (4) |
| A race, seconds | 94 to 120 | 92 to 122 | 90 to 118 | 91 to 116 |
| Wrecked by others in a race | 0.1 to 1.0 | 0.1 to 1.0 | 0.0 to 0.0 | 0.0 to 0.4 |
| Most won by one driver, % | 47 to 68 | 31 to 82 | 46 to 62 | 40 to 88 |
| Health a car loses to others, % | 45 to 71 | 45 to 71 | 21 to 33 | 24 to 35 |

**Last car standing**

| | good, original | simple, original | good, smart | simple, smart |
|---|---|---|---|---|
| Vagabond | 84 % | 17 % | 47 % | 3 % |
| Dervish | 82 % | 28 % | 29 % | 1 % |
| Sentinel | 83 % | 22 % | 46 % | 0 % |
| Shrieker | 72 % | 23 % | 44 % | 1 % |
| Wraith | 57 % | 11 % | 46 % | 2 % |
| Deliverator | 54 % | 8 % | 50 % | 2 % |
| A race, seconds | 69 to 87 | 79 to 92 | 89 to 112 | 80 to 114 |
| Wrecked by others in a race | 1.3 to 2.2 | 0.9 to 1.7 | 0.7 to 1.7 | 0.9 to 2.0 |
| Most won by one driver, % | 54 to 84 | 29 to 49 | 37 to 50 | 43 to 71 |
| Health a car loses to others, % | 73 to 83 | 71 to 83 | 52 to 73 | 53 to 80 |
| Health a car loses by itself, % | 8 to 20 | 13 to 26 | 19 to 43 | 14 to 42 |
| Races ended by a wreck, % | 26 to 50 | 18 to 31 | 6 to 26 | 13 to 39 |

By chance alone 25 % would be won. What that says:

- **Knockout:** the good driver is the first one out in 13 to 27 % of the races against the original's opponents and in 2 to 12 % against the smart ones.
- **Mine run:** a car loses a quarter of its health against the smart opponents, and half of it and more against the original's. The road does not close: nearly always the cars come home within some seconds of each other. In a few races one of the original's opponents was held up for minutes; the player is home by then.
- **Last car standing:** it always ends, 25 to 151 seconds after the start. They do meet: there are hundreds of hits in a race, and others take most of the health a car loses. Against the smart opponents most races end by the clock, which takes whom the shots have left the least. The plain driver never shoots, so it hardly wins against them.

Nobody has driven these races yet; the drivers above are no people.

## 5. Tests

- **Whole races** by each rule against both kinds of opponents: they end, with one winner; the knockout loses one car a lap from the second on, the last one, and their place stays theirs.
- **Out at once:** the box is there within 300 ticks while the others still race.
- **The page:** R steps through four pages, the choice is kept, and the cup's page and races are the same with all.
- **No change without a rule:** all manifests of the original's races.
- **By eye:** the pages, the danger, the end and the winner at 2560x1600, on the sharp and the new panel and in the original's picture; the beeps in the sound the game gives out.
