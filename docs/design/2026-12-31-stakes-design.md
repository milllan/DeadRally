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

## 5. The shop

1. **The line,** "Refund $1570, pay $930, left $8820", is the last of the car's text, which is empty for all six cars, as the price of the whole repair is the last of the repair's. "Refund" is the offer's own word for it.
2. **The three ways it goes:** a car that costs less than the refund says "$810 back" for "pay", and one the money is not enough for "short $180" for "left".
3. **What was tried** at full size: the panel's first line, as on the sign-up, is far from the car and its price; under the car's name the text lost the gap that tells its title.
4. **One line for the longest.** With five digits in each sum it would be wider than the box. The words then stand closer together, as far as it needs; for the sums up to some $10,000 they stand as the original's do.
5. **The same sum everywhere:** the line, the offer after Enter and the sale all ask `refund` and `due_for`. The refund is rounded down to tens there, after the worth's quarter was rounded up and the damage taken off.
6. **It follows the money.** The one thing that changes that while a car is chosen, but for buying one, are the original's cheat words; the line is written again after them.

## 6. Tests

- **The sign-up** beside the one without it, plus the expected words in the original's letters, is the same to the pixel: behind the leader, by one point and level; the campaigns of another difficulty and of another driver left out, the shortest of the player's own taken.
- **The contract** in five runs: the driver on each of the three boards shot to a wreck, another one shot instead, and a player in the middle of the grid. At every tick the same race, sound and campaign; on each panel nothing differs but round the mark; F11 shows the same picture. A deal turned down marks nobody.
- **The new panel** put together part by part is the one drawn at once, with a mark on a board.
- **The shop:** every car's line against what the money is after buying it, with a trade-in that is rounded twice; what is shown after that is the original's. The longest line stays in its box, and a cheat word changes it.
- **The setting:** its row, its sentence at the foot, its key in the file.
- **By eye** at 2560x1600, and in the real window.
