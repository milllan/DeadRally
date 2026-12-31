# Hits that are heard, and music that gives way: design

- **Date:** 2026-12-31
- **Status:** built for issue #105; the aims are the owner's, the decisions were taken while building.
- **Scope:** beyond the original, in HD races only: what a fight sounds like beside the original's sounds. Without HD, in the core and in `deadrally-headless` every sample stays the original's.

## 1. What is heard

1. **A shot of the player's hurts a car:** thin metal, bright and over in 90 ms, from that car's side.
2. **A shot hurts the player's car:** a duller knock from inside it, 120 ms, from the side of whoever shot. That tells more than the middle, where the player's own crashes are.
3. **A car gets to a worse state:** a crunch of 0.45 s, whatever has hurt it, at the three steps where the HD car shows more soot (and the original's status bar its next picture), and a deeper, louder one for a wreck.
4. **The others' hits on each other are silent.** They are not the player's business, and there would be twice as much to hear.

All get quieter with the distance as the original's shots do (`guns::loudness`), and come from their side as in [stereo](2026-12-30-focus-and-stereo-design.md).

## 2. How often

A gun fires at each of the 71 ticks a second. The slick look shows a spray at every sixth tick at most; a hit sounds at every twelfth at most, six a second, counted for all the player's hits together and for all on the player together, so three cars that shoot at the player are no more than one. The first of a burst is the loudest, those after it have five eighths of its volume, and half a second without a hit begins a new burst. What counts is that the shot took health away (`guns::Fired::hurt`), the same as for the sparks, but the race tells the sound itself, so no look matters.

## 3. The music

1. **When:** the player's car is hurt in a crash as hard as those that jolt the view, a mine goes off within 120 pixels, or the car is wrecked. The limits are the jolt's (`hd/shake.rs`), but it works with the jolts turned off.
2. **How far:** 4.4 dB down within a twentieth of a second, half a second there, 1.2 s back. For the wreck 8 dB, 1.8 s and 2.4 s.
3. **No pumping:** no blow is heeded before the music has been back for three seconds. Only the wreck is, which there is once in a race.
4. **It is a factor of its own** over the music's mix (`audio/aside.rs`) and never touches the volume or the mask that the pause, the help, F2, Configure and the race's end set. It runs by the samples played, so nothing has to bring it back, and once back it leaves every sample alone. Another music that begins has its own volume within a tenth of a second.
5. **With the effects off** the music stays: there is nothing to make room for.

## 4. The sounds

Made once from tones that die away and noise, 0.5 ms of work, and played by the mixer's own voices, each a little different in pitch and loudness (`audio/blows.rs`). The numbers for that are its own: no `rand()` of the game.

The metal lies mostly above 2.5 kHz, where the guns and engines are weakest. So it can be heard while it is much quieter than they are as a whole. Measured in eight Quick Races of 112 s against smart opponents, seven driven by the good driver and one with the player on the grid, over the first 30 ms of each sound:

| | Against guns and engines as a whole | In its own range |
|---|---|---|
| The player hits | 16 to 18 dB quieter | about as loud, 2.5 to 5 kHz |
| The player is hit | 12 to 15 dB quieter | 3 to 12 dB quieter, 0.8 to 1.6 kHz |

At most ten sounds in a second, both ways and crunches together, and 32 in five; 8 to 110 in a race. The music gave way in three of the eight, twice at the most. No sample clipped, before or after, and the race as a whole is as loud as before to 0.02 dB.

**Cost:** 1.3 µs a tick at rest, 22 µs with four crunches at once and the music low, of the 14 ms a tick has.

## 5. The option

`hit_sounds` in `config.toml`, on in the real game (`Game::set_hit_sounds`, off at the start). No row in Configure: its page "Game" is about to be full, and no key: T, M and N are for what a player compares in the race.

## 6. Tests

- **The same race:** 9000 ticks with it and without, the same states and campaign; the same sound in the slick look and the other; without HD the same samples.
- **The music is back:** a wreck, then nothing, P, F1, F2 twice, or the race given up, while the music is low: within five seconds every sample is what it is without, into the menus. The same for a practice begun again or left in a crash, and in the core for each way its volume changes, music off among them.
- **Not tiring:** what a long burst leaves to hear, and a car rammed for ten seconds.
