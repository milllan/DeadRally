# HD menus: design

- **Date:** 2026-12-28
- **Status:** built for issue #33; the decisions below were taken while building it.
- **Scope:** beyond the original, after the [HD races](2026-12-26-hd-races-design.md): with `-hd` the screens before and after a race are sharp too. Off by default.

## 1. Goal

The same menus, only sharper: beside the original at the same moment each is the same screen, with the same places, letters, colours, fades and timing. The game knows nothing of it: state, sound, `rand()`, saved games and `dr.cfg` are the same at every tick.

## 2. How it is built

1. **Every picture made sharp once, and drawn into a larger canvas** (`crates/core/src/large`). The menus draw all they show with a handful of operations of `Canvas`: a picture, a part of the background, a filled box, a copy of another canvas, the wipe's mask. In an HD game each canvas has a larger one beside it, and each operation does the same there with the sharp picture (`large/canvas.rs`). The original's 640x480 canvas is drawn as before. So the menus' code is as it was, but for five places that wrote pixels by hand or cut a picture up, which go through the canvas now.
2. **The other way** was to make the finished 640x480 picture sharp, where it has changed since the last tick, which is how the track is made. No menu code would have to know of it at all, and the letters came out as well as they do now. But it costs time when the player is looking: a popup changes 50,000 to 75,000 pixels at once, a new screen up to all 307,200, the Hall of Fame's wipe has new pixels in 35,000 pixels' neighbourhoods at each tick. At the 0.6 µs a pixel takes on the player's laptop at 1 GHz, a popup would take 40 ms or more, a new screen 180 and each tick of the wipe 20, where a tick has 14. Spread over ticks, a popup would open soft and get sharp while one looks at it. It would also have to guess, or be told, where the player's own cars go (section 3).
3. **How a picture is made sharp** (`crates/core/src/sharp`, `large/making.rs`). In the track's way ([HD races](2026-12-26-hd-races-design.md), 2.23): blended along the lines and edges that run through it, and elsewhere by a cubic that keeps each pixel's colour. The code is the same, moved to a place that fits both; it enlarges 2 or 4 times.
    - Blended along a line, the small ticks on the boxes' frames and the dots of a dithered shade were gone, which the menus are full of. So a pixel that stands out from both its neighbours on the line is drawn back to its own colour by as much as it does. A step in a slope is like one of its neighbours, and stays smoothed.
    - One palette entry a pixel. A difference in hue counts for twice one in brightness: with the track's measure white letters had cream edges.
4. **Soft edges** (`large/mixing.rs`). The big letters have no shades at their edges: cut hard they were stairs, where the finished picture made sharp had them smooth. So a picture with clear pixels keeps how much of each pixel is there, in eighths, and the entry that shows is the one between it and what is under it, from a table of all pairs. The canvas keeps what is under the edges too, since the menus draw some letters again and again over themselves ("yes" and "no" at each Left and Right): mixed with what the last time left, their edges would grow hard.
5. **The palette moves on its own in the menus**, unlike in a race (`large/shades.rs`): the lit rows pulse, the background's red turns to violet, the market fades everything but the title, and the cars, the player's row and the sign-up's line are in the drivers' colours. An entry that is near in colour now would shine out of its place then. So where the original has such an entry round a pixel, that pixel is shown only in the ramps the original has there. The pictures are made once, in one moment of the palette, and every fade, pulse and flash is as exact and costs as little as with the original's.
6. **Twice the size, 1280x960.** On a 2560x1600 screen the menus are 2133x1600, and the race's picture is 1280x800 for the same height. Side by side in that screen's own pixels, letters, frames and cars at 4 times look no better than at 2: a little harder, with a little more grain. At 4 times a tick took 8.9 ms (p95) and 23 at worst on the player's laptop, and the game's memory 364 MB against 172.
7. **When they are made.** `Game::sharpen_menus` lists them, 1641 pictures with 9.9 million pixels, and hands the list to the frontend, whose four threads make them while the intro runs (`MenuPictures::make_all`), in the order a player comes to them. The core starts no thread: a picture that is drawn before its turn is made then, and is the same. So a run without threads, as the tests are, shows the same pictures.
8. **What it does not cover.** The intro, the Adversary's animation and the end's are films of 320x200, a new picture with a new palette every few ticks: they stay as they are. The logos, the title, the credits, the end screen and the end's title and best ten are sharp, by the same code.

## 3. The player's own cars (issue #34)

`MenuPictures` finds the sharp picture for one of the original's by the original's own pixels. A larger picture takes its place if it is put into the list as that one's made picture before the threads start (`Listed::made`): palette indices, exactly twice as wide and high as the original's: 192x128 for the turning cars and the driver's box, 200x104 for the results' cars, which are 100x52. Then it shows wherever the menus draw the original's, turns, wipes and is covered by popups with it, and no menu has to know.

- The turning cars are `car_turning` (seven of 64 pictures), the one in the driver's box `side_cars`, those on the results `results.cars` (four of each, one a place).
- The original's have the box's grid behind the car and are drawn whole. `CARBAS2`, the empty box, has the same grid at the same place: a car with clear pixels has to be laid over that part of it, made sharp, first.
- The driver's colour is entries 64 to 95 in the shop and in the driver's box; on the results each place has its own 16, from 64, 80, 224 and 240 on. The rest should be steady entries (2.5): the greys 1 to 15 are.

## 4. Costs

On a Core i7-1260P, saving power at about 1 GHz, as it is when hot. `deadrally-headless bench --menus` plays at the game's speed: a new game to the sign-up, purchases, a new car and its paint in the shop, and the market there and back, each twice in turns with the original's menus. A tick and turning its frame into colours, in ms:

| | p50 | p95 | p99 | Longest |
|---|---|---|---|---|
| The original's menus | 0.25 to 0.37 | 0.41 to 0.78 | 0.50 to 1.10 | 1.4 to 3.0 |
| Sharp ones | 0.84 to 1.02 | 2.23 to 2.41 | 2.62 to 4.73 | 6.7 to 8.5 |

In one of the market's runs other work held the laptop up, with a tick of 14.3 ms in the sharp menus and one of 17.8 in the original's just before; three more runs of it had 6.4 to 8.6. The longest are the ticks that put a whole screen or a popup together.

- **Memory:** 169 MB at the most against 69 in the menus. The whole game in a race after them, with car pictures: 298 MB against 203.
- **Start:** the program is ready after 0.81 s against 0.78 (medians of six starts in turns at 2560x1600). The list itself takes 12 to 15 ms. The four threads then need 1.4 to 1.5 s, while the intro runs; the menu is 2.2 s away at the soonest.
- **The whole game** at 2560x1600: a changed frame takes 2.1 ms with its upload and presenting, against 0.8.

## 5. Tests

- **The same game and the same picture:** the main menu, the credits and the end screen, Configure, the Hall of Fame, the licence, the shop, the market, the offers, and the way into a race and out of it, each played with the original's menus and the sharp ones at once: the same sound, files and state at each tick, and on one tick in 37 no square of 8 pixels whose colour is off by more than 12 of 255. That found a player's row with red dots, and a title that faded with the market.
- **The pictures:** a tick on a line and a dot stay, a slope is straight and soft; an entry that moves on its own is only where the original has one; the same whenever they are made.
- **The canvas:** letters drawn again stay as they are; what runs past the right edge goes on in the next row; a copy keeps its picture; the wipe's mask.
- **The race** is not changed by the shared code: five HD frames, from the intro to the second lap, are the old build's to the last bit.
- **By eye:** all the screens, before and after. The pictures show the game's art, so they are not in the repository.
