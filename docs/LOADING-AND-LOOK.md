# Loading screen and menu look

## What the loading screen measures

A cold start used to show one static cover while the main thread built the
whole city: the window froze until the world, every startup system and the
streets round the start were done. Now the work is split so the screen can
draw between the pieces, and the bar only moves when a piece of work finishes.

1. **The city plan runs on its own thread** (`map::begin_world_build`, thread
   `dt-world`), started first thing in `run`. `WorldData::load` reports its
   phases and, inside the long ones, how many buildings it has done
   (`boot::world_phase`, `boot::world_part`): roads, frontage, blocks,
   buildings, street furniture, wreckage, room furniture, stairs, districts.
2. **The startup schedules wait** (`boot::BootPlugin`). `PreStartup`,
   `Startup` and `PostStartup` are taken out of the startup order, and
   `Update` and the fixed loop are taken out of `Schedules` until the boot is
   over (`Main` keeps `MainScheduleOrder` borrowed while it runs, so held
   schedules are removed and put back rather than reordered). The screen's
   own camera, font and root are spawned in `BootStartup`.
3. **Once the world is ready**, the startup schedules run, then one stage per
   frame: materials, the temple, the other landmarks, the streets' wreckage,
   barricades and rooms, the world's loot, then people and vehicles
   (`boot::BootStage`). Each stage is one step of the bar.
4. **The title is drawn**, then the screen fades. The streets round the start
   keep building behind the title.

The share of the bar for each step (`boot::PARTS`) is its share of the time
on a timed boot of a debug build on the development laptop: the `DTBOOT`
lines in the log give the end of every step in milliseconds since launch.
Re-time and re-weight when a step changes a lot. Last re-timed with 文山, 南港
and 北投 (median of six boots; see `docs/DISTRICTS-PARITY.md`).

The screen comes back for:

- **Continue**: from the press until the save is read and the restored
  survivor's streets are on screen (`MapReady.near`, the Near-LOD chunks
  round the survivor).
- **A departure whose streets are not built yet** (the player left the title
  within a few seconds): until the same chunks are on screen. Walking or
  driving never brings it up.
- **An opening that ends before its street can be drawn** (skipped at once):
  from the run's first frame until the street is drawn, as below
  (`loading::cover_the_street`).

**On screen is not yet drawn.** Until the graphics card has compiled a
pipeline, everything drawn with it is left out of the picture, and right after
a load that can be whole streets. A Continue two seconds after the title used
to lift the screen with 19 to 25 of 81 to 85 pipelines still compiling on the
development laptop: the run moved on a city that was mostly missing for two to
eight seconds, and the street was whole only six to ten seconds after the
press. The pipelines come in no useful order: in the worst of those runs the
walls and the ground were among the last, nine seconds after the press, so
waiting for most of them is not enough. So before a street that will be seen,
the screen also waits until the render world has no pipeline left to compile
(`loading::Compiling`, counted after every rendered frame from
`PipelineCache::waiting_pipelines`), for 25 real seconds at most
(`DRAWING_SECS`), so that a pipeline that never finishes cannot keep a run
from starting. The bar's last stretch says
「準備畫面 n / m」 meanwhile. The title and the opening cover the whole city, so
the compiling goes on behind them, and someone who reads them never waits for
it. The log says `DTLOADING drawn job=… waited_ms=… peak=… compiling=…` when
the drawing held the screen up, and `DTLOADING job=Streets compiling=…` when
an opening ended too early.

A press that lands while the boot screen is still fading away hands the
screen straight to that job instead of waiting for the fade.

**The run under it stands still** until the screen has faded away
(`loading::hold_world`). It holds `PauseOpen`, the switch everything in a run
already stops for, from the run's first frame on: no clock, no shots, no
hunger, and the opening's own clock waits too. People, vehicles, loot and
streets are still set up meanwhile, so nothing turns up late. There is no
pause menu under the screen, and presses and the skip keys reach nothing.
Esc, Back, another window or putting the app away meanwhile opens the run on
the pause menu. The log says `DTLOADING held flow=…` and then `DTLOADING
lifted flow=… pause=…`; the emulator checks wait for the second before they
tap.

A system that calls `map::world()` before the world thread is done would block
the frame; `boot::early_world` logs `DTBOOT early_world caller=<file:line>`
once per call site so such callers can be moved into a stage.

## The pictures

Every picture behind the loading screen and the title is a frame of this
build, taken without the HUD:

```sh
DEFEND_TAIPEI_QA_BACKDROPS=target/backdrops defend-taipei --qa
python3 tools/make_backdrops.py target/backdrops
```

`qa/backdrops.rs` starts a new run as a player would, stands the survivor at
each place in `SHOTS` at its hour, waits until the streets round them are on
screen and saves a square frame (`DEFEND_TAIPEI_QA_BACKDROPS_ONLY=<name>,…`
retakes only those). Moving the clock counts as time passed, so the tool
keeps the survivor fed, watered and unhurt; if the run still ends, it stops
with `DTBACKDROP error`. `make_backdrops.py` shrinks each to 1024
pixels with a 256-colour palette into `assets/backdrops/`, which
`ui/backdrop.rs` embeds with its caption. The loading screen crops the
picture to the screen around its subject (`focus`) and names the place.

## Tips

`ui/loading.rs` `TIPS`: each tip is something this build actually does
(the sniper, drones, spoilage after the blackout, boarding up, sleeping near
occupiers, the 06:00 shared stock, the JSDF radio and airdrops, retaking
districts, curfew, ammunition, attack and crouch, accelerated time,
permadeath and saving). Check a tip against the game before adding it.

## The look

`ui/style.rs`: a near-black ink, white text and a dimmer grey, flat
surfaces with a 3 px radius, and one accent, the signal red, for the thing
to press (or the option chosen) and for the loading bar. No gold, no
outlined cards, no English labels over Chinese text, no arrows in button
labels. The title uses the Web title's own words and stands on a game
picture under a dark wash.

Bevy blends UI in linear light. A translucent white surface that looks
subtle in sRGB reads as a mid grey there (and grey text on it vanishes), and
a dark wash of alpha 0.8 still leaves about half the brightness. So cards,
buttons and disabled controls are opaque greys picked in sRGB (`QUIET`,
`RAISED`, `CHOSEN`, `SUNK`), and the wash stops behind text are near 1. The settings, pause, prologue and death screens,
the shared panels (shelter, scavenging, bag, dialogue), the HUD card and
the map's buttons use the same palette; the survivor map itself keeps its
paper.
