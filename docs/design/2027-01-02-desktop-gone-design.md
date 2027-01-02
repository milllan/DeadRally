# The game ends with its desktop (2 January 2027)

**The fault** (#164). With vsync under Wayland the game could go on for ever, a core busy, once its compositor was gone. Seen in a debugger: the main thread stays in SDL's `Wayland_GLES_SwapWindow`. That waits for the last frame's event in a loop. If the connection breaks while the event is still in its queue, libwayland no longer gives it out, and the loop goes round without ever looking at its limit of 50 ms. SDL 3.4.22 and its main branch have the same loop ([libsdl-org/SDL#17111](https://github.com/libsdl-org/SDL/issues/17111)).

**What does not help.** SDL has no setting against it, and nothing of ours runs on that thread any more. `-novsync` does not go through the loop, but frames would no longer follow the screen's own beat.

**What we do** (`crates/deadrally/src/desktop.rs`). With vsync under Wayland a thread holds a second connection to the compositor, asks for nothing, and so sleeps until that is gone. If the game's loop then does not go round for three seconds, the thread writes the settings not yet written and ends the program. Saved games, laps and cups are on the disk already: the loop writes them as they come.

- Time alone would not do: a compositor that stands still may hold the game up too, and that race is not lost.
- Looking whether the compositor's name still answers would not do either: after a crash a new one often has the same name.
- A game whose loop goes on, or that is at its orderly end, is left alone. After its compositor's end the loop went round twice at most. If it has gone round more than ten times, the connection that ended was not the game's own, or ended alone, and the thread lets go for good: a long load later must not end a race.

It can go once SDL is mended.
