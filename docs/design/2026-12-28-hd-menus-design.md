# HD menus: design

- **Date:** 2026-12-28
- **Status:** built for issue #33, the wide menus (section 6) for issue #80; the decisions below were taken while building it.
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
8. **What it does not cover.** The intro, the Adversary's animation and the end's are films of 320x200, a new picture with a new palette every few ticks: they stayed as they were here, and are sharp since [the sharp films](2026-12-30-sharp-films-design.md). The logos, the title, the credits, the end screen and the end's title and best ten are sharp, by the same code.
9. **F11 shows the original's** (issue #38): each canvas still has the original's 640x480 picture, with the original's cars, and the frame gives that one out ([HD races](2026-12-26-hd-races-design.md), 2.26).

## 3. The player's own cars (issue #34)

With pictures of their own the cars one buys are the cars one drives. They come from the player's folder beside the race's sheets, one file a car (the README has the layout); DeadRally ships none.

1. **They take the place of made pictures** (`crates/core/src/large/cars.rs`). `MenuPictures` finds the sharp picture for one of the original's by the original's own pixels. So a car's picture is put into the list as the made one of the original's (`Listed::made`) before the threads start, and shows wherever the menus draw that one: it turns, wipes, fades and is covered by popups with it, and no menu knows. `Game::set_car_pictures` goes before `Game::sharpen_menus` for that.
2. **Twice as wide and high as the original's**, exactly: 192x128 for the turning cars (`car_turning`, six of 64 pictures) and the one in the driver's box (`side_cars`), and 200x104 for the results' (`results.cars`, 100x52, four of each car, one a place). The Adversary's car is in no menu.
3. **The grid behind a car is the original's.** Its pictures have the box in them and are drawn whole, so a car is laid over the empty box, made sharp, and shows it where it is clear. For the shop and the driver's box that is `CARBAS2` from its 16th row on, to the pixel. The results' box is nowhere without a car: its grid is the same every 8 columns, and the first 8 are free in all of the first car's picture, so they are repeated.
4. **The results show the standing car of the driver's box.** So do the original's: they are the same pictures, 2 or 3 pixels further right and 4 to 7 further up, by the car, with every two of the 32 entries of the driver's colour made one of the place's 16 (from 64, 80, 224 and 240 on). A file therefore has that car once, and the results' four are made from it.
5. **Entries.** The driver's colour is 64 to 95. The rest should be steady ones (2.5): the greys 1 to 15, the blues 34 to 47, the reds 48 to 63. A file that has others is not refused: they only change with the menus.
6. **The original's camera**, for who makes pictures. Measured from the wheels' middles in all 64 steps of four cars, 287 of them, to a third of a pixel: 10.2 degrees above the car, 6.5 metres from its middle where the Dervish's wheelbase is 2.6, a lens of 102 pixels at a metre's distance for the 96 of a picture's width, the car's middle in the picture's. Step 0 is the front, and the nose goes to the right. The light is above, a little from the right; there is no shadow. The standing cars each have a camera of their own, turned about 30 to 35 degrees.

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

**With the player's own cars** (section 3), on the same laptop at 0.7 to 1.3 GHz, in turns with the build before them; both have the race's pictures, and the runs are the same three, each twice:

| | Before | With own cars |
|---|---|---|
| A menu tick with its colours, p95 | 2.18 to 2.39 ms | 1.99 to 2.43 ms |
| The longest | 6.0 to 12.1 ms | 6.7 to 8.9 ms |
| Peak memory of the menus' bench | 199 to 200 MB | 208 to 210 MB |
| The program three seconds after it is ready | 233 to 234 MB | 244 to 245 MB |
| Start of the program, median of seven | 0.78 s | 0.80 s |

## 5. Tests

- **The same game and the same picture:** the main menu, the credits and the end screen, Configure, the Hall of Fame, the licence, the shop, the market, the offers, and the way into a race and out of it, each played with the original's menus and the sharp ones at once: the same sound, files and state at each tick, and on one tick in 37 no square of 8 pixels whose colour is off by more than 12 of 255. That found a player's row with red dots, and a title that faded with the market.
- **The pictures:** a tick on a line and a dot stay, a slope is straight and soft; an entry that moves on its own is only where the original has one; the same whenever they are made.
- **The canvas:** letters drawn again stay as they are; what runs past the right edge goes on in the next row; a copy keeps its picture; the wipe's mask.
- **The player's own cars:** the same new game and the same way into a race and out of it, with a square of the driver's colour for every car: the game is the same at each tick, the square shows in all seven places in that place's colour, and not a pixel differs outside them. With made-up pictures: the results' box is emptied of the original's car, and the car stays inside its frame.
- **The race** is not changed by the shared code: five HD frames, from the intro to the second lap, are the old build's to the last bit.
- **By eye:** all the screens, before and after. The pictures show the game's art, so they are not in the repository.

## 6. On a wide screen (issue #80)

With widescreen on, the default in HD, the menus are as wide as the races: 768 of the original's columns on 16:10, 848 on 16:9, up to 21:9's 1120. A 16:9 screen has the race's black strips of a few pixels at its sides.

1. **The middle is the 4:3 menu to the pixel,** but for two columns at the right end of the foot's lines, where a piece's shadow would leave a gap in a line that goes on.
2. **What runs on** (`crates/core/src/large/sides.rs`), chosen from pictures side by side at 2560x1600:
    - **The background's light.** It is rays from one point, (533, 360.5) in the original's pixels, so each ray goes on from there. How light it is at a height goes on level, and falls off by what it does inside the edges and to nothing at 21:9's end. Rows carried straight outward had the rays kink at the old edge, and a fade within 40 columns showed the 4:3 frame still.
    - **The logo's streaks and gold lines** end past the edge: the brighter one is there, the longer.
    - **The lines at the foot** go to the screen's edges, past their end pieces, which stay.
    - **The logos, the title and the credits** are pictures whose scenes nobody has painted further. Their edges go out into black over 40 columns, those of one colour go on in it. The preview's flag goes out over 32. The first logo keeps its edges: it has black above and below it as well, and going out at two sides only it looked smeared.
3. **In the palette's entries,** dithered as the original's background is, so every fade, pulse and colour of the background goes over the old edge as it goes over the middle. Where a palette has few dark entries of a hue, what each pixel is off goes on to its neighbours: with a fixed pattern the fades had bands.
4. **Beside the canvas.** `Large` keeps the two sides, 240 columns each, apart from the middle. An operation that touches the left or the right edge does the same with the rows beside it, and one that does not costs nothing more. So the menus know nothing of it, and a screen that is copied, wiped or put back has the right sides. In a wipe a side turns row by row, each with the pixel it goes on from.
5. **The frame** gives the sides out beside its pixels (`Frame::sides`), as many columns as the window has room for at that moment, so the menus follow a window that is resized. Without widescreen none are made.

**What it costs,** on the build server (`bench --menus`, a new game to the sign-up, each twice):

| | 4:3 | 16:10 | 16:10, 4 times the size |
|---|---|---|---|
| A tick with its colours, p50 | 0.55 to 0.56 ms | 0.78 ms | 3.07 to 3.19 ms |
| p95 | 0.93 to 1.00 ms | 1.37 to 1.45 ms | 4.80 to 5.55 ms |
| p99 | 1.55 to 1.69 ms | 1.93 to 2.81 ms | 7.06 to 9.00 ms |
| Peak memory | 174 MB | 185 MB | 405 MB |

All the pictures take 2.0 s of one thread there instead of 1.8. The player's laptop was in use and was not measured; by section 4's numbers it takes about twice as long. The server had other work: the longest single tick was 4.0 to 4.5 ms at 4:3, 6.0 and 11.7 at 16:10, 15.0 and 33.1 at 4 times.

**Four times the size was looked at again** and left (2.6). In 2560x1600's own pixels, and in 1920x1080's, letters at 2 times, at 4, at 4 with harder edges, and at 2 with a sharper filter when they are scaled to the screen are hard to tell apart: magnified the edges at 4 are a little harder, the shapes are the same, since both come from the same few pixels of the original's. For that the laptop would turn 5.9 million pixels into colours at each tick instead of 1.5. Letters alone at 4 times would still need a canvas of that size, or a second one over it. Letters that are clearly crisper would have to be drawn anew.

**Tests:** the middle is the 4:3 menu's at one tick in 37 of three runs, and beside every piece of background at an edge are the same colours, to 12 of 255; what goes on past an edge comes and goes with what it goes on from; F11 back and forth on a wide screen. The game's own runs are as before.
