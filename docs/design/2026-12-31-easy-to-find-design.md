# What is there is easy to find: design

- **Date:** 2026-12-31
- **Status:** built for issue #103; the aim is the owner's, the decisions of section 2 were taken while building it.
- **Scope:** beyond the original, in HD games: DeadRally's own keys, rules and pages are told where a player looks for them.

## 1. Goal

What is not found is not played. A player who has not read the README finds the keys, understands the rules and knows what a cup's last race is about.

## 2. Decisions

1. **The help's page** (`race/help/hd_keys.rs`) is between the original's keys and its tips, on the keys' own picture, in its letters, columns and dots. The original's two pages are the same to the pixel. It has only the keys that do something in this race: Backspace and G in a practice, T in the others. One that is the player's control is not on it, but for K, in whose place F6 stands. The F keys are the frontend's, which takes them before the race sees them, so they are always there.
2. **The host asks for it** (`Game::set_hd_help`), as for the races without a campaign: most of its keys are the host's. Off in the core and `deadrally-headless`, without HD and as the Windows version.
3. **The practice's row** keeps its name, which is as short as the original's. The line at the foot says "medals".
4. **The Quick Race's page** has the drivers and their cars on the left before a race and the rules on the right, in the place of four empty columns. The box right of the snapshot is the same for all rules: laps, weapons, opponents, sky. How it is won is said once, under the rules' name, with a line more when the road is wet. After a race the table is as before. The boxes of the keys are as wide as these columns, which gives the cup's room for "CUP OF ORDINARY RACES".
5. **The last car standing** says "FIGHT / HEALTH DRAINS" as soon as nothing else is said, and whole: a wreck told meanwhile has its place, and it begins again after. "DRIVE ON" waits for it, three seconds at most and as long again for a wreck told before.
6. **What wins the cup** (`cup/chance.rs`) is not a set of rules about points. The 24 ways the last race can end are tried with the cup's own table, and the words are made from which of them win: for each place of the player what the others must do, places with the same words together. There are only four such needs in any cup: none, one driver in a place, two drivers in two places, one driver not in a place. It takes the place of the line on equal points, which it takes into account.
7. **Three standings in four** take one or two lines of text. The longest, one in a hundred, take four, for which there is just room.
8. **Configure:** the page "HD Picture" has a ninth row, "Map". It begins a row higher and ends where it did; Define Keyboard has nine rows in the original too. The sky did not fit there as well. It is on the page "Game", in the row that was "Changing Sky": both are one choice, "Day" to "Storm" and "Changing". So no row was added there and none moved.
9. **The view in 3D** (1 January) is called that wherever its key stands, in the list ("V 3D OFF", "V 3D CHASE") and on the help's page ("VIEWS IN 3D"): "VIEW ABOVE" and "TILTED/CHASE/BONNET" say it only to who knows it. The cameras' names come with the note once V is pressed. Configure has no room for a row, so the sentence on the row "HD Picture" names the key, but not to a player who drives with V.

## 3. Tests

- **The cup:** all 1444 standings there can be before the last race, each with the 24 ways that ends. The sentence is read back as a player reads it and has to be true for exactly those the cup's table gives to the player.
- **The drain:** a wreck at, before or while it is said, and a player who hides: it is always said whole.
- **The help:** the original's pages the same with the page and without; none without HD; K and M as the player's control.
- **Configure:** each new row both ways, and its sentences within their place.
- **By eye:** every page at full size.
