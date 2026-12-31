# Night, rain and storm: design

- **Date:** 2026-12-31
- **Status:** built for issue #92; the aim is the owner's, the decisions below were taken while building it. How the road drives in the rain, and a sky chosen for a race, are issue #93.
- **Since then:** a Quick Race has a sky of its own and a road that is wet in the rain, and the puddles lie where that has them ([a wet road](2026-12-31-wet-road-design.md)). So 3.2 below has the puddles' look still, but no longer their places.
- **Scope:** beyond the original, in [HD races](2026-12-26-hd-races-design.md): the hour and the weather a race is seen and heard in. Day at the start, and in the core and `deadrally-headless`.

## 1. Goal

The same circuits at another hour: beautiful, still Death Rally, and still a race one can drive. Nothing of it is driven: the same seed and keys give the same race, `rand()`, money, damage and files under every sky, and by night the same sound to the sample.

## 2. How the picture is made

1. **Painted as by day, dark as it becomes colours.** The race's layers put down what a tick shows as ever, and it is painted into the 256 colours and the layer over them as ever ("HD races", 2.10 and 2.13). `Layer` then has an air (`crates/core/src/layer/sky.rs`): as the rows are turned into colours, each entry is looked up in a dark palette, and where light falls the day's colour of the pixel is added by as much. So fades, the intro's grey, skid marks and both looks need nothing of their own, and it can change between any two frames. A pass of its own over the finished colours was the alternative: it could not tell a lamp from a white line.
2. **The dark palette** makes the colours darker, bluer and greyer, the brightest less so: white lines and arrows on the road and the lamps on the roofs are found by night. The entries of fire (55 to 63), in which no track is painted, stay as by day, and those of lamps and embers (72 to 78) nearly. So whatever burns shines, with the slick look and without.
3. **How dark** goes by the track: some are as good as night by day. Half of a circuit's road is brighter than its middle brightness; a night leaves 33 % of the light on the brightest circuits and 78 % on the darkest, and headlights are up to twice as strong there.
4. **The light** is a small picture of red, green and blue, a corner for each 8x8 pixels of the HD picture and evenly between them, since nothing in it has an edge. Its corners lie on the track, not on the screen, so it does not crawl as the view moves. Where several lights meet they add up to less than their sum, so that cars in a fight keep their colours.
5. **What takes it** is a number for each pixel (`GROUND`): the road all of it; a wall at its foot, less and less up to a fifth of the eye's height; roofs and bridges none, as the lamps stand under them. Cars, people and pick-ups show 37, 39 and 57 % of their day's colours by themselves: guns reach 130 of the original's pixels, and whoever shoots must be seen outside the beams too. What is written, the panel, the boards and the lines of the [map](2026-12-31-track-map-design.md) are the day's to the bit; what shows through the map stays dark.
6. **The lamps of the tracks** are painted into them as pools of light. `weather/ground.rs` finds them: where the track is much brighter over some 30 of its pixels than its road usually is. They stay as by day. A track without lamps has none.
7. **Headlights** (`weather/lamps.rs`): two beams for every car that drives, 140 of the original's pixels long for the player's and 115 for the others'. 33 rays from each car go over the track's mask until a wall stops them, and the light reaches 20 pixels into that. So it does not shine through a wall onto the next road, and sweeps over the outer wall of a bend before the car is there. The original's cone and the slick look's are left out meanwhile. A wreck's lamps are out, and it burns.
8. **Other lights:** tail lamps, flaring as the car brakes, with a red streak behind it on a wet road; muzzles, hits, jets, blasts and fires; the pick-ups, softly; and an armed mine's lamp, which blinks. The mines are the only thing here the race's picture did not show before as a light; by day they are as they were.

## 3. Rain and storm

1. **Drops** (`weather/rain.rs`) fall from halfway to the eye to the ground, seen from above as the buildings are: from the middle outwards, slanted by a wind and by how fast the view goes. Where and when each falls are numbers of its own and the weather's clock, never the race's `rand()`. So nothing is kept, and a moment between two ticks has its own. They splash as a small ring, wider in a puddle, and not on roofs.
2. **Puddles** lie where smooth noise says, only on ground without walls, on the same places in every race. They darken the ground and have the sky's light, the lamps' and the lightning's in them, with a bright edge on one side. **Compared:** rough noise and a plain light patch looked like fog; an even outline like a drawing. A wet road gives back a little of each light in the light's own colour, whatever the road's is.
3. **Spray** (`weather/spray.rs`) hangs behind a car's back wheels for 26 ticks, the more the faster it goes. It lies under the cars, pick-ups and people, and none hangs over an armed mine.
4. **Skid marks wash out** (`weather/wash.rs`) in 4 to 8 seconds, pixel by pixel, so they thin first. What was on the road before the rain stays, and what is left as it stops.
5. **By day in the rain** it is a grey day with a haze, not a dark one: many tracks are dark anyway, and without the haze it was taken for night. Lamps show a third of what they do by night.
6. **Lightning** (`weather/lightning.rs`) comes 12 to 25 seconds apart: a distant light, then a bright one that dies away in half a second. It lifts the picture to some more than the day's light, bluish, and shines in the puddles; it never is white. Thunder follows after 0.6 to 1.5 seconds, the louder the nearer.
7. **The sound** (`crates/core/src/audio/weather.rs`) is made from noise: rain between 500 Hz and 5 kHz with single drops in it, thunder under some 200 Hz, with a crack when it is close. Measured over 22 seconds of a fight with music, the rain is 13 dB under all the rest and a storm 8 dB; both give way by up to 60 % while something loud sounds. As loud as the effects are set. No sample is in the repository.
8. **Its clock stands in a pause and behind the help,** as the race does: drops falling over a race that stands would look as if it went on. The rain is heard softly there. In the intro and at the race's end, which only show the race's picture tilted, it goes on.

## 4. How it is used

1. **N** steps through day, night, rain and storm. The core reads the key, as T, since it may be one of the player's controls; then it stays that. A race's first sky is `HdPicture::sky`; what the key leaves is every race's from then on and kept in `config.toml`. The page "HD Picture" is full and has no row for it.
2. **A race is given its sky** as it starts (`Setup::sky`), and keeps it apart from the settings: only the key changes both. So #93 can give one race another without touching what the player has set.
3. **F11** shows the original's picture without weather, and it is silent then.

## 5. Costs

Measured on the build server (busy, so the least of seven runs for each frame), 1536x800 pixels shown at 16:10, slick look, some 1080 frames of a fight on each of five circuits; painting and colours together, 95 of 100 frames under:

| | day | night | rain | storm |
|---|---|---|---|---|
| Downtown (track 2) | 1.98 ms | 3.05 | 3.76 | 3.77 |
| Velodrome (track 7) | 1.57 ms | 2.75 | 3.37 | 3.71 |
| track 8, the darkest | 1.61 ms | 2.64 | 3.28 | 3.42 |
| track 4 | 1.96 ms | 3.07 | 3.57 | 3.81 |
| track 6 | 2.31 ms | 3.36 | 4.00 | 4.13 |

So a night adds 1.0 to 1.2 ms, rain 1.6 to 1.8 and a storm 1.8 to 2.1. The aim was about 1.5: the night keeps it, rain and storm are somewhat over. At 60 pictures a second there are 16.7. About two thirds of it is the colours, where each pixel is looked up twice and mixed; the rest is mostly the plane of what takes the light, and the drops. By day none of it runs.

Since issue #99 it takes less, and is done side by side: [A frame in less time](2026-12-31-faster-sky-design.md). The drops and the lights are no longer painted, but noted and worked out with each row's colours.

## 6. Tests

- **The same race** (`menu_run/sky.rs`): three runs with the game's data (every race key with the pauses, the help, the bar away and the race abandoned; mines; a wreck with its end) under all four skies at once: the same state and files at every tick, by night the same sound; the status bar and F11's picture are the day's to the pixel, and the rest is not.
- **The key** through all skies and back to day: what it leaves is kept, the sound is the day's to the sample again, and so is the picture but for the marks the rain has washed out.
- **The light:** what is written is the day's to the bit in the dark, under a lamp and in a puddle; a lamp lights the road and not a roof; it stays on its place whichever pixel the view begins at; a wall stops a headlight and is lit.
- **The marks:** one over another leaves nothing behind, and a crater over a mark stays.
- **The sound:** none by day, comes and goes softly, also when a race ends, and gives way; thunder ends and never wraps round.
- **By eye:** all ten tracks under each sky, in fights, at the start, in the intro, a pause and the slick look off. The pictures show the original's art, so they are not in the repository.

## 7. Not in it

- A road that drives as if wet, opponents who know it, a sky for each race: [built since](2026-12-31-wet-road-design.md).
- Shadows of cars in each other's headlights, and a bolt of lightning, which nobody sees from above.
