# Tong

Race across the countertop for the patty. Carry it or shoot it onto **your rival's grill**.
The right grill scores for player one and the left grill scores for player two or the CPU,
whoever puts the patty there.
Every point adds a dancing burger to your side. Reach seven with a lead to win.

## Running

The game depends on the engine by path (`../../insiculous_2d`), so keep both
checkouts side by side:

```bash
cargo run                     # play the game
cargo run --features editor   # run the game inside the engine's visual editor
```

Assets and saves resolve relative to the executable (falling back to the crate
directory), so `cargo run` works from any working directory. Achievements
persist to `saves/pong_achievements.json`.

## Players

Play immediately as a guest or open **Players** on the title screen. Use
the arrows and Enter or the D-pad and A to choose a seat, create a player,
pick a look and **Apply**. You can type a name or choose letters on screen.
Each local player can have a different name and outfit.

Pick candy stripes or ice checks, then a mustard bow, a berry bow, a bandana, a wind-up
key, a bell or sweatbands. The gear turns with your aim as you carry a patty.

Pause with Escape or Start and open **Players** to change gear mid-match.
Choose **Cancel** to keep your previous look. **Animate** and **Step pose**
let you inspect the outfit at your own pace. Change seats and names at the
title screen.

Named players save locally for this game. Guest outfits last for the session.
If the game reports **Session only**, your changes will last until you leave.
The match score lasts for that game. Achievements stay shared on the device.

## Controls

On a touch screen the controls are on the screen: two pads (move, and turn the tong) and Grip, beside Menu, which pauses or goes back. Tap a menu row to choose it.

**Menus** — `W`/`S` or `↑`/`↓` to navigate, `Enter`/`Space` to confirm,
`Escape` to go back.

| Player | Move | Aim | Jaws |
|---|---|---|---|
| P1 | WASD | Arrow keys | Space or left click |
| P2 | IJKL | TFGH | Enter |
| Either gamepad | Left stick | Right stick | A |

Movement, aim and jaws can all be rebound under **Settings → Controls**.

Move to start. Your tong remembers its last aim. Close with the tips near a patty to
grab it or steal it after a brief grace period. Carrying slows you down. Open tongs
pass through a patty. Close early and swing to bat a loose patty.

Run into a tong that carries the patty and you knock it loose. Both tongs bounce apart, and
the patty flies off like a Pong ball, back up the court and off the rails, until somebody
grabs it or it lands on a grill.

## The 4-Player Arena

Four tongs on a square court, each free to go anywhere. The CPU plays every empty seat.
Pick a format, then a chaos mode:

| Format | Grills |
|---|---|
| Free-for-All | Each player has a grill across the court, marked with their color and number |
| 2v2 Teams | P1 and P3 share the right grill, P2 and P4 the left one |

Grabbing, throwing, stealing and knocking the patty loose work as they do for two players.
Partners never knock or steal from each other. First to seven points wins.

In **Settings**, choose **Hold** to grip while the button is down and throw on release,
or **Toggle** to grab and throw with separate presses. The choice applies to both humans.
Press Escape or Start to pause. A Party Room phone has its own aim buttons beside its
movement buttons.

`F1` during a match toggles the in-game collider debug overlay (magenta
outlines drawn over the sprites) — the outline is the jaw the tong is drawing,
so it opens and shuts with the art.

## Chaos Modes

Pick one before each match:

| Mode | Effect |
|------|--------|
| Normal | One stationary patty at midfield |
| Insane | Bats double speed up to the cap |
| Ridiculous | Two patties at each kickoff |
| Insiculous | Both at once |

## Editor Mode

`cargo run --features editor` opens the exact same game inside the engine's
scene editor — useful for inspecting and tuning entities while the game runs:

- **Play / Pause / Stop**: `F5` or `Ctrl+P` to play, `Ctrl+P` to pause,
  `Ctrl+Shift+P` to stop and restore the pre-play world.
- **Inspect**: click entities in the hierarchy or viewport; the inspector
  shows and edits Transform2D, Sprite, RigidBody, and Collider fields with
  undo/redo (`Ctrl+Z`/`Ctrl+Y`).
- **Collider overlay**: press `C` to toggle collider outlines in the scene
  view (green = solid, cyan = sensors like the goal zones, yellow = selected).
  The outlines show exactly what the physics simulation uses — collider sizes
  are absolute pixels and ignore `Transform2D.scale`, which is how the sprites
  are sized, so any sprite-vs-collider mismatch is immediately visible.
- **Resize a grill**: select **Left Grill** or **Right Grill**, then edit
  **Transform2D → Scale** or drag the scale gizmo. The new open-hood charcoal
  carts are drawn at 96×192 pixels (native scale X=1.2, Y=2.4). Multiplying
  the values changes the assembly's size: `SpriteTiling` repeats its middle
  sections and keeps the grate bars, hood and shelves at their native pixel size.
  Add `0.4` to either scale value for another complete 32-pixel section; for
  example, X=1.6 and Y=3.2 makes a 128×256 grill. Intermediate sizes crop the
  last section. Complete sections keep the animated seam continuous.
  Move an enlarged grill inward as needed to keep its hood in view. The grills
  are visual props, so their size does not move the goal sensors.
- **Tune collider shapes**: box half-extents, circle radius, and capsule
  height/radius are editable in the inspector. The overlay updates live;
  the running simulation picks the new shape up when the body is next
  created (e.g. a fresh play session). For permanent fixes, copy the tuned
  values back into `src/constants.rs` (`PADDLE_W`, `PADDLE_H`, `BALL_SIZE`,
  ...), since all entities are spawned from those constants in
  `src/spawning.rs`.

The same build runs in the browser at [beinsiculous.com/playground/tong/](https://beinsiculous.com/playground/tong/): the game inside the editor, layout only — the rules are compiled in and nothing you change there persists.

## Pong as data

The original Pong rules and entities also exist entirely as data and Rhai scripts under
`insiculous_2d/crates/playground/assets/projects/pong/`. The project runs in the Web Playground at
`/playground/?project=pong`, where scene layouts, entity components, and script logic can be edited
and verified live in the browser without recompiling Rust.

## Art and pickups

The tongs and the patty are modelled in 3D and drawn from it, the tong anew for every
direction he aims. The patty shows when he is grabbed, flung or smacked, and any patty after
the first comes without cheese. A flame boosts shot speed and toasts
the patty. A knife splits it. In multiball play each tong can hold one patty and each
goal removes only the scoring patty. The next kickoff comes when all patties score.

- **1× art, pixel-snapped.** One art pixel is one window pixel, nearest-filtered, no faked
  scale and no bloom over the top. The spring-mass grid still ripples over the countertop.
- **Art arrives only through the sync.** `assets/sprites/sync.list` pins the `deion_assets`
  commit it came from, and `python3 deion_assets/scripts/sync_sprites.py .` copies each sheet in;
  the working set's `scripts/check-sprite-sync.sh` proves a game's copies still match that pin.
  The copies keep their `ai_` prefix, so this build is free-tier until the hand-cleaning pass
  (DEION_STYLE §6).
- **On the site it is *Tong***, at `/games/tong/`; `/games/pong/` redirects there. The web save
  keys are `beinsiculous.games.tong.*`, and the `beinsiculous.games.pong.*` keys it saved before the
  rename are read at boot and never written.

**Open questions** (answered questions move up into the spec above and
get DELETED from this list — live-docs convention):

- The two tongs are drawn as a pair, left and right. Should they also develop
  distinct personalities?

## Project Layout

```
src/
├── main.rs          # Game trait impl, window/config setup, editor wiring
├── constants.rs     # All gameplay tuning values (sizes, speeds, layout)
├── types.rs         # PongGame state (Playfield, Balls, Scoreboard, ...) and enums
├── spawning.rs      # All entity creation, each entity Named for the editor
├── gameplay/
│   ├── mod.rs       # Match update loop orchestration, clip states, collider overlay
│   ├── paddles.rs   # Player paddle control and CPU AI
│   ├── balls.rs     # Court bounds and shots, extra-ball spawn/teardown
│   ├── scoring.rs   # Goal detection, point awards, win condition
│   └── flow.rs      # Serve/game-over input, match start/reset, visibility
├── menu.rs          # Title / difficulty / chaos / achievements navigation
├── power_ups.rs     # Power-up timing and pickup effects
├── effects.rs       # Particle presets for paddle hits and goals
├── chaos_theme.rs   # Per-chaos-mode color themes
├── achievements.rs  # Achievement definitions
└── ui.rs            # Menu screens and in-match HUD text
```

Every spawned entity carries a `Name` component ("Left Paddle", "Ball",
"Top Wall", "Power-Up (Multi-Ball)", ...), so the editor hierarchy shows
readable names instead of `Entity 7`.
