# What is at stake: design

- **Date:** 2026-12-31
- **Status:** built for issue #85; the aim is the owner's, the decisions were taken while building it.
- **Scope:** beyond the original, in HD games: the numbers the campaign's decisions hang on show where they are taken, on the sign-up, in a race with a contract and in the shop.

## 1. Goal

Which race to enter, whom to hunt and which car to buy decide a campaign. The game knows the numbers for each of them and tells some only afterwards: the points on the results, the trade-in after Enter. A player should see them while choosing, as if they had always stood there.

## 2. For all of it

1. **The numbers are the game's own.** Nothing is worked out a second time: the points are the table the results pay from, the trade-in is what the shop's offer names and its sale books.
2. **Only the picture.** The race, `rand()`, the money and the saved games are the same with it and without.
3. **On and off:** one row on Configure's page "Game", "Show Stakes", and `stakes` in `config.toml`. It is one idea in three places, so one switch, and that page had room; "HD Picture" is full. On by default in the real game, off in the core and `deadrally-headless` (`--stakes`), and never there without HD or as the Windows version.
4. **F11** shows the original's picture. In the menus that has the additions too, as it has the word on the practice and the sentences at the foot; in a race it is the original's to the pixel.
5. **In the original's letters,** in places it leaves empty. What does not fit there is left out.

## 3. The sign-up

1. **The points** of a race's first three places stand over its entries, "+10 +7 +4", as the results write them beside a driver's name. They are one row above the first entry and between the box's upper corners.
2. **What was tried** at full size: "POINTS 10-7-4" there ran over the corners; under the entries the fourth driver's name and the box's line were too near; beside the prize there is no room without moving the prize.
3. **The campaign's line,** "Race 13. 56 points to the leader. Best campaign: 41 races.", is the bottom panel's first. That is empty when a game starts, and after a race it repeats the panel's last line, the word on the keys, so nothing is lost. The numbers are white, as in the original's own texts.
4. **The race's number** counts as the Hall of Fame does: the races driven, and the one that comes. A round without a race does not count there either.
5. **Points to the leader** are to be level with them. Who is level reads "Level with the leader": the Adversary wants more than that.
6. **The best campaign** is the shortest in the Hall of Fame under the player's name, in capitals or not, at the difficulty of this game. Without one the line ends before it.

## 4. The contract

1. **A gun's sight** in red stands on the board of the driver the hitman pays for, in the box of their place, right of the digit and under its "st". That corner is empty for all four places. A name has up to ten letters there and fills its row, and between the laps there is no room.
2. **Crossed out** in white as the car is a wreck, over the board's own cross, which ends beside it. The board's strokes say that the car is out, the sight's that the contract is done.
3. **Who it is** the race is told by the place on the grid, found as the books find it after the race. So it is right whatever the order of the boards, also when the player is not first on the grid.
4. **On all three panels.** For the original's boards and the sharp ones it is seven rows of the original's pixels, put into the HD picture's copy of the bar and made sharp with it; the new panel draws it as it draws its flag. The original's own picture, which F11 shows, knows nothing of it.
5. **Not on the small board** (TAB). It was tried there: between "DAMAGE" and the number there are seven columns, and a red sight in them, beside a red word, reads as something about the player's own car. That board names nobody.
