# All medals on one page: design

- **Date:** 2026-12-31
- **Status:** built for issue #96, with the word on who won a Quick Race; the aim is the owner's, the decisions of section 3 were taken while building it.
- **Since then:** a diamond marks [today's drive](2026-12-31-today-design.md), where T goes.
- **Scope:** beyond the original, in HD games, after the [medals](2026-12-30-medals-design.md) and the way to the next gold ([races without a campaign](2026-12-31-quick-race-design.md), 2.4).

## 1. Goal

There are 114 golds, 19 circuits by 6 cars, and the practice's page shows one place at a time. One page shows them all, and leads from one gold to the next.

## 2. What it is

1. **The way in:** M on the practice's page, which says so at the top right. Escape goes back to that page as it was left.
2. **The table:** a row for each circuit in the pages' order and the Arena, a column for each car as it is sold. A place is a plate of gold, silver or bronze, or a dark one. Over the names is the count of golds, under the table the golds with each car and the [cups](2026-12-31-cup-design.md) won with it.
3. **The keys:** the arrows move a white frame, round every edge. Enter drives the place at once, and leaving the practice comes back to the table. N goes to the nearest gold still missing.
4. **On the right** the place chosen: its circuit and car, the three times, the best lap, its medal and what is missing to gold. Under it the nearest gold of all, with the blue mark it has in the table.
5. **One more gold:** a lap that wins the place's gold says "GOLD WON!" as the player comes back, and the frame is on the nearest one still missing, so Enter drives that. Without a gold the frame stays, and Enter tries again.
6. **The Quick Race:** after a race lost the page names who won ("LIZ ARDEN WON"). The next one on the same circuit in the same car says "YOU BEAT LIZ ARDEN" or "LIZ ARDEN AGAIN".

## 3. Decisions

1. **Plates, not discs or letters.** Three ways were compared in the menus' pictures at 640x480 and at twice that: the letters G, S and B with a dash for none; round medals in dark places; and the whole place in the medal's metal. Letters have to be read one by one. Discs look most like medals, but are 12 pixels wide at 640x480, and gold and bronze are near each other there. The plates show at once where a row or a column has gaps. The times on the right have the same plates beside their names, which is the key to them.
2. **The mark of the nearest is blue,** which no medal is. An orange one that pulses, as the original's lit rows do, was lost between gold and bronze.
3. **The cars as sold, not the player's own.** Their times never change, and the golds and N on the practice's page are theirs too. From the player's own car M leads to the same car as sold.
4. **Three letters for a car** in the headings: there is no room for DELIVERATOR six times. The car chosen is on the right with its name and picture.
5. **The nearest** is by hundredths, over all cars, by the same rule as N on the practice's page. A place never driven comes after all that are, so without any lap it is the first.
6. **The frame jumps after a gold** and not at other times. Who has the gold has no reason to stay; who has not wants to try again.
7. **Nothing new is kept.** All of it is in `practice.dat` and `cups.dat`, and since the Four Seasons Cup in `seasons.dat`, whose cups count with the others here.
8. **The one to beat in a Quick Race** stays the same until beaten, also when another wins meanwhile, and is forgotten with another circuit or car as soon as a race there is over, and when the game is closed. It says nothing of a race left with Escape, which has no result, or in a cup, which has a table.

## 4. Tests

- **There and back:** M, the arrows round the edges, the Arena, Enter and back to the table, Escape to the page as it was.
- **One more gold:** the frame jumps for a gold just won, not for a lap too slow or a gold had before.
- **Who is to be beaten** until when.
- **By eye:** the page with no medals, some and nearly all, at 640x480 and sharp, and in the real game.
