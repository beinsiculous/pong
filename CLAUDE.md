# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

```bash
cargo run                     # play the game
cargo run --features editor   # run the game inside the engine's scene editor
cargo build                   # compile check
cargo test                    # run tests (inline modules, incl. the locale-file parity check)
cargo test <test_name>        # run a single test
```

The game depends on the `insiculous_2d` engine by relative path (`../../insiculous_2d`); both checkouts must sit side by side or nothing builds. Engine crates used: `engine_core` (always) and `editor_integration` (only behind the `editor` feature).

## Local players

`grips.rs` holds the catalog: two grips (candy, ice), each bare or with one of six pieces of gear.
**Gear is laid over him from its own sheet**, the engine's `WornSprite`, so there are two sheets of
tongs and eight small ones of gear: the bows, the key and the bell fit either tong, and the bandana and
sweatbands come in both colors. A tong's sheet is 20 MB of texture and a gear sheet 2 to 4. The
`Wardrobe` deals in `Look`s, a tong's path and his `Gear`. `GripSheets` holds the candy tong always (he
is the required sheet every other falls back on) and the sheets of the two looks being worn and the one
the open menu shows; `dress_tongs` loads and unloads by that list each frame. A look the menu asks for
loads a frame later, and the one before it stands in. A sheet that fails is not tried again.
`load_for_roster` offers only the looks whose sheets hold the candy tong's frames. Changing a look sets
the paddle's texture and his `WornSprite` and nothing else, so a held patty and the clip carry on.
Every tong is drawn at `TONG_DEPTH`, over the patty he grips.
`lay_gear` places the gear for the heading he is drawn at, and so runs when he is dressed and after
every turn. The gear's cell size and its distance from his middle are the bake's: `Gear` here and
`sculpt_tong.py` in deion_assets state both, and a test finds gear that has come away from him.
`player_labels.rs` marks each moving tong and draws its score portrait.
Gear hangs outside the bottom curve or round the arms, never over the eyes, so there are no hats.

The engine's creator (`players_menu::Wardrobe`, `with_codes`) asks for letters, a color, a look
and gear before a profile's first match: `start_when_players_are_ready` stands between the menu and
the match, and `update.begin` starts it once everybody is ready. Pause changes the looks of local
players in the current mode, and a new code waits for the next match (`begin_match`). The engine
filters out remote seats. Run the wardrobe update before handling game input and keep the pause
clock stopped while editing. Call a player by `ctx.identities.label` and `.color`, never by a seat
number. `Wardrobe::label` is the longer name beside it, hidden while a Party Room shares the
screen. The editor uses a temporary roster. On the site players live on the site's profile, and
those saved before that in `beinsiculous.games.tong.players` are only read. A native build keeps
`tong.players.json`. `list_wardrobe` lists the same looks for the site's player page. Scores and
achievements stay in the existing device slots.

## Architecture

This is a single-crate game (`insiculous_pong`) built on the in-house `insiculous_2d` ECS engine. `PongGame` (in `src/types.rs`) implements the engine's `Game` trait in `src/main.rs` — `init()` spawns all entities, `update()` runs once per frame. With `--features editor` the identical game runs inside the engine's scene editor via `editor_integration::run_game_with_editor`, and at `/playground/tong/` in the browser (the same feature, built by the engine's `build_wasm.sh --kind editor` and served from the site); no game code changes between the modes.

`PongGame` is composed of focused sub-structs (`Playfield` entity handles, `Balls`, `Scoreboard`, `PowerUpState`, `MatchSettings`, `Sheets`) rather than flat fields — keep new state in the sub-struct it belongs to.

**State machine drives everything.** `GameState` (types.rs) is matched at the top of `update()` in main.rs: the menu states (`TitleScreen`, `DifficultySelect`, `ChaosSelect`, `Achievements`) dispatch to handlers in `menu.rs`; everything else (`Serving`, `Playing`, `GameOver`) falls through to `update_gameplay()` in `gameplay/mod.rs`, which orchestrates the per-frame steps implemented across `gameplay/{paddles,balls,scoring,flow}.rs`. Match flow is Title → Difficulty (single-player only) → Chaos select → Serving ↔ Playing → GameOver; match-lifecycle transitions (serve, start, reset-to-title) live in `gameplay/flow.rs`.

**Editor naming:** every spawned entity gets a `Name` component (e.g. "Left Paddle", "Ball 2", "Power-Up (Speed Boost)") so the editor hierarchy is readable — keep this when adding new entities. `Name` is re-exported through `engine_core::prelude`.

**The game steps physics itself.** `PongGame` owns a `PhysicsSystem` and calls `self.physics.update(&mut ctx.world, ctx.delta_time)` inside `update_gameplay()`. Collision events are snapshotted into a `Vec` once per frame and all consumers (goals, power-ups) read that slice — never re-read `collision_events()` mid-frame. Paddles are kinematic bodies moved via `set_kinematic_target`; balls are dynamic with CCD, zero damping, and restitution 1.0; goals are static sensor colliders on the grates.

**Coordinate and scale conventions (the main trap):**
- World origin is screen center; window is 800×600 (`WIN_W`/`WIN_H`).
- The renderer multiplies `Transform2D.scale` by `RENDER_UNIT = 80.0` to get pixel size — that's why sprite scales are `cell / 80.0`.
- `Sprite.offset` is where the cell's centre sits relative to the entity, in world units, Y up — the measured anchors ride on it (see the Tong section).
- Collider shapes use **absolute pixels** and ignore `Transform2D.scale` entirely. Sprites and colliders are sized through different paths, so they can silently diverge. `F1` in-game (or `C` in the editor) overlays collider outlines to check.

**All tuning lives in `src/constants.rs`** (sizes, speeds, colours, the sheets block, power-up timing) and all entity creation lives in `src/spawning.rs`, spawned from those constants. Values tuned live in the editor inspector must be copied back into constants.rs to persist.

**Chaos modes** (Normal / Insane / Ridiculous / Insiculous) are an engine-provided `ChaosMode` enum. Insane doubles a per-ball speed multiplier (`ball_speed_mult: HashMap<EntityId, f32>`) on each paddle hit; Ridiculous starts with a second ball in `extra_balls`; Insiculous is both. `chaos_theme.rs` (engine) maps each mode to a color theme: its `particle_count_mult` and accent colour reach the particle bursts every frame, and **nothing tints the art** — the sprites are the sheets' own colours.

**Visuals:** the art is the Deion sheets, drawn 1× and snapped. Every art sprite is white with emissive 0, so the neon build's bloom is gone with it. The only line-buffer work the game pushes itself is `gameplay/mod.rs`'s collider overlay, for F1.

**Paths:** assets and saves resolve through `game_root()` in main.rs (exe directory if it contains `assets/`, else `CARGO_MANIFEST_DIR`), so `cargo run` works from any cwd. Achievements persist to `saves/pong_achievements.json`; achievement definitions and unlock logic live in `achievements.rs` and register with the engine's achievement system in `register_achievements()`, which the engine calls before the window opens; `cargo run -- --achievements-manifest <path>` exports the list.

**Settings:** the engine's shared `SettingsMenu` opens from the title row and from the pause menu, both built from `settings_descriptor()` in `menu.rs`, which names what each `GameAction` does in Tong, carries the Hold/Toggle jaws choice as a custom row (read through `menu::jaws_toggle`), and names `controls::default_bindings()` as what its resets restore (`game_config` boots on the same list). Movement, aim and jaws all go through `ctx.players` and can all be rebound: aim is four actions of the game's own, `controls::AIM`. `controls::settle` runs each frame after the menus and gives a player without aim controls, which is a save from before aim could be rebound, their defaults. The arrows are player one's aim, so player two moves on I/J/K/L where the engine's default is the arrows. The help names every control as now bound, the gamepad's included (`ui.rs`, `control_prompt`). `main.rs` and the non-editor half of `web_entry.rs` name the studio slot and the `tong` game slot. The title's Settings and Language rows answer to this machine's devices only (`MenuInput::read_local_title_confirm`), so a Party Room guest cannot change the host's preferences. `settings_tests.rs` holds all of it.

**Localization (Jul 2026):** every player-facing string goes through `ctx.strings.tr("key")`; the tables live in `assets/locales/{en,pirate}.ron` (engine loads them via the default `locales` dir under the asset base). Both files MUST define the same key set — `locale_files_have_matching_keys` in achievements.rs enforces it. The title menu's "Language" item cycles locales and re-registers achievements (id-keyed insert refreshes names/descriptions without touching unlocks; keys are `ach.<id>.name`/`ach.<id>.desc`). Pirate's locale file names `fonts/BlackSamsGold-ej5e.ttf`, so switching also swaps the game font. The pause overlay localizes via `PauseMenu::draw_labeled_with_settings` + `PauseMenuLabels`; the shared Settings menu reads its own `settings.*` keys; difficulty/chaos menu labels come from `Difficulty::label_key()` / `chaos_label_key()` in types.rs.

## Tong (landed 2026-09-15)

Pong is the **first of the six Phase G Deion re-skins**, and the build is no longer neon: the
paddles are **living tongs**, the ball is a **patty with eyes**, the goals are **grills**
behind them, the floor is a **countertop tile** and the walls are **rails**. In-game the game is
**Tong** (`title.window` in both locale files); the site names it **Tong** at `/games/tong/`, the
former `/games/pong/` redirecting there, and its web save keys are `beinsiculous.games.tong.*`, with
the former `beinsiculous.games.pong.*` keys read at boot.

- **Art enters only through the sync.** `assets/sprites/sync.list` pins the `deion_assets` commit
  and lists the sheets. The tongs and the patties are baked from 3D models (`_3d`, DEION_STYLE.md §9), and the model's script is their master. `python3 deion_assets/scripts/sync_sprites.py .` copies them
  into the game, and `--check` compares the copies with the pinned blobs. Edit the
  art in `deion_assets` and re-sync. The working set's `scripts/check-sprite-sync.sh`
  checks the game's manifest and copies.
- **The sheets block** in `src/constants.rs` defines each reference sheet (the engine's `SheetSpec`,
  from the prelude — every re-skin shares the one type): its path, its cell, and the opaque
  bounds of the reference frame the collider is measured from. The cell
  drives the draw scale; the bounds drive the collider and the `Sprite.offset` that lands the art
  on it. Nothing is sized by guess, and nothing is faked through `Transform2D.scale`.

  | subject | cell | collider | anchor |
  |---|---|---|---|
  | tong (left / right) | 112×112 | the jaw pose the drawn frame is (table below) | centred |
  | patty (and the bare one) | 48×48 | circle r 15.5 | (−0.5, +8.5) — the body sits low, fire above it |
  | grill | 96×192 | none — the goal sensor scores | centred |
  | pickup (flame / knife) | 32×32 | circle r 12 (the unchanged `POWERUP_SIZE`) | centred; the art's own 1 px is deliberately not applied |
  | court tile / wall rail | 64×64 / 64×16 | none | centred |

  **The jaw's five poses** live in `src/jaw.rs` (the working of them, frame by frame, is
  `gameplay/jaws.rs`), for a tong with his tips up; the body's rotation turns them. Every open pose
  is four capsules: two arms from the one hinge, 33.5 below the centre, to that pose's tips,
  27.5 above it, and on each tip a pad, a vertical capsule of radius 5.5 from 26.5 to 33.5. The
  arms are 7 px thick, so `TONG_ARM_RADIUS` is 3.5:

  | pose | mouth | tips |
  |---|---|---|
  | `open` | 24 px | ±17.5 |
  | `wide` | 18 px | ±14.5 |
  | `narrow` | 10 px | ±10.5 |
  | `twitch` | 4 px | ±7.5 |
  | `closed` | one body | the flat `capsule_y(78, 11)` |

  A tip's centre is half its mouth plus half a pad out from the axis, so the mouth is the whole
  of what closes. Every mouth is narrower than the patty, so a grip attaches the patty to the tips
  without wedging it between the arms. A test measures every upright frame of the synced sheet
  against its pose. Food Pyramid's paddle began as a copy of this geometry and is now its own.

  **The collider follows the drawn frame.** `clip_poses` gives a pose per clip frame, and each
  frame pong reads the tong's `SpriteAnimation.current_clip` and its
  **clip-relative** `current_frame` and dresses the collider to match — written only when the
  shape changes, so a rebuild is spent only where the drawn jaw moved. The engine advances
  animations in the frame tail *after* the game's update, so the outline is the frame drawn last
  game frame: a lag of one game frame, a sixth of the shortest pose.

- **Animation is the engine's `ClipStateMachine`** — the game declares a table and never polls a
  clip. The constants in `src/types.rs` must match the Aseprite tag names.
  `MEATBALL` still names the patty in code. Its idle body spans 31×25 pixels
  starting at (9, 20). The taller flames leave the hit circle alone.

  | subject | table |
  |---|---|
  | tong | `open` (Stay) · `closing` → `closed` · `closed` (Stay) · `opening` → `open` · `scored_on` → the jaw he rests at |
  | patty | `idle` (Stay) · `toasted` (Stay) · `grabbed` → `idle` · `smacked` → `flung` (Stay) · `bumped` (the `smacked` clip) → `idle` · the separate goal effect uses `on_fire` |
  | grill | `idle` (Stay) · `score` → `idle` |
  | pickup | `idle` (Stay); the puff it leaves plays `collect` → despawn |

  `TONG_CLOSED` is a state like any other: a shut jaw is something the tong rests at, not a pose
  passed through.

  **He is drawn anew for every direction he aims** (`src/heading.rs`). The sheet holds each clip
  at 17 headings, tips up (`open_00`) round by the right to tips down (`open_16`), and the left
  side mirrors the right. The light and the eyes therefore stay upright however he turns.
  The clip machine knows only the five plain clips: `DrawnTurn` swaps the clips under his
  `SpriteAnimation` for his heading's, so a turn never restarts one. The **body** still turns to
  the aim at once, which the grip, the bat and the collider read, and the sprite's own rotation
  undoes that for the picture. Only the picture swings, a quarter turn in 75 ms. `draw_turns`
  runs after the physics, and the arena calls the same code from `Cast::follow`.

  **The patty's face follows his motion** (`gameplay/patties.rs`): grabbed, flung, smacked at speed
  or bumped slowly, read off his velocity and whether he is held. A flame's `toasted` outranks
  them all. Every patty after the first wears `BARE_PATTY`, the same sheet without his cheese.

  **Scramble controls.** See README for both layouts. Each tong moves freely and
  rotates its body with the aim. The held aim determines the tip position.
  Open jaws and held patties are sensors. A fresh close can grab or steal, and a
  closed jaw can bat. Hold and Toggle are saved outside editor sessions. Each grill
  pays the tong across the court from it and each point adds an animated burger at the bottom.

- **1× and pixel-snapped** (`GameConfig::with_pixel_snap(true)`, D1): one art pixel per window
  pixel at `RENDER_UNIT = 80`, nearest filtering, no faked scale. Every art sprite is drawn white
  with emissive 0 — only the particle bursts keep a paddle-side colour.
- **Collisions** (`src/knock.rs`, shared with the arena, no engine in it). Two tongs that touch
  while one carries jolt open, slide apart for `KNOCK_STUN_SECONDS` and send the patty back up
  the court at Pong speed. The slide matters: tongs left overlapping gripped and knocked the
  same patty without end. A fresh grip is safe for `STEAL_GRACE`. The computer knocks patties
  loose and never steals, because its timing is perfect. It also hesitates for
  `Difficulty::reaction_seconds` after a serve or a throw (or it
  would catch its own), and stands still that long to aim before a throw.
- **Playfield.** Tongs start at ±200 facing midfield. Grill sensors are 48×112
  at ±336. Misses rebound and invalid positions reset without points.
- **Open-hood grills:** the overhead charcoal carts have an outward-opening hood,
  a warming rack and slatted side shelves. Their 96×192 cells draw at native size;
  `idle` and `score` retain four 100 ms frames each. For visual sizing in the editor,
  select **Left Grill** or **Right Grill** and use the scale gizmo or
  **Transform2D → Scale** (native X=1.2, Y=2.4). `SpriteTiling` interprets that
  as a destination rectangle: fixed border pieces and repeating 32×32 middle
  sections keep the grate and hood details at native pixel size. The right cart
  swaps its left/right borders so both hoods stay outside. Idle and score clips
  still animate the whole assembly. Scale increments of 0.4 add complete 32 px
  sections; other sizes crop the final section. Move an enlarged grill inward to keep the
  hood in view; the separate goal sensor and scoring line do not move. The stock
  game spawns 96×192; `GRILL_CELL` describes the source art, not the resized prop.
- **Style SSOT:** `deion_assets/DEION_STYLE.md` via the `deion_assets -> ../../deion_assets`
  symlink (the working set's layout — the Cargo path dep `../../insiculous_2d` already requires
  it). AI art is quarantined (`ai_` prefix, `deion_assets/ai/` only). See §6 of
  `deion_assets/DEION_STYLE.md` for the policy on free and paid releases.
  **Tong is limited to free releases until Jesse's cleanup pass** (D3).
  The synced copies keep their `ai_` prefix.
  `deion_assets/scripts/check_no_ai_assets.sh assets` fails on a paid release that contains them.
  The exit is a hand-cleaned master under `deion_assets/sidescroller/…`, re-exported without
  the prefix, with the `sync.list` line moved to it.

## The 4-Player Arena

`src/arena/` is a mode of its own: `sim.rs` is the whole match with no engine in it (tongs, patties, grills, points, the CPU), `view.rs` the picture, `mod.rs` the room, the input and the cues. It shares the pause gate, the tong and grill art, `drive_tong` and `knock.rs` with the two-player game and nothing else: no physics, power-ups or achievements. `Format` says who plays whom: free-for-all gives every seat the grill facing it, and teams (P1 and P3 against P2 and P4) share the left and right ones. A grill pays its owner whoever puts the patty there, as in the two-player game.

- **Who holds a seat comes from the engine's `PartySeats`**, never from who is pressing something: a guest with still thumbs sends nothing. An empty seat is the CPU's, with the points it has.
- **Everyone plays in their own outfit, letters and color.** They come from `ctx.identities`; a computer's tong, and a guest who has chosen nothing, wears the bare grip of their side. `dress_arena` keeps only the sheets somebody wears in memory, since a grip is 20 MB. Teams keep the two team colors, so partners can be seen. The result keeps the winner's letters after they leave (`PartyResult`).
- **Each part of a step finishes for all four seats before the next begins**, and ties are settled by a roll, never by seat number. The test that plays hundreds of computer matches holds every seat and team to a fair share of wins; two past biases came from hashing a counter for dice and from guard spots worked out from the seat number.
- **Only the host's machine moves the format screen, the lobby and the result screen** (`MenuInput::read_local`). The classic modes and the title hear the first two seats (`CLASSIC_SEATS`).

## Music (Countertop Circuit, 2026-11)

Tong plays the original *Countertop Circuit* through the engine's conductor (`training.md` §
Conductor Pattern in the engine). Tong's part is `src/music.rs` — its moments and its
counts — standing on the engine's `GameMusic` (`engine_core::game_music`), which carries the
rules every game's song shares: the request, the match start's identity rule, the jam's latch
and the telemetry. The constants are in `src/constants.rs`, the tests in
`src/music_tests.rs`.

- **The song** is `assets/ai/music/ai_tong.mid` and its engine-saved sidecar: 32 bars
  in D minor at 128 BPM, with A/B/break/reprise, an independent lead, syncopated bass,
  chord stabs and synthesized drums. Editable MIDI Evil sources, original patches,
  deterministic regeneration and synthetic conductor auditions live in `music-source/`.
  The agent-authored score remains under `ai/music/`. Never hand-edit its map or fingerprint;
  use the Conductor panel or the public SongDocument save API.
- **The background** plays by itself from `init` on, through menus and under the pause
  menu; game pause is `time_scale`, and never calls `pause_song`.
- **Four bindings, four source identities**: a paddle hit triggers `hit` on the tong's own source and
  a goal `goal` on the game's — both walk the **one** shared `refrain` part (`Loop`,
  `quantize: Off`, so a hit sounds within a block of the contact), the hits on a short metallic contact synth and
  the goal on a low punch synth, so a goal continues the tune where the rally left it. Two balls
  hitting in one frame are two hits, and a frame holding a hit and a goal at the sensor
  triggers the hit before the goal — the hit pass runs before the scoring pass (`music_tests.rs` reads
  the order from `Music.triggered`, the test builds' record of the frame's calls); a miss outside the grates rebounds. A move up or down in the
  pause menu triggers `menu` on the menu's source, the `jam` counter-line (`Loop` too); it
  reads `MenuInput`, never the menu's selection, which follows a resting pointer, and the frame
  the menu opens jams nothing.
- **Movement feedback**: `move` walks its own `movement` part on a quiet short triangle
  patch, quoting D/F/A/C independently of the hit/goal cursor. Each tong's clamped target
  speed must exceed 15 pixels per second and actual travel must occur; onset or direction change triggers
  at most once per 180 ms. Steady holds, stationary tongs and clamped walls are silent.
  Humans and CPU use their tong's source. Pause, title return and restart reset the
  detector; an actual reversal during cooldown is consumed, never queued for later.
  A command becomes an onset/reversal only when physics produces travel.
- **The sources' lifecycle**: the two tongs are spawned once in `init` and never despawned —
  `start_game` resets their jaws — and no scene is loaded, so nothing in Tong
  ends a source, by construction; the editor's world replacement on Stop flushes them all.
- **A match start decides by the song in the slot** (`GameMusic::restart`, from `start_match`):
  none → Tong's is requested again; Tong's own, compared as the whole joined path → back to
  its top, so the first hit plays the refrain's first unit; another song (the Conductor panel's
  saved song in the editor bundle — an audition) → left alone, and Tong's triggers are sent to it
  anyway, refused and counted where it binds nothing.
- **In the editor** (`--features editor`, and `/playground/tong/`) editing is silent: the editor
  remembers and stops the song `init` asked for, the Conductor panel's transport is what plays
  while editing, and a Play session with no song open in the Conductor panel asks for Tong's song
  again on its first frame — the first match start then finds it in the slot and seeks it to the
  top (the own-song branch above); with a song open in the Conductor panel, that song is the
  session's music and a match leaves it alone. Stop ends it.
- **No recorded fallback.** A song that cannot play is logged once at `error` ("tong: the
  song could not play: …"), every trigger is refused and counted, and Tong is as silent as it was
  before it had music; each match start asks again (later failures at `debug`).
- **Telemetry**: every five seconds a `conductor=on …` line (the engine's
  `SongSnapshot::log_line`, the window's maxima taken, then the frame p95 and mean and the
  game's `hits`, `goals`, `moves`, `jam_units`, `refused`), at `info` when asked —
  `?telemetry=1` on the web page, `TONG_TELEMETRY=1` natively — and at `debug` otherwise.
  `init` ends with `tong: init complete`, the line the boot measurement stops on.
- **The bank** is `assets/soundfonts/ai_tong.sf2`, original finite MIDI Evil samples,
  under the 4 MiB ceiling. `scripts/prepare_soundfont.sh` delegates to the reproducible
  source build, with no downloaded bank fallback. MIDI Evil is needed only for source
  regeneration; runtime uses the committed closure. `music-source/README.md` documents
  rebuilding and installation through the engine's save API.

- The build with the player creator and the twin sticks is `/games/tong/v23/`. v24 adds outfits, letters
  and colors in the arena, and v25 adds independent movement and aim. v26 says what letters are for and names each color. The next game build is v27. The
  editor is `/playground/pong/v13/`; its next build is v14. A component of the game's own that a
  patty or tong carries must be registered, as `PattyMotion` is, or the editor drops it on Stop. Keep the previous playable version for rollback. The checks in
  `src/web_entry.rs` must agree for every later release.

## Work tracking

Open work lives on the **Studio Board** (https://github.com/orgs/beinsiculous/projects/1)
as issues in this repo. **Always pass `-R beinsiculous/pong`** — a bare `gh` command
resolves against the session's working directory, which is often the working-set root, so
it lists and files against the wrong repository.

```sh
gh issue list -R beinsiculous/pong
gh api repos/beinsiculous/pong/milestones --jq '.[] | "\(.title): \(.description)"'
```

Issues are grouped into **sprint milestones**; each description records the batch's
internal order and its gates. Take the next unblocked issue in a sprint, not an arbitrary
one. Claim by assigning yourself; close with `fixes beinsiculous/pong#N` in the commit.

**Unfinished work becomes an issue.** Anything you don't finish — work you deferred, debt
you created, a follow-up you spotted — is filed before you report done. Never buried in a
doc, never left as a bare `TODO:`, never dropped. The `file-issue` skill carries the shape;
`sprint-planning` groups issues into shippable batches.

## Review workflow

The adversarial-review skill lives in `.claude/skills/`. `review/` is shared by every session at once, so claim your own `review/<subject>/` with a plain `mkdir review/<subject>` (no `-p`: an existing directory belongs to another session and is never touched). Approved plans go to `review/<subject>/plan.md` and are reviewed via `scripts/request-review.sh plan review/<subject>/plan.md --reviewer=kimi` BEFORE implementation. Commits over 100 changed lines are gated by `scripts/commit-review-hook.sh`; `ADV_REVIEWED=1` asserts a code-mode review actually happened and is not a skip. Skipping is the developer's call, made in the last lines of the commit message (`Adversarial-Review-Skipped: <reason over 10 characters>` and `Skip-Signed-Off-By: <name>`); an agent never writes those trailers — it asks instead. `review/` is gitignored transients. NOTE: `scripts/request-review.sh` and `scripts/commit-review-hook.sh` are copies — the canonical ones live in the working-set root, not in `insiculous_2d`. Never edit a copy: fix the root's and re-copy, and `scripts/check-skill-parity.sh` there reports any repo that drifted.
