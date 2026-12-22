# Handoff: Create for Horizon (Rust rewrite)

Written 2026-11-19 at `main` 28f890a; brought up to date 2026-11-22 at `main` 75e6f22 after an overnight run of agent
waves (summary under "Overnight 2026-11-20/21" below). Read this first (after `AGENTS.md`), then `README.md`, `MODULES.md` and `MIGRATION.md`. Then load
the `minecraft-horizon-modding` skill (`~/.claude/skills/minecraft-horizon-modding/SKILL.md`), which holds the API
notes, the play-testing recipes and every gotcha found so far.

## Goal

Rewrite the Minecraft mod Create (6.0.10) in Rust for Horizon, the Rust reimplementation of Minecraft Java
Edition 26.3 (`github.com/horizon-rust/horizon`). It's a fresh rewrite, not a fork of Delete228's mixin-based
port. Every value, recipe and rule is ported from Create's own source, never from memory.

## Where it stands

**Released and in the registry (2026-12-20).** `v0.1.0-beta4` (mod 0.1.7, tag on `main`'s merge commit `7bb3073`) is
the latest GitHub release: `create_rs.hmod` (4.3 MB, SHA-256 `12640c12…c076`), `install.ps1` and `install.sh`.
The same file is `create_rs` 0.1.7 in Horizon's mod registry (horizon-rust/horizon-mods#1934, merged 2026-12-20 after
the licence block on 0.1.6 was resolved). The registry's own index
(`https://horizon-rust.github.io/horizon-mods/index.json`) lists it, but the launcher doesn't take that file as it is:
it accepts only the index whose SHA-256 is in Horizon's signed record, `https://dl.playhorizon.dev/dist/registry.json`.
On 2026-12-20 that record was still the one issued 2026-12-14, so launcher 0.2.111 didn't show the mod, and
playhorizon.dev/mods showed its own copy from the same day. Only Horizon can sign a new record; clearing the
launcher's cache (`%APPDATA%\horizon\mod-browser\`) doesn't help. To see whether a version is out to launchers, compare
the record's `issued_at` with the merge date. A registry update is a PR to
horizon-mods changing `mods/create_rs.toml` (new `[[versions]]` entry: version, file, SHA-256, changelog), with the
GitHub release link and build proof in its description; reviewers check `MOD-POLICY.md` (licence item 3 is the one
that blocked 0.1.6).

**The package carries none of Create's All Rights Reserved files** (since #15 and #16). Textures, models, sounds,
language text and Ponder's `.nbt` structures come from the player's Create jar through `[[jar]]`; the mod reads
Create's words by key (`ClientHost::translate`, `goggles::lang`) and Ponder structures by path at run time
(`mod/src/ponder/structure.rs`, `rules/ponder_structure.rs`). `build_content.prune_jar_copies` drops every staged file
whose JSON equals the jar's and every language entry whose text is the jar's. Left under `assets/create/`: generated
item definitions, 106 block states refitted for Horizon, the Water Wheels' wood models (Create's model as `parent`),
Ponder storyboards with language keys, 27 language entries of the port's own, Ponder's two MIT interface sheets. Don't
add a copy of a Create asset back: the registry will refuse the version.

**Mod id `create_rs` since 0.1.6 (2026-12-08).** Horizon's registry keeps `create` for Delete228's archived port. The
manifest owns `namespaces = ["create"]`, so content stays `create:`. Block entity types register qualified ids,
`create:<name>`: a bare name would get `create_rs:`. `Hooks::mod_mismatch` resolves the old id. Played: the
`create-new` world `agent-test-1208`, saved under `create` 0.1.4, opened without the missing-mod question. Its depot
loaded as `create:depot`, a new motor turned a shaft at 16 RPM, and on save the world recorded `create_rs` 0.1.6.
The installers remove an earlier beta whose manifest says id `create` and name "Create (Rust)".

**Breadth:** 225 of 246 Create blocks and items (91%), counted by `python tools/progress.py`. What's missing is
trains, minecart contraptions (blocked on Horizon) and a few list fields.

| Area | Done | | Area | Done |
|---|---:|---|---|---:|
| Kinetics | 52 / 57 | | Contraptions | 39 / 42 |
| Materials | 19 / 20 | | Schematics | 5 / 5 |
| Logistics | 41 / 52 | | Curiosities | 12 / 13 |
| Fluids | 18 / 18 | | Palettes | 39 / 39 |

**Code:**
- **Rules:** `mod/src/kinetics` is about 79,000 lines of pure Rust with 1,647 unit tests.
- **Glue:** `mod/src/` is about 81,000 lines, with 147 machine modules in `mod/src/machines`. It runs on Horizon's new
  mod API. Older glue goes through the compatibility layer in `mod/src/compat`; new code is written on the new API
  directly.

**The mod API migration is done.** The mod builds on `nightly-2026-12-06-11cd443` (Horizon `11cd443`, moved from
`f1bb66f` on 2026-12-09; before that from `0b14f8a` on 2026-11-24) and its published SDK (`sdk-11cd443…` on
`dl.playhorizon.dev`, so `HORIZON_SDK_BASE=https://dl.playhorizon.dev`). The pin is exact: it moves in a pull request
of its own (`AGENTS.md`, "The Horizon pin"), and `horizon-latest` is checked out at the same commit.

**The launcher must be 0.2.82 or newer.** Older launchers fail the game patch's crate (`horizon_patched`) with
E0603 on `TryIntoApi` (fixed in horizon-rust/horizon#18509; the report this session filed, #21119, was a false alarm
from launcher 0.2.71 and is closed). With launcher 0.2.108 the mod built on `f1bb66f` on 2026-11-24, patch applied, and
`v0.1.0-test3` (mod 0.1.2) was published. test3 fails to install (`unexpected package path: src/.../trains/README.md`: the packager takes only `.rs` and `.toml` under `src/`), so `v0.1.0-test4` (mod 0.1.3, 2026-11-25) replaces it, with the trains notes moved to `docs/`. There is no signed `sdk-f1bb66f...` release, so `horizon-mod build` is run on a copy of `target/package/` inside `horizon-latest/target/` with `.horizon/sdk/api` a junction to the checkout (it builds against the game checkout, no uses table). test1 and test2 are marked as no longer installing.
- **Parts:** 607 block Parts, 181 block entity Parts and 655 ItemParts.
- **Hooks:** 70 of the 75 old hooks are wired through `mod/src/compat`.
- **Old game calls:** 3 of 148 still return a neutral value (`block_states`, `data`, `held`), and no module calls
  them. `fluid_tanks` on a shared host can't see vanilla or other-mod tanks (`MIGRATION.md`).

**Play-test 2026-12-08 (`create-new`, the build of `01ef5e4` plus the fixes below):**
- **Works:** Blaze Burner heads, fuel clicks and blaze sounds; the flame under a basin scrolls; the Lit Blaze Burner's
  smoke, lava and crackle; block entity client ticks (cog hum); minecart contraptions (assemble, ride, set down);
  station binding, the Station and Assembly screens; Train Casing makes a bogey at offset 0; Super Glue (two clicks,
  then `Applying Glue...`, outline dust); `/station assemble` with a glued bogey + Railway Casing + Train Controls
  column ("Train assembled: 1 carriage"); Encased Fan flow particles (dark and orange specks over a campfire).
- **Fixed, waiting for the next build:**
  - The carriage anchor, both bogeys and the Peculiar and Haunted Bells had **no block entity**: `tools/block_entities.txt`
    was dumped before they gave one, so an assembled train drew nothing (its blocks left the world, `TrainPresent: 1b`)
    and the bells' swing (`54db4f6`) never drew. `tools/native_build.ps1` now reruns `tools/dump_block_entities.sh`
    (through Git Bash: PowerShell's `bash` is WSL's) before `gen_parts.py`.
  - A placed bogey drew only its plate: bogeys now have a block entity that draws the frame and wheels at rest
    (`train_draw::submit_ponder_bogey`, no longer Ponder-only), as Create's `BogeyBlockEntityRenderer` does.
  - Subtitles showed raw keys (`create.subtitle.slime_added`, `create.subtitle.cogs`): `tools/content/subtitles.py`
    names the 54 that no module did, from `AllSoundEvents`.
  - The plain Blaze Burner sent no particles and no crackle (`flame` stayed at 50 while the Lit one's lava rose): its
    client tick read `blaze` through `block_states().property`, which may fail on a client; it now falls back to the
    state's text, which the drawing reads and which works. Unverified until the build.
  - `/createdebug` (counters of the particle path, the compat gaps hit) and `/createdebug be X Y Z` (a mod block
    entity's slots, data slots and data as the server holds them; `data get block` shows only the data).
- **Verified on the rebuild** (block entity dump in the build): the burner's particles, fuel-burst flames and
  crackle; subtitles ("Cogwheels rumble", "Blaze breathes", "Peculiar Bell tolls", "Bogey wheels rumble"); the
  assembled train draws, is driven from its controls and departs a station; placed bogeys draw frame and wheels; the
  Peculiar Bell draws and swings; about 116 fps. The fan's dark specks over a campfire are right (smoking).
  The anchor block left by the train assembled on the old build, at (-7,203,20), has no block entity (orphan).
- **Depot and Press:** a Depot under a Press, both placed now, takes a right-clicked stack, the Press locks it and
  makes iron sheets into the output slots; an empty hand takes all of it back; a hopper fills a Depot. The rig at
  (10,200,-10) whose Press came from an older build (`Mode: 0`, `Since: 0L`, never `Running`) refused every put-down,
  even onto a re-placed Depot, and the ingots were gone; a fresh Press there fixed it. The cause in the old Press is
  not found. A refused put-down now gives the stack back (`depot::right_click`) instead of losing it (in build
  `native-f1bb66f-04c00f92ae24`; put-down and take-back re-checked there, the refusal itself could not be
  reproduced once the old Press was gone). `/createdebug be X Y Z` works in that build (it lists the slots).
- **Smoke pass of the 11-26 fixes** (build `native-f1bb66f-04c00f92ae24`): a Mechanical Arm places (no panic) and
  moves ingots depot to depot; a seat seats you (an invisible armor stand); honey bucket pickup; a backtank broken with
  a pickaxe drops with its air (`create:backtank_air 500`; by hand it drops nothing, `requires_tool`); Tree Fertilizer
  grows a tree and is used up; off-hand sand paper polishes rose quartz; copper shingles weather to oxidized; a smart
  fluid pipe takes a lava bucket as its filter without placing lava; a package leaves a Packager into an extracting
  funnel as an item; the List Filter screen draws with Create's textures. FPS fell to about 30 with 2016 dust and 409
  campfire smoke particles alive at once (steam heard 431 times): worth a look.
- **Fixed after the smoke pass** (build `native-f1bb66f-a2127a9b1c0f`):
  - The Wand of Symmetry mirrored only Create's blocks: `ItemPart::on_block_placed_by` fires for Create's items only.
    `Hooks::entity_place` (every block a player places) now queues the copies for any other block
    (`compat::world::entity_place` → `symmetry_wand::placed_other`). Played: oak planks at (33,201,-16) got their
    copy at (33,201,-18) across the plane mirror at z -17; planks placed there on the old build have none.
  - A stack put on a Depot shook while it slid to the centre (also reported 12-02). The client drew the lerp of each
    update's `PrevPos` → `Pos`, and an update lands partway through a client tick, so the item jumped a step ahead and
    back each tick. The server now stamps `HeldItem.Ticked` (the tick that moved it) and the client draws the slide's
    curve from that point (`depot::slide`), a tick behind as before; the turn follows the same clock. In game the
    stamp arrives (`Ticked: 95218L` mid-slide); whether the shake is gone is for a player's eye.
- **Not bugs:** "No structure attached to Bogey 1" was glue that never formed (see the glue note below). The flame
  draws only with a block above, as in Create.
- **Open:**
  - **Glue's second click:** after `Applying Glue...` a later repeat of the click selects that block as a new first
    corner ("First position selected"). `first_click` dedupes for one tick only; at 10 fps the repeat may come later.
  - Frames fell to about 10 fps with the fan and glue outlines running (`dust` particles: 95,000 in 22 minutes).
  - The Chain Conveyor package loop was not re-tested.

**Played in game on the nightly (`create-new`):**
- **Processing:** the Press making iron sheets on a Depot, the Millstone making flour, and the Mixer making
  andesite alloy in a Basin.
- **Item handling:** hoppers and chutes into Depots.
- **Goggles:** the overlay, with real text.
- **Wrench:** rotation, and sneak pickup.
- **Cog and shaft placement helpers:** snapping and the ghost.
- **Collision on moving structures:** you ride rope pulleys, pistons, bearings, windmills and elevators, and mobs and
  items get pushed and carried.
- **Speed:** frames are about 7 ms (140 fps).

**Waiting to be played:** riders moving with a structure when it snaps to the grid (`28f890a`). The test list is on
the Port Board row `collision-disassembly-shift`.

**Fixed after the 2026-11-22 smoke test (`target/smoke/smoke-1122.md`), not yet re-tested in game:** the Press not
pressing Depot stacks (`aed018f`: my `6827498` write order undid slot writes), invisible moving structures (`020cea5`:
the draw cache was keyed on the compat revision, always 0), shafts rolled against motors and gearboxes (`83f73f6`), the
Toolbox view bouncing items (`8659866`), the stock network seeing 0 links (`ae10b15`), the lava fan destroying items on a
failed lookup (`cc09448`). The mod's `eprintln!` warnings don't reach `latest.log`.

**Known bugs:** see the Port Board.
- A Depot under a running Press twice lost its whole stack, with no log line. Not found by reading the code;
  `change_mod_block_entity` now writes slots before data and stops on a refused slot write (6827498), which may or
  may not be it. Needs a repro in game: watch `data get block` on the depot every few seconds.
- Packages looping on the first Chain Conveyor wheel: not reproduced by a glue-level two-wheel test. Most likely
  the Frogport on wheel B never attached (placed by `setblock`): wrench-click it, then check A's routing table.

**Overnight 2026-11-20/21** (all type-checked and unit-tested; **none of it built or played yet**):
- **Compat:** `carried_stack`/`carried_items` (Clipboard pages, package addresses, wand), SNBT block entity reads and
  writes, fluid insert/extract, `use_as_player` (Deployer), screen blur, `fluid_tanks` for mod tanks, the Toolbox
  menu (a generic 9x4 chest view, clicks handled in `rules/menu_input.rs`).
- **Vanilla recipes through `recipe_for`:** fan smoking and blasting, the crafter, shapeless mixing, press compacting,
  saw stonecutting, the blueprint, attribute filters. The baked tables are gone.
- **Package logistics part 2, all of it:** Stock Link, Stock Ticker (`/stock`), Redstone Requester (`/requester`),
  Item Hatch, Factory Gauge (`/gauge`), 19 Table Cloths and the Shopping List (`/cloth price`); packager arrivals
  fulfil promises.
- **Contraptions:** the Mechanical Roller (value-box filter and mode, three paving modes), seat riders carried and put
  back on set-down, the piston restarts its actors on reversal, bells, campfire smoke, dispensers and droppers as
  actors (their vanilla sound ids were written from memory: check them).
- **Neighbour events:** about 20 blocks read redstone on `neighbor_changed` (`mod/src/signals.rs`,
  `rules/signals.rs`) with a 20-tick heartbeat; diodes, observers and the display link still poll, on purpose.
- **Chain Conveyor:** Frogports jump to the opposite chain when a wheel reverses.

**Left:**
- play-testing everything above (test plans are in the merge commits' agents' notes and on the board rows);
- trains: the rules are merged in three parts (`rules/trains/`) and the glue in three: part 1 (`a1e4d19`, track), part 2 (`4c953e7`,
  station, signal, observer, bogeys, Train Casing, schedule item). **Part 3 (merged `d46b3b5`, unplayed; a moving carriage sends only its
  pose, `d4a15f4`; seats on a carriage carry riders, `ab1473a`):** assembly and
  disassembly at the station, `Railways::tick` from the level tick, trains saved in the level attachment `create:trains`, each carriage
  drawn by an anchor block entity in an invisible block that follows it (`create:carriage_anchor`, why in `docs/trains.md`),
  bogeys with turning wheels, carriages solid (`solid::Sample::Oriented`), driving with W/S/A/D/Space/Sneak (a click on `create:controls` or
  `/train drive`), the station's schedule slot and `/train`. To check in game: assemble a two-bogey carriage with Train Controls on a
  straight station track (`/station assembly`, Train Casing on the track, Super Glue, `/station assemble`), watch the carriage appear on
  the next tick, `/train drive`, drive, `/train info`, stop at a station and `/station disassemble`, save and reload with a train standing
  still and one moving, ride a slope or a curve (pose and bogey angles), a Schedule in the station slot, and the frame time with a long
  train (the anchor's update tag carries the structure every other tick while moving). **Part 4 (merged `85f95cb`, unplayed):** carriage cargo and fuel (`train_cargo.rs`), mobs seated on carriage seats as conductors, handing a Schedule to one or to a Blaze Burner (`train_riders.rs`), the Train Doors opening at a station by its door control (`train_doors.rs`, `/station doors`); Display Link sources and `/train relocate` (merged before it). **Part 5 (client visuals, merged, unplayed):** the edge point overlays on the track (held item and placed), the station's flag and assembly spots, picking a point on a curve with the cursor (`create:curve_click`), a Wrench click on a carriage starting a relocation with its preview line and "Can relocate to here" message, and the Train Hat on seated conductors (`train_overlay.rs`, `train_hat.rs`). The test lists are in `docs/trains.md` ("Glue part 4", "Glue part 5"). Left for later: `docs/trains.md`'s "Next".
  Catnip's `intersect_ranged` and `intersect_sphere` are reconstructed, unverified (see its README);
- merged 2026-11-23, unplayed: Deployer schematic printing on structures (`fc27597`), Factory Gauge links to
  Redstone and Display Links (`42abf2c`), structure clicks cancelled on the client, real reach, saved disabled
  actors and elevator floor choice (`22f24bd`); a chest, barrel or shulker box on a structure opens a chest view of
  its slots (`0c1b52c`);
- Ponder: bearings, glue, belt items, pulleys, deployers, arms and particles animate (0d8653f). Then: `modifyBlockEntityNBT`
  (the `put*`/`writeEnum`/`saveOptional` calls become an `nbt` op the player merges into the drawn block entity, so
  every renderer that reads the key Create saves shows it), `setFilterData`, Harvester/Roller `setAnimatedSpeed`,
  `flapFunnel` (and the flap `createItemOnBelt` ends with), `incrementBlockBreakingProgress` (crack texture over the
  block, ten calls break it, with crumbs), fluid particles (honey, chocolate), item entity discards, and the particle
  constants now follow Horizon's ports of the vanilla classes. Then (unplayed): fluid in Fluid Tanks
  (`rules/ponder_fluid.rs`; the tank blocks come from the scene's structure file, `ponder_assets.tank_data`),
  `modifyBlock` that reads the old state (an `update` op `ponder_assets.expand_properties` resolves against the
  structure), `toggleControls`, the filter and scroll input boxes (read from the Ponder library's bytecode:
  `tools` has no disassembler, the constants are in `highlight_box`), nixie text, the postbox flag, the controls'
  `Disabled`, a press's item particles, the display link's bulb pulse and the fluid pipe's `getAxisState`;
  `propagatePipeChange` is counted as having nothing to draw (the pipes' flow isn't drawn). `python -m unittest
  tools/test_ponder.py` checks the generator's pure parts. Then (unplayed, skips 560 to 426): the Mechanical Crafters
  run in the replay (`rules/ponder_crafter.rs` drives `crafter_grid` tick by tick; `ponder/crafters.rs` is the glue;
  inventory puts, `setCraftingResult`, `connectCrafterInvs`, `checkCompletedRecipe`, `ejectWholeGrid`, covers, redstone
  from toggled neighbours; results go to a Depot or Belt as scene items, ejects drop as item entities; the crafter
  renderer counts from the scene tick), Display Board text and dye (parts worded from the client's language at draw time),
  a basin's `VisualizedItems` (`rules/basin_output.rs`) and a depot's `HeldItem`, Brass Tunnel mode and filters (filter
  items drawn by the value box renderer from the state it is given), fluid in Item Drains, Spouts and Basins
  (`ponder_fluid::Vessel`), and `chaseBoundingBoxOutline` (drawn at its final box, the chase not animated). Then
  (unplayed, skips 426 to 268): the generator runs `break`, `continue` and `return` (helpers hand back values, so
  `getTunnelFilterVec` and friends resolve), `null`, hex literals, `LinkedList`/`List.of`/`Couple`/`Collections.reverse`,
  a Direction's `getAxis`/`getOpposite`/`getClockWise`/`getNormal`, `FactoryPanelPosition`, `PackageStyles.getDefaultBox`
  and `AllFluids.X.get().getFluidType().getBucket` (so the hose pulley's water loops, the vault, crafter and tunnel
  loops, the package belt items and the smart pipe's bucket filter now replay; the `continue` in the arm scene is now
  honoured), `changeSignalState` (`State` by name: the signal's indicator reads it), `animateBogey` (an `animate` row
  of kind `bogey`: `rules/ponder_bogey.rs` turns the scripted distance into the wheels' angle and `train_draw.rs`'s
  `submit_ponder_bogey` draws frame and wheels for a scene's bogey blocks, as `BogeyBlockEntityRenderer` does),
  `startProcessingBasin`, redstone wires set to power 15; counted as having nothing to draw: the Fluid Valve's
  `onSpeedChanged(0)`, `removeShadow`, `debug`, and `modifyEntities(ItemEntity.class, e -> { if (e.getY() < 1) ... })`
  (items the scene's own machines drop; the player makes none). **Skips 61 to 5 (unplayed):** `ponder_storyboards.py`
  (invoke: `python tools/ponder_storyboards.py <create-java-src> <create-1.21.1-6.0.10.jar>`; `PONDER_DEBUG=1` prints the
  source text of every call it can't replay) now replays: `animateTrainStation` (`ForceFlag`, which a virtual station reads
  as `trainPresent`; the structure's `TargetTrack`/`TargetDirection` come through `ponder_assets.station_data` as a
  `stations` row; `archive.rs` writes the track's shape, `assembling` and the flag's chase into `ponder::STATION`, and
  `train_overlay.rs draw_station` has a scene mode that reads those instead of the world: the flag and the station marker on
  the track draw, the chase is `rules/ponder_station.rs`, replayed from a log of what the flag wanted so scrubbing is exact.
  Not drawn in a scene: the assembling spots (they need a scan of the scene's track)), `conductorBlaze` (`TrainHat`, which
  `burner.rs` already draws), `glueBlockOnto` (a `show` that merges onto the section, as `showSectionAndMerge`, from the
  Ponder library's `DisplayWorldSectionInstruction`), `configureStabilization` (a `stabilize` row: the section's blocks keep
  their orientation and slide as the anchor goes round, `rules/ponder_stabilize.rs`; exact for a turn about one axis, which
  is all the Bearing scene does), the `for` over `FluidPipeBlock.PROPERTY_BY_DIRECTION.values()`, water wheel materials
  (`applyMaterialIfValid` writes `Material`; both wheels draw the model of that wood, `rules/wheel_material.rs`, with one
  generated model per vanilla wood and wheel from `tools/wheel_woods.py` in `build_content.py`; clicking a wheel with planks
  still doesn't set it in the game), the millstone's input (a `grind` row, from the item going in to its going out: one item
  particle a tick on the ring of `MillstoneBlockEntity.spawnParticles`, `rules/ponder_grind.rs`, while the millstone turns; it
  draws no item in Create either), the ejector's `activateDeferred` (`LaunchedAt`, the lid from `rules::scene_lid`), the hose
  pulley's `fill` (its `Tank` data; nothing in Create or here draws it, the pump's later drain is scripted by the scene), table
  cloth items and shops (`Items`, `RequestData`, `Facing`; the shop shows its goods). Counted as nothing to draw: the three
  Factory Gauge panel edits (the port's gauge draws only its arrows, not the item, bulb or count). **Still skipped (5
  `modifyBlockEntity`, all in `package_frogport`):** `FrogportBlockEntity.startAnimation(box, true)` twice (the port's frog
  aims its tongue from the real world's chain conveyor, `chain_conveyor::exact_location`, and a scene has no conveyor), the
  chain conveyor's `boxTransfer` twice (packages riding the chain are in-memory runtime state the structure file's data is
  not loaded into) and the packager's `heldBox = EMPTY`. **Entities (skips 268 to 61, unplayed):** parrots, minecarts, `hideElement` and the
  `createEntity`/`modifyEntity` leftovers all replay now. The generator (`special()`, `create_mob()`) emits `birb`,
  `birb_pose`, `birb_conductor`, `cart`, `mob`, `mob_data`, `entity_move`, `entity_turn`, `entity_hide`, `poi`, `item_motion`
  and `item_set` rows (the chain conveyor scene's own `ChainConveyorParrotElement` becomes a plain `birb`);
  `rules/ponder_entities.rs` holds the timelines (a linear `Track` for `moveParrot`/`moveCart`/`rotateParrot`, the 10 and
  15 tick `Fade`, a parrot's head easing toward the point of interest, `Thrown` items whose velocity or stack a scene
  changes, the minecart's boxes) with tests, and `archive.rs`'s `frame()` replays the rows into `Frame::creatures`.
  **How they draw:** the new API's `Scene` takes `entities` and a clock (`SceneEntity`, `GuiEntity::Kind { kind, data }`,
  `SceneClock`), but the old `Host::draw_scene` takes blocks only, so `HudBatch::scene_entities` / `scene_clock` carry them
  and `compat/client.rs hud_scene` takes them into the next scene. Parrots, the sheep and the blaze draw as the real
  living entities of their type (vanilla renderer and layers); a parrot's pose is its saved data (`OnGround` unless
  `FlappyPose`) and its yaw/pitch; `DancePose` needs a jukebox a scene entity can't have, so the head sways instead;
  `FaceCursorPose` has no cursor and faces the camera. **A minecart is not a living entity**, so `SceneEntity` can't
  draw it: it draws as boxes (`cart_boxes`, from the vanilla model's floor and walls, plus a chest or furnace body) by
  the scene's proxy block entity (`render.rs store_cart`/`draw_cart`), as item entities already do. **The conductor
  birb's Train Hat:** the hat layer (`machines/train_hat.rs`) looks entities up by id, and a scene entity has none, so a
  conductor is made with `minecraft:scale` 1.003 (`ponder_entities::CONDUCTOR_SCALE`) and `wears()` accepts that scale.
  To check in game: the Belt, Fan, Roller, Cart Assembler, Train, Track and Deployer scenes (a parrot's eyes follow the
  point of interest; the head easing rate `CHASE`, the camera-facing yaw sign, and whether a made-for-drawing parrot
  stands (`OnGround`) or flaps are guesses; the scale-attribute data and the conductor hat showing on the scene parrot;
  whether the scene entity animates with the clock I pass (tick of the scene, id 1); the cart's box sizes and
  orientation (long side along x at yaw 0, `rotateCart`'s sign), and the vertical position of a parrot made with
  `topOf`). A parrot (or cart) parked far below the scene (`moveCart(.., (0, -100, 4), 0)`) is out of sight. Not ported:
  the chain conveyor parrot hanging under the chain with a wrench, `rotateParrot`'s x and z, `FaceCursorPose` following
  the real cursor, the sheep's walking animation;
- minecart contraptions (blocked: nothing can draw a structure on a vanilla minecart);
- merged 2026-11-23, unplayed: clicking levers, doors, trapdoors, gates, seats, Deployers and Controls on a moving
  structure (`006778e`); items carrying frequencies and orders, the gauge click picking the panel, arrows, `/gauge move`
  (`01b5a40`); Mixer brewing (`507bcfc`; the brewing recipe JSON field names are a guess), pumps and pipes joining
  other mods' tank block entities (`b67432a`; cauldrons stay unconnected, as in Create 6.0.10);
- the Boiler's particle flood (Port Board `boiler-particles`): needs an in-game look first.

Testers got Create's art in the release files up to `v0.1.0-beta3`. Since then the package carries none: `[[jar]]` in
the manifest has the launcher layer `assets/create` from the tester's own Create jar, downloaded from Modrinth by its
exact hash the first time (horizon docs: reference/manifest.md, "Original Java jar layers").

## Sounds

2026-11-26, branch `worktree-agent-ae8a0a0f278ce93c2` (type-checked and unit-tested only, **not built or heard in game**).
Create's `sounds.json` and `.ogg` files were already staged, but 51 of the 79 events (68 entries plus 11 `_compounded_` layers) were never played. Now:
- **One helper for every `create:` sound:** `util::create_sound(host, "mixing", at, volume, pitch)` and `create_sound_at(..,
  pos, ..)`. The rule is `rules/sound_entries.rs` (`ENTRIES`, `plays`): a wrapped entry (`playExisting`) plays its main event
  and every `<name>_compounded_<i>` layer, each at the layer's configured volume and pitch times the caller's; a custom entry
  is one event; the mixer group comes from the entry's category. The trains' own calls (`track*`, `train*`, `steam_engine_whistle`) use it too
  now (2026-11-30).
- **Ambient hum:** `rules/soundscape.rs` (pitch groups, which blocks report, nearest/loudest volume, mean position, cadence)
  and `machines/soundscape.rs` (client glue: `block_entity_client_tick` of every kinetic block entity reports, `client_tick_post`
  runs the scapes, `ClientHost::play_local_sound` plays; loops are faded and restarted, see the module's notes). The crushing
  wheel controller and the millstone send `Busy` in their update tags for it.
- **What to listen for:** a running cogwheel or gearbox rumbles (`cogs`) and a running machine (press, mixer, saw, belts, ...)
  hums (minecart-inside loop); both get louder with more machines near, quieter with distance, cut off past 16 blocks. A
  Millstone with grain, or a crushing wheel with an item, clatters (`crushing_1/2/3`). Wrench: a click on a block that turns
  makes `wrench_rotate`, sneak pick-up `wrench_remove`. Press, depot slide/plop, funnel flap, crafter click/craft, Mixer (every
  tick at the bottom, every other tick below 65 RPM), Saw (wood or stone), hand crank, Sticker and chassis slime, bearing/piston/
  gantry/pulley/elevator assemble and disassemble (bearings and pistons ring twice, as Create does), controls and elevator
  floor clicks, Schematicannon launch and finish, steam whistle chiff, engine stroke hiss, backtank low/empty (deny + steam),
  cardboard sword bonk, Worldshaper zap, copper diving gear equip, postbox flag, clipboard check/erase (`/clipboard check|uncheck|toggle`).
- **Not done (and why):** the whole `train`, `train2`, `train3`, `whistle_train*` family are done below, apart from the arrival
  sounds' `RESONATE` game event. `blaze_munch`, `frogport_open/close`, `sanding_long`, the standing bells' own sounds and
  `scroll_value` on the value board are done in "Leftovers 2026-12-02" below.

### Train sounds (2026-11-30, branch `worktree-agent-a6693d0b09fd85aea`; type-checked and unit-tested only, **not heard in game**)

`rules/trains/sounds.rs` (`CarriageSounds`, `ArrivalSoundQueue`, the honk, with tests) and `machines/train_sounds.rs` (glue). What plays:
- **Client, every carriage anchor tick:** the rolling loops `train`, `train2`, `train3` (speed, distance and approach factors; one carriage
  per train owns the loops; `train3` takes over when the camera rides the carriage), `steam` puffs from the leading carriage and the hiss when
  a train stops, via `ClientHost::play_local_sound` loops that are faded every tick and restarted when their pitch or place moves.
- **Honk:** left control while driving a train sends `create:train_honk`; the server finds the first steam whistle (`determineHonk`) and tells
  the players near it; the client plays `whistle_train_manual(_low)` as a loop with `_end` sounds at 19 and 5 ticks left.
- **Arrival (server):** `Navigation.announceArrival` walks the carriages' bells, note blocks and steam whistles (`whistle_train`,
  `whistle_train_low`, vanilla bell, note blocks, Haunted Bell) two ticks a step, on the neutral group at 5x volume, main event only, as Create
  does (so not through `create_sound`). `docs/trains.md` glue part 7 has what to listen for and the approximations.
- **Anchors carry `Index`** (the carriage's place in its train) so the client knows the leading carriage.

## Play-test fixes 2026-11-30: items and world

Branch `worktree-agent-a3e3d5a62f060ad5d` (type-checked and unit-tested only, **not built or played**). What to re-check in game:
- **Tree Fertilizer, Wand of Symmetry (first click):** both never ran on a plain right click on a vanilla block. `compat/items.rs
  use_on` only forwarded a click to the old `use_item_on` hook when the player was sneaking, and a block of ours was the only other
  way in, so a sapling, grass or stone never reached them. It now forwards every click on a block that is not `create:`
  (`rules::click::item_use_reaches_old_hook`). Check: fertilizer on an oak sapling grows the tree and is used up; wand on a block sets
  a plane (action bar), then placing and breaking copies across it. Other items that act on vanilla blocks (filters, Sand Paper on a
  vanilla block, the wrench's sneak) reach their hooks the same way now.
- **Honey and Chocolate buckets:** `tools/content/fluids.py` had `bucket: false` in the fluids' `world` object, so Horizon gave the
  fluid no bucket id and an empty bucket could not scoop the source. It is `true` now, which makes `create:honey_bucket` and
  `create:chocolate_bucket` itself (the explicit item entries are gone; only their item definitions stay). Check: scoop both sources,
  pour them, and that neither bucket is listed twice or missing from the creative tab. The committed `content/` copies of the fluid and
  item files are old-loader leftovers and were left alone (the build regenerates them).
- **Copper shingles and tiles weather, wax and scrape** (`machines/copper_weathering.rs`, `rules/copper_weathering.rs`): a `random_tick`
  Part hook (added to `parts.rs`) steps an unwaxed block one stage with vanilla's chance (0.0569 per tick that hits it, neighbours
  within 4 count, vanilla copper included); the unwaxed non-oxidised blocks declare `random_ticks`. Honeycomb waxes, an axe scrapes
  or takes the wax off. Check: `gamerule randomTickSpeed 3000` turns a lone shingle exposed within about a second or two, slabs and stairs
  keep their `type`/`facing`; a waxed one stays; the axe works (not while sneaking, and takes no wear).
- **Sand Paper with the paper in the off hand:** `take_items` can't take from the off hand and fails in the player's own turn, so
  the item in the other hand was never taken. The take and the polished item are owed to `level_tick_post` now (also when the
  take is refused in the hook). Check both hands, a stack of 2, and the floor item.
- **Smart Fluid Pipe with a lava bucket:** a cancelled `right_click_block` answers PASS, which Horizon sends on to the bucket's own
  use. `lib.rs` now answers Consume for every cancel of ours. Check: a bucket on the filter slot sets the filter and places nothing. The
  slot is small (`SmartPipeFilterSlot`): a click beside it places the fluid, as Create does. If the filter still isn't set, the
  value box's hit test is next.
- **Display Link Speedometer to Nixie Tubes:** not found by reading. The text ("16 RPM", two characters to a tube) is right (new test);
  "0 0" is the tube showing redstone, so the text never arrived. Check the link has its source (right-click it once), then watch
  `/data get block` on a tube for `CustomText`.
- **Schematicannon "0 / 0":** Create resets both counters in `resetPrinter` too (its screen shows a bar only). The chat summary now keeps
  the totals of the last print (`LastPlaced`, `LastTotal`).
- **Crushing recipes for other mods' metals** keep Create's `neoforge:not(tag_empty)` guard (`crushed_osmium.py`), which Horizon
  honours, so the 27 recipes no longer log `invalid ingredient` on the first crushing lookup. Check the log is quiet and that a tag with
  members brings the recipe back.

## Building and testing

- **Build:** `powershell -File tools/native_build.ps1`. It stages the package (checked against the user's Create jar;
  the art itself comes from the `[[jar]]` layer at run time), builds against the nightly and installs into the `create-new` instance.
  - It takes about 20 to 25 minutes, so run it in a visible window. It writes `target\native-build.exit`, and the
    launcher's log is `%APPDATA%\horizon-launcher\native\build.log`.
  - The old home-built developer version and SDK (`developer-6888…`, a local `horizon-sdk` folder rebuilt by
    `tools/dev_horizon_build.ps1`) are a fallback through `-Version` and `-Sdk`.
  - `-Instance <name>` picks the instance; the default, `create-new`, is the main machine's.
- **Check:** `bash tools/check_module.sh all` runs the rules tests (the oracle's parity tests included) and the whole
  mod's glue tests against a Horizon checkout at the pin (`11cd443`): see "Where things are" for how it's found. It
  takes about 20 seconds when warm; the first run compiles the mod API (several minutes).
- **Lock file:** `mod/Cargo.lock` is committed. Remake it with the launcher's `native-lock`, then
  `python tools/pin_lock.py`.
- **Game patches:** `[[native.mixin]]` rows in `mod/horizon-mod.toml`, with helpers in `mod/src/mixins/`. Today's
  only one is `local_player_solid`, a HEAD patch on `Game::remote_send_state` that collides the local player with
  moving structures.
- **Launch for testing:** use the horizon MCP `play` tool on your test instance (`create-new` on the main machine)
  with control on, then `game_wait_ready`. Without the MCP: `horizon-launcher play --instance <name>` with
  `--arg --control-socket --arg <file>`, and drive it with the build's `horizon-ctl`.
  The user often plays in the same window. Before driving the player, count down in chat (`tellraw`, 5 seconds), and
  say in chat when they can move again.

## Where things are

The tools find what they need the same way on every machine. Paths on the main machine (leanwrldd's) are in the last
column; elsewhere, put a checkout beside the repository or set the variable.

| What | How the tools find it | On the main machine |
|---|---|---|
| This project | — (`origin`: `github.com/leanwrldd/Create-Horizon`; branches in `AGENTS.md`) | `C:\Projects\Create-Horizon` |
| Horizon source at the pin (`11cd443`, read-only) | a `horizon-latest` folder in any folder above the repository, else `$HORIZON_LATEST`, else `~/Claude/Projects/horizon-latest`; or the script's argument. Any checkout or worktree at the pin will do. | `C:\Users\latif\Claude\Projects\horizon-latest` |
| `cargo-horizon-mod` (for `check_content.py`) | `horizon-latest/target/debug`, else PATH (`cargo install --locked --path crates/cargo-horizon-mod` in the pin's checkout, as CI does) | the checkout's debug build |
| Create's jar (models, textures, lang; never committed) | `stage_package.py`'s argument, else `$CREATE_JAR`, else the launcher's `horizon-mods\create-resources\create-1.21.1-6.0.10.jar`. Modrinth, sha512 in `mod/horizon-mod.toml` `[[jar]]` and in CI's `CREATE_JAR_SHA512`. | `%APPDATA%\horizon\horizon-mods\create-resources\` |
| Create's Java source (sparse, `mc1.21.1/dev`) | the generators' argument | `C:\Users\latif\Claude\Projects\create-java-src` |
| Ola's port (MIT, design ideas; uses Parts) | — | `C:\Users\latif\Claude\Projects\create-horizon-ola` |
| Delete228's port (MIT, reference) | — | `C:\Users\latif\Claude\Projects\create-horizon-ref` |
| Launcher (not on PATH) | `native_build.ps1` | `%LOCALAPPDATA%\Programs\Horizon Launcher\horizon-launcher.exe` |
| Test instance | `native_build.ps1 -Instance` | `%APPDATA%\horizon\instances\create-new` (log: `logs\latest.log`) |
| Play-test screenshots (not committed) | — | `target/smoke/` |
| Port Board (task list; rows in its database) | — | `https://claude.ai/artifact/YGFoFYxhHFMELsUzYxt35D` |

## Rules

- **Never build or test in an instance that holds real worlds.** On the main machine that is `horizon` (the user's
  worlds and Delete228's `create` mod) and `create-dev`; use `create-new` there, and a disposable instance elsewhere.
- **Don't quit or kill a game you didn't launch,** and don't native-build into an instance the user is playing in.
- **Commits** are authored by the person running the agent, with no Co-Authored-By or other AI attribution lines
  (`AGENTS.md`, "Commits").
- **Long jobs** (10 minutes or more) run in a visible PowerShell window. Don't poll them; the user reports back.
- **No unprompted browser or preview checks.**
- **Create's art is never committed or packaged.** The `[[jar]]` layer supplies it from the player's own jar; the
  package carries only what the port changes or derives (see `mod/NOTICE.md`).
- **Thin glue:** every decision, number and table goes in `mod/src/kinetics/src/rules/` with unit tests. Glue only
  reads the world, calls the rules and applies the result.
- **Agents:** Sonnet on medium effort, each in its own worktree (`.claude/worktrees/<name>`). In-game tests go to an
  agent, with the chat countdown.

## Merging an agent's branch

An agent's branch goes through a pull request into `develop`, like any other work branch: see `AGENTS.md`
("Branches" and "Pull requests"), which also lists the regeneration and checks to run before opening it. After the
merge, update the Port Board rows (writes pinned with `if_version`), then remove the worktree and branch.

Don't run `tools/gen_content.py` over all of `content/`. The script has moved on to a `properties` shape format that
the committed files don't use yet, so a full run rewrites about 110 files that have never been tried in game. Edit
single files instead, and keep the script in step.

## Play-test fixes 2026-11-30: arm, seats, backtank

Type-checked and unit-tested only; re-check in game:

- **Mechanical Arm placement panic** (`compat: no host at registration time`): `events::block_entity` runs with `Adapter::None` (a client's
  placement prediction has no host). `Adapter::level` and the other world reads now answer nothing when there is no host
  (`host_opt`), and the arm leaves its `SyncTime` out of the first data when the time reads 0. Place an arm in survival and creative; `latest.log` has no "panicked".
- **Seats never seated**: Horizon's `Game::seat` refuses a `minecraft:marker` as a vehicle (`Marker.couldAcceptPassenger`), so `/ride` failed.
  The seat entity is now a `minecraft:armor_stand` with `Marker`, `Invisible`, `NoGravity`, `Silent`, `Invulnerable`
  (`rules::seat::SEAT_ENTITY`). Re-check: empty-hand click sits, sneak gets off, mobs and structure seats (carriage, contraption set-down)
  still work, the rider's height is unchanged, and no armor stand is visible or can be hit.
- **Broken backtank dropped nothing**: the backtank blocks have `item: false`, so the content generator wrote no loot table. Added
  `LOOT` in `tools/content/backtank.py` and the two tables. Air comes back through `loot_drops`, which now also uses the air the tank's
  tick last remembered (the block entity may be gone by then). Re-check: survival break with a pickaxe returns the item with its air bar;
  creative drops nothing (the game's loot hook doesn't hear creative breaks, as in Create); the wrench pickup and the sneak-click still equip it.
- **Rider shifted 0.26 on a piston stop**: not a bug. Create disassembles a piston at once on speed 0 and
  `moveCollidedEntitiesOnDisassembly` carries the rider by the distance the blocks snap (test added in `rules/solid.rs`).

## Next steps

0. Known since beta4:
   - In Ponder scenes, shafts, cogwheels, gearboxes, belts and the Hose Pulley didn't draw. Fixed; shafts, cogwheels, gearboxes
     and motors seen right in game on 2026-12-22 (`native-11cd443-a31c989d7a7f`). Two causes. A block the scene draws itself stood in the scene as `minecraft:barrier`, and Horizon
     asks only the parts of a scene block's own state to draw its block entity; the stand-in is now a belt state (empty
     model) marked in its data (`ponder/render.rs`, `PROXY`, `is_stand_in`). And scene states were looked up in
     `Host::block_states()`, which the compatibility layer answers with nothing, so every block had its default state;
     they are now named as `/setblock` does (`create:shaft[axis=x]`). A machine in a moving section also draws its own
     parts. That build then showed belts and tank fluids as noise: Horizon's terrain models and fluid boxes name a layer of
     the world's textures, and a scene is drawn with the GUI's atlas. In a scene (`BlockEntityDraw::in_scene`) a belt is
     now its plain model (it doesn't scroll, isn't dyed, and an andesite casing looks brass) and a fluid a box of its still
     sprite. Pipes also had no arms (`fluid_pipe_attachments::scene_rims` works them out from the scene's blocks) and the
     Hose Pulley's hose never moved (`hose_pulley::scene_offset`). These four were seen right
     in game (`native-11cd443-899fa57d18c8`). Turning parts of a block that slides or turns with its section circled the place
     it came from: the game spins finished geometry about a pivot in the block's own cell, so the pivot now follows the
     section (`rules/ponder_pose.rs`); seen right in game (`native-11cd443-0ac8b34aed1b`).
   - The schematic hologram drew grey cubes for the same reason (`Host::block_states()` is empty): fixed in #20, seen right in game.
   - Planks clicked on a Water Wheel, small or large, change its wood (`large_water_wheel::apply_material`), and the small one
     now sends its `Material` to clients. Seen in game on 2026-12-22 (`native-11cd443-21f50a5d8c65`): both wheels, the large
     one through a structure block; the wood is kept over a restart.
   - A block that takes a click with a block item (planks, casings) showed one fewer in a survival player's hand until the
     inventory was next sent: the client predicted the item placed. `machines/click_client.rs` answers the click on the
     client (`rules::click::block_takes`). Seen right with planks and with casings on a shaft, cogwheel, pipe and belt.
     A new block that takes a block item needs a line in that rule. The Bracket and Creative Crate still have
     the gap.
   - The Hand Crank's wind-up and run-down and the Sand Paper's first-person pose (#14) were seen right in game on the beta5 build
     (`native-11cd443-29c5e6ee75b9`).
   - The `create-new` test instance had a leftover resource pack, `resourcepacks/create_rs-assets`, from the old
     first-start-download experiment, turned on in `options.txt`; it shadows the package and the jar. Keep it off.
     The local branch `feat/first-start-download` is superseded by `[[jar]]`.
1. A native build of `main`, then a broad smoke test: launch, `latest.log` free of panics, frame time.
2. Play-test the overnight work: the Clipboard, the Toolbox menu, fluids (pump, basin, tank), the fan and mixer with
   vanilla recipes, a Stock Ticker order end to end, seat riders, the Roller, redstone on gearshifts and funnels.
3. Play-test the rider shift (`collision-disassembly-shift`), plus the gantry and moving stairs.
4. The Depot under the Press and the Chain Conveyor, with the repro notes above.
5. Trains, part by part.

## Play-test fixes 2026-11-30: logistics

From the play test on about `83aaba9`. Checked against Create 6.0.10 source; type-checked and unit-tested only, not played.

- **Belt into a vanilla chest, tunnel beside a chest (not changed):** Create does neither. `BeltInventory.resolveEnding` and `BeltTunnelBlock.hasValidOutput` ask for a `DirectBeltInputBehaviour`, which only Create's own block entities have, so a belt ending at a chest ejects onto it and a tunnel stays `straight`. Put a funnel or chute between. Re-check only that the belt ejects (not deletes) the item.
- **Plain extracting funnel on a chest (not changed):** `FunnelBlockEntity.activateExtractor` drops the item entity 0.25 in front and 0.45 down (`rules::output_of`), as seen. Only a funnel on top of a belt (a belt funnel, extracting) puts items on the belt.
- **Package vanished after packager to funnel (fixed, unconfirmed cause):** `util::spawn_item` lost the stack when the summon refused its item compound (package components); it now falls back to a plain summon then `set_item_entity`. `funnel::extract` puts the stack back when the drop fails and `push_to_belt` no longer ignores a refused put-back. Re-check: packager (facing east) with a chest behind, redstone toggled, extracting funnel east, then a depot: the package must lie in front of the funnel or on the depot. If it still vanishes, read `latest.log` and `data get block` on the packager right after the toggle.
- **Brass Funnel value box (fixed, partly):** the frame was drawn only under the crosshair; every box of the face looked at now gets a dim frame (`ValueBox.passive`). A test shows the filter box is under the crosshair for a ray at the open face. Re-check: look at the open face (the side `facing` points to), aim at the upper flap.
- **Belts carrying players (changed, inconclusive):** `belt_carry::cells_touched` also looks at the blocks the 0.6 wide box reaches beside the feet (a slope's next block is one up or down). Re-check in survival: flat belt end to end, then a slope up and down at 16 and 64 RPM.

## Belt input audit 2026-11-30: who takes items from belts, chutes, funnels, ejectors, tunnels

Checked against every `DirectBeltInputBehaviour` in Create 6.0.10; type-checked and unit-tested only, not played. Rules: `rules/belt_input.rs`; the one entry point is `belt::can_insert_from_side` / `belt::handle_insertion` (every giver calls it), a block joins it with `belt::register_input` in its `hooks()`.

- **Millstone** now takes from belts, chutes, funnels, ejectors and tunnels on any side (Create's plain `new DirectBeltInputBehaviour(this)`): milling-recipe items only, into the one input slot, topped up to 64. Re-check: belt ending at a millstone with wheat, a belt tunnel beside one turning to a window, a belt over a full millstone holding the item at the end.
- **Crushing Wheel Controller** takes from a belt end on top (facing down) or moving along its facing; one batch into an empty controller. Its results now go to a belt/depot/basin one cell out and down when one is there (`controller_output_cell`), staying put while that refuses (Create never throws them out then); with nothing there they are thrown out as before. Re-check: belt into two turning wheels, belt under the wheels carrying the crushed items away.
- **Mechanical Crafter and Drill have no behaviour in Create** (the crafter only reads one for its output, the drill for the cobble generator), so a belt at them still ejects or blocks, as Create. Crafter output into belts already went through the shared entry point.
- Not changed, differs from Create: the upright-only Saw (Create takes belt input on any facing and any side but the bottom; a horizontal saw would hold the item unprocessed), and the Controller refusing stacks onto a half-filled slot 0 (Create puts the overflow in slot 1 and deletes it).

## Minecart contraptions

Ported: `CartAssemblerBlock` / `CartAssemblerBlockEntity` / `CartAssemblerBlockItem` / `CartAssembleRailType`
(`machines/cart_assembler.rs`, `rules/cart_assembler.rs`), `ControllerRailBlock` (`machines/controller_rail.rs`,
`rules/controller_rail.rs`), `MinecartAnchorBlock`, `MountedContraption`, `MinecartContraptionItem` and the
`OrientedContraptionEntity` behaviour (`machines/minecart_contraption.rs` assembly, items, set-down;
`machines/minecart_run.rs` the server's tick; `machines/minecart_view.rs` the client's drawing, heading and pose). Content in
`tools/content/cart_assembler.py`. All type-checked and unit-tested only; **nothing was played**.

How it works: Horizon has no mod entity, so the structure is stored in two attachments (`create:cart_contraption`,
server; `create:cart_contraption_view`, synced, with the collision shapes in its palette) on an inert chicken (the carrier)
that rides the cart. The client reads the synced attachment every 5 ticks, works out the heading from the carrier's movement
(`rules::cart_assembler::Heading`) and draws the blocks in `render_living_pre` of the carrier, cancelling the chicken. The server
runs `minecart_run::tick` from the carrier's `entity_tick_post` (the same `Heading`). Assembly reuses
`rules::contraption::search`, `capture`, `remove_from_world` and `place_in_world`; the assembler's own cell becomes a
`create:minecart_anchor` in the structure and is never placed. Disassembly turns the structure by `initialYaw - assemblerYaw`.
The engine's tables key a cart's structure by `minecart_contraption::key_of(carrier id)` (a position no block has).

Second round (this branch): solid collision, actors and storage, `ROTATE_PAUSED` and stalling, coupling through a
contraption, the mode value box, Controller Rail comparator, furnace cart.
- **Solid**: `minecart_run` and `minecart_view` report `Sample::Oriented` (the train carriage's sample) to `solid::registry`
  (`Server` / `Client`) under the carrier's key every tick. Mobs and items: `solid::server::level_tick` as for any controller (the cart
  and carrier are left out: `minecart_contraption::own_entities`). The local player: the existing mixin's `client::local_player_pass`.
  Shapes: `shapes::fill` before the first store; they ride in the synced palette.
- **Actors / storage**: `actor::tick(.., Pose::Oriented, Carrier::Minecart, Structure::Other)`; chests, barrels and vaults share storage
  through `portable_interface_storage` as on the other controllers; seats carry riders through `seat::carry`. Changes the actors make are
  written back into the carrier's attachments (`Runtime::persist`) when `engine::live` is replaced.
- **`ROTATE_PAUSED`**: `rules::actors_tick(mode, rotating)`; stalling: `rules::Stall` sets the cart's velocity to zero and restores it.
- **Coupling**: a second `create:cart_assembler` in the search with a cart on it (`secondary_assembler_has_cart`) becomes a second anchor,
  `coupling::couple` couples the carts (no item), `Heading::step_coupled` follows the pair; disassembly needs the partner on a disassembling
  assembler (`cart_assembler::cart_on_disassembler`) and `coupling::decouple`s. The coupling item was already ported (`machines/coupling.rs`).
- **Mode box**: `Slot::CartAssembler` in `rules/value_box.rs`, `CART_ASSEMBLER` in `rules/value_box_blocks.rs`; saved as `ScrollValue`
  (an earlier `Mode` key is still read); its lang keys are looked up at run time (`ClientHost::translate`).
- **Controller Rail**: comparator reads `power` (`has_analog_output` / `analog_output`).
- **Furnace cart**: `rules::FurnaceFuel` + `actor::take_one` take coal and charcoal from the structure's storage and
  `rules::furnace_push` pushes the cart's velocity. Horizon can't write a minecart's NBT, so `Fuel`, `PushX` and `PushZ` are not set.

Not ported, and why: a chest cart's own chest joined to the structure's storage (no handle on a cart's inventory), clicks on the
structure's blocks (`MovingInteractionBehaviour`: no entity hitbox), Portable Storage Interfaces holding a cart's structure,
dispenser and Deployer pick-up, the structure's block animations, couplings across a restart (entity ids).

Unit tests (`cargo test` in `mod/src/kinetics`): `rules::cart_assembler::tests` (mode box sides, secondary assembler, coupled orientation,
`Heading` turn / locked / stalled / coupled, `actors_tick`, `Stall`, `FurnaceFuel`, `furnace_push`),
`rules::controller_rail::tests::a_comparator_reads_the_rails_power`, `rules::value_box_blocks::tests::the_cart_assembler_has_a_mode_box_across_its_rail`,
`machines::minecart_run::tests`.

Test list (in game, `create-new`):
1. Controller Rail line, power one rail with a lever: `/data get block` shows `power`; a cart on it runs at `power/15` of 0.4;
   unpowered it stops in the cell's middle; the Wrench turns it and flips it. A comparator beside it reads the power.
2. Item `create:cart_assembler` on a rail makes an assembler (rail type kept); a rail item swaps the type; the Wrench rotates,
   sneak picks it up (the rail returns); a right click on the box at either side across the rail (hold, board) sets the mode
   (check the box is where Create's is, 7 px up, half a block out; `data get block` shows `ScrollValue`).
3. Cart over a powered regular assembler with a few blocks (chassis, stone, a shaft) above it: they leave the world and appear
   on the cart. Check the height and orientation (`CARRIER_LIFT` in `minecart_view.rs`, also the collider's), that they turn in curves (not with
   `ROTATION_LOCKED`), and that no chicken is seen.
4. Over an unpowered assembler the structure is set down turned to the assembler's direction.
5. Wrench on the cart or the structure gives `minecart_contraption` (or the furnace or chest one) with the data; a right click
   on a rail with it puts a cart with the structure back facing you; crafting it gives the plain minecart.
6. Break the cart with a structure on it: the structure is set down where it stood. Reload while it rides: still on the cart.
7. Check `latest.log` for a panic from `render_living_pre` or `entity_tick_post`.
8. Solid: stand on a slab of the structure while the cart runs (carried; no fall damage); stand in front (pushed); a cow on it is
   carried; an item thrown on it rides. The cart itself is not shoved by its own structure.
9. Actors: a Mechanical Drill on the front of the structure breaks blocks beside the rail; a Harvester on a farm; a chest in the structure
   fills with drops (`data get entity` of the carrier, or set it down and look). With the mode `ROTATE_PAUSED` a drill stops in curves.
   A drill that stalls on hard stone stops the cart and it goes on when the drill is done.
10. Coupling: two assemblers on one straight line a few blocks apart, a cart on each, the structure spanning both: powered, the carts
    couple and the structure rides across; a cart passing over the first assembler again assembles nothing; both carts on powered-off
    assemblers set it down and uncouple.
11. Furnace cart with coal in a chest on the structure: it takes the coal and pushes along its motion; check it doesn't run away fast
    (`FURNACE_PUSH_SPEED`) and that the Controller Rail still sets its speed.

Unverified assumptions: the rail templates (`minecraft:rail`, `minecraft:powered_rail`) make Horizon carts run on the blocks;
`render_living_pre` is heard for a chicken that rides; a content tag file `minecraft:block/rails` adds to vanilla's; `entity_set_velocity`
holds a cart still on a rail; the carrier's position follows the cart each tick.

## Leftovers 2026-12-01: display link, progress, saw input, controller, funnel box

Type-checked and unit-tested only, **not built or played**.
- **Display Link to Nixie Tubes (cause still not proven):** the whole path was read against Create (`DisplayLinkBlockEntity`, `KineticSpeedDisplaySource`, `NixieTubeDisplayTarget`): offset, source, reading, text, `display_text`, update tag (`HasText`, `CustomText`, `CustomTextIndex`) and the draw all agree. The two places a link can end up with no target (so it never writes) are hardened: `display_link_select::place_block` took the target only from `acting_player()` (a single selection is now used when the host names none) and `display_link::aim` dropped the offset silently when the link's block entity was not there yet (it is now remembered and applied in the link's first tick). Re-check: select the tube with the link in hand, place the link on the Speedometer (action bar "Successfully bound"), right-click it (action bar "Speedometer: Rotation Speed (RPM) -> Nixie Tube"); the tube should read "16", then " R", "PM" along a row. If it still shows redstone digits, `/data get block` on the link (`TargetOffset` not 0,0,0? `Source` present?) and on the tube (`CustomText`). A red "Link has no valid target" message means the offset is 0.
- **Saw belt input:** any facing, any side but down (`belt_input::saw_takes_from`: `SawBlockEntity` has the plain behaviour and its item capability refuses `DOWN`). A sideways saw takes one item and holds it unprocessed, as Create. A chute or funnel above an upright saw no longer hands it items through the belt entry (an item moving down); items still fall on it and the blade's scan takes them. Re-check a belt, funnel and tunnel into saws of each facing, and a chute over an upright saw.
- **Crushing Wheel Controller refusing a half-filled slot 0 is Create's rule** (`ProcessingInventory.isItemValid` is `slot == 0 && isEmpty()`, so there is no overflow into slot 1 and nothing is lost either way). Only the comment and tests changed.
- **Brass Funnel value box:** offsets, turns and active sides match `FunnelFilterSlotPositioning` for all four facings (new test). Nothing wrong was found there; if no frame shows in game, find out whether `host.raycast` is None on the funnel or `hit.side` is not the facing (`value_box_draw::looked_at`) before touching the transform.
- `tools/progress.py` counts dyed lists by their white member, leaves out `fake_track` and the two backtank placeables (internal), and maps `crushed_osmium` to `crushed_raw_osmium`: 246 features became 243, all declared.

## GUI textures 2026-12-02: station, assembly and value board

Type-checked and unit-tested only, **not built or played**. Create's GUI sheets (`schedule_2`, `assemble`, `widgets`, `icons`,
`value_settings`) are copied from the player's jar at staging by `tools/gui_assets.py` (called from `build_content.stage`), never
committed; layout, uv and sizes are pure rules in `rules/gui_textures.rs` (`Gui`, `Blit`, `icon_button`, `brass_frame`, `bar_tiles`,
`cursor`, `train_piece`, `station_textbox`; 8 tests), drawn by `machines/gui_draw.rs` (`blit`: false when a sprite is not in the GUI
atlas, so a jar-less dev build keeps the flat drawing). `tools/test_gui_assets.py` checks the list against the rules.

| Screen | Drew | Draws now |
|---|---|---|
| Train Station window | flat panel, word buttons, "(edit)" text | `STATION` window, icon buttons on `BUTTON*` (new train / disassemble / schedule / confirm), pencils, text box in three pieces and speech tip, train icons from `assemble.png` with the fade, door label (short name, white with shadow) |
| Assembly window | flat panel, word buttons | `STATION_ASSEMBLING`, quit (`I_DISABLE`), assemble (wide `I_ASSEMBLE_TRAIN`), close (`I_PRIORITY_VERY_LOW`) |
| Value settings board | flat rectangles | outer background, two brass frames, bar background, label background, tiled bars, milestones, cursor in three pieces (icon-mode cursor is the frame only) |
| Ponder | textured (`gui/ponder`) | unchanged |
| Everything else (schedule editor, clipboard, toolbox, linked controller, stock ticker, filters, schematic table and cannon, display link, sequenced gearshift, frogport, requester, ...) | no screen: commands, chest views (`open_menu_with_input`), value boxes or the action bar | unchanged: there is no mod screen to texture |

What to look at in game: the sprite names (`create:gui/schedule_2` etc.) must be found in the GUI atlas as Ponder's `create:gui/ponder/widgets`
is (if a window is still flat with the jar present, that is it); the window and button positions against Create's (buttons at 73/84/94, 65);
the train icon fading in and out at the window's edges (`Host::sprite_tinted`, added to `compat/old_api.rs` by hand: `gen_compat.py` would
drop it); the board's frames and bar ends. Not drawn: the pressed button look (`BUTTON_DOWN`), the board's fade-in, option icons
(`AllIcons` for `ScrollOptionSettingsFormatter`), the 3D station and flag. The old value box screens' `Catnip` helpers
(`drawStretched`, `drawCropped`) have no source here: stretched scales the piece into the box, cropped takes its corner at its own size.

## Leftovers 2026-12-02: egg-fed burners, sand paper on copper, hand-opened Frogport, bells, scroll tick, girder curves, burner heads

Type-checked and unit-tested only (`tools/check_module.sh all`), **not built or played**. What to check in game:
- **Blaze Burner** (`machines/burner.rs`, `rules/burner_head.rs`):
  - An egg thrown at a burner with a blaze is eaten (`BlazeBurnerHandler.thrownEggsGetEatenByBurner`: 80 ticks of normal fuel, not on
    special fuel or a creative burner, `blaze_munch`). The game's `projectile_impact` hook is asked only while a burner is loaded
    (`hears_projectile_impacts` follows a counter its tick bumps). The splash-of-water extinguishing of a lit burner is NOT ported: the hook says
    nothing of what a thrown potion holds. A Deployer holding fuel in front of a burner now feeds it (`deployer_use.rs`: no overflow, the fuel's container
    comes back to the hand).
  - Goggles: right-click a burner that has a blaze with Engineer's Goggles (item stays) to put them on, empty hand to take them off
    (`Goggles` in the block entity, always in its update tag); drawn on the head, and on a burner in a carriage or other structure (from the block's data).
  - The head turns to the player while it heats nothing (`tickAnimation`: `LerpedFloat` chase 0.25 capped at 5 degrees a tick, facing when a basin is
    above), to the camera in a structure that only slides (piston, pulley, gantry, elevator) or a carriage, and along the carriage's motion for a
    conducting burner (quick turn, `+180` when the initial orientation is along X). A structure that turns in a bearing keeps the burner's `facing`
    (the draw has no hook to the structure's turn there). Check: walk round a burner on a carriage; a train with a schedule and a conductor burner turning
    to the way it goes and to you when it stops. The `Aim` of a carriage reverses the carriage's own pose ops (`rules::burner_head::to_local`).
- **Sand Paper on copper** (`machines/sand_paper.rs`, `rules::copper_weathering::scrape_result`): right-click a weathered copper block (Create's
  shingles and tiles, and vanilla's copper family by name) scrapes one stage, a waxed one loses its wax; `sanding_long`, the paper wears by one
  (not in creative; written a tick later, either hand). No particles. Check stairs and slabs keep their state and a door.
- **Frogport by hand** (`machines/frogport.rs`): an empty hand opens a two-row view of its 18 slots (`open_menu_with_input`), titled with its address,
  with `frogport_open`; closing it plays `frogport_close` and puts the packages back (a non-package returns to the player). The frog holds still while
  the view is open (up to 6000 ticks), so nothing is sent or caught under the player's hands. Address editing is still the Name Tag.
- **Bells** (`machines/bell.rs`, the game's `bell_ring` hook): a Create bell's vanilla ring is cancelled and redone from `level_tick_post`:
  swing (block event 1), `peculiar_bell_use` (2, 0.94) or `haunted_bell_use` (4, 1). The Haunted Bell refuses a ring for 65 ticks, sends a dust pulse at dark
  spots within 10 blocks and for 20 ticks throws `soul` particles with a quiet `soul_escape`. Check that hitting, redstone and an arrow all ring
  with the new sounds and no vanilla bell sound.
- **`scroll_value` tick** (`rules/ui_sounds.rs`, `soundscape::ui_sound`): the value board's hover makes it (pitch 1.15 to 1.5 by the value, 0.25, once a tick);
  the elevator controls and the Display Board already did. Screen hooks can't play a sound, so they queue it and the next client tick plays it as a UI sound.
  Other screens with a scroll input (schedule, station) call `ui_sound(rules::ui_sounds::scroll_input(state, min, max))` on a wheel turn that changes the state.
- **Curves with girders** (`machines/track_item.rs`, `rules/trains/track_paver.rs`): a Metal Girder in the off hand sets the curve's `Girder` flag, takes
  `((segments + 1) / 2) * 2` girders (inventory first, the off hand's share a tick later; `track.not_enough_pavement`; none in creative) and puts a girder
  block each side of every straight run. Create's other pavement blocks (stone, slabs, walls) are not ported.

## Logistics screens 2026-12-02: clipboard, schematic table and cannon

Type-checked and unit-tested only, **not built or played**. New shared piece: `machines/screen_kit.rs` (one `ModScreen` at a time in a
static; the kit's hooks feed it frames, clicks, wheel, chars, keys and the server's messages, and send what it queues with
`kit::send(channel, text)` at the next client tick; `Ctx` draws: `fill`, `text`, `item`, `blit`, `icon_button`, `tooltip`). A machine opens
a screen from its `net_from_server` with `kit::open(host, Box::new(..))`. Pieces of Create's sheets for these screens are in
`rules/gui_textures_logistics.rs` (sheets `clipboard`, `schematics`, `schematics_2`, `toolbox`, `stock_keeper`, `stock_keeper_categories`,
`requester` were added to `tools/gui_assets.py` and the rules' `SHEETS`; the test reads every `gui_textures*.rs`).

| Create | Port | State |
|---|---|---|
| `ClipboardScreen`, `ClipboardEditPacket` | `machines/clipboard_screen.rs`, `rules/clipboard_screen.rs` (editor, wrap, hit test, wire; 18 tests) | done: pages, add / edit / tick / delete entries, page turn (arrows, wheel, Page keys), erase checked, save on close (placed: as it changes). `/clipboard` still works. |
| `SchematicTableScreen` | `machines/schematic_screen.rs`, `rules/schematic_screen.rs` | file list picker (click, wheel), upload button, finished bar, refresh. A sneaking empty-hand click opens it; a plain click keeps the hopper menu (the slots). |
| `SchematicannonScreen` | same | play / pause / stop, four replace modes, skip missing, protect block entities, progress, fuel bar (creative), status line with the missing item. Slots stay on the menu. |
| `StockKeeperRequestScreen`, category screen | `machines/stock_screen.rs`, `stock_screen_client.rs`, `rules/stock_screen.rs`, `stock_categories.rs`, `stock_grid.rs` | done, see "Stock Ticker screens 2026-12-02" |
| `RedstoneRequesterScreen` | `machines/requester_screen.rs`, `rules/requester_screen.rs` | done, see "Redstone Requester screen 2026-12-02" |
| `RadialToolboxMenu`, `ToolboxHandlerClient`, `ToolboxEquipPacket`, `ToolboxDisposeAllPacket` | `machines/toolbox_radial.rs`, `rules/toolbox_radial.rs` | done, see "Toolbox radial menu 2026-12-02" |
| `ToolboxScreen` | **not done** | needs real slots; the chest view stays |

What to check in game: the sheet names (`create:gui/clipboard`, `schematics`, `schematics_2`) are found in the GUI atlas (a flat window with
the jar present means they are not); the clipboard's text lines against the paper's lines (Create's 150 px width, 9 px lines), the cursor, Enter
adding an entry, Backspace on an empty entry removing it, the checkbox sounds (`create:clipboard_check` / `clipboard_erase` as UI sounds), edits of a
held clipboard reaching the stack (next inventory tick), a placed clipboard updating as you type; the table's window offset `(-11, 8)` and the cannon's
`(-11, 0)`; that a sneaking empty-hand click reaches `right_click_block` (the hopper menu must not open).

Known differences: a mod screen cannot hold item slots (they belong to a container menu), so the table's and the cannon's slots stay on their hopper
menus and the screens carry the controls; the clipboard has no selection, copy, paste or Shift+Enter line break; page buttons are flat arrows; the
cannon's indicator lamps are not drawn and the placement settings are always shown; no checklist printer progress; the table's folder button is inert.

Not done, and why:
- **Stock Ticker request and category screens, Redstone Requester screen:** done since, see their own sections below.
- **Toolbox screen:** not done, on purpose: the storage needs the compartments' real item slots (a container menu), and a mod screen can
  only draw and take clicks (no slots), so the chest view of `open_menu_with_input` stays. The radial menu is done: see "Toolbox radial
  menu 2026-12-02".

## Item screens 2026-12-02: filters, Linked Controller, Sequenced Gearshift

Type-checked and unit-tested only, **not built or played**. Real mod screens (`mod_screen_open`), drawn with Create's textures
(`filters`, `filters_2`, `player_inventory`, `curiosities_2`, `sequencer`; staged from the jar by `tools/gui_assets.py`, layouts in
`rules/gui_textures_screens.rs`, flat fallback without them).

| Create class | Port |
|---|---|
| `FilterScreen`, `AttributeFilterScreen`, `PackageFilterScreen`, `LinkedControllerScreen` (+ menus, `FilterScreenPacket`) | rules `item_screen.rs` (layout, ghost rules, `View`/`Edit` codecs), client `machines/item_screen_client.rs`, server `machines/item_screen.rs` (sessions; opened from `filter.rs` for the two list filters, from `item_screen.rs` for the Package Filter and the Linked Controller) |
| `SequencedGearshiftScreen`, `ConfigureSequencedGearshiftPacket` | rules `sequencer_screen.rs`, `machines/sequencer_screen.rs` (client and server), `sequenced_gearshift.rs` (`program_at`, `configure`) |

Opening: List, Attribute and Package Filter on a click without sneaking (a reference item in the off hand still edits by clicks, as
before); Linked Controller on a sneaking click; Sequenced Gearshift on an empty-hand click (sneaking empty hand still moves the old
cursor, the Wrench still steps it). `/address` and the other commands are untouched.

Differences: a mod screen can't hold the real inventory, so the lower pane is a picture of the 36 slots (server snapshot) and a
click picks a COPY up on the cursor; ghost slots take a copy of one (components read from the real stack by the server), an empty
cursor clears, Shift-click is `quickMoveStack`. Nothing is ever taken from the inventory. The held item is drawn flat beside the
window. Attribute selector and sequencer inputs take the wheel only (clamped as `ScrollInput`); the tooltips list the options.
The edited item is written to the hotbar slot the screen opened from on the server tick after each message.

Check in game: sprite names `create:gui/filters` etc. found in the atlas (flat window otherwise); the window positions against Create's
(slots at 23/25, name tag slot count, buttons at 18/36/60/78 y 75); ghost click sets a copy and keeps its components (enchanted book);
Shift-click fills the next free slot and stops at a repeat; the Attribute Filter lists attributes of the reference item, add and
add-opposite work and a repeat is refused; the Package Filter text box edits the address (`/address` still works); Linked Controller
slots (12, gap after the 4th key) bind and the item still works; Sequencer rows: wheel over type, value and speed, End cuts the rows
below, closing sends the program and stops a running sequence; the screens close when the item leaves the hand.

## Schedule editor and Display Link screens 2026-12-02

Type-checked and unit-tested only, **not built or played**. Real mod screens replace the command stand-ins (the commands stay): the Schedule editor
(`machines/schedule_screen.rs`, `rules/trains/schedule_screen.rs`: `create:schedule_open` and `create:schedule_edit`, the edit goes to the held Schedule
through `schedule::store_edit` and the inventory tick) and the Display Link screen (`machines/display_link_screen.rs`, `rules/display_link_screen.rs`:
`create:display_link_open` and `create:display_link_edit`, applied by `display_link::screen_apply`). New sheets: `schedule`, `display_link`, `player_inventory`
(`tools/gui_assets.py`, `rules::gui_textures`). What to look at in game, and what is not drawn: `docs/trains.md` "Schedule editor and Display Link screens".

## Redstone Requester screen 2026-12-02

Type-checked and unit-tested only, **not built or played**. A real mod screen (kit: `machines/screen_kit.rs`) replaces the command stand-in; the
`/requester` commands stay.

| Create | Port |
|---|---|
| `RedstoneRequesterScreen`, `RedstoneRequesterMenu` (+ `GhostItemMenu`), `RedstoneRequesterConfigurationPacket` (+ `BlockEntityConfigurationPacket`) | rules `rules/requester_screen.rs` (layout, clicks, wheel, wire codecs, `apply_edit`, `can_interact`; 13 tests), glue `machines/requester_screen.rs` (server sessions and the kit screen), `machines/redstone_requester.rs` (`state_at`, `change_state`, opens the screen from the empty-hand click) |
| `AllIcons.I_PARTIAL_REQUESTS`, `I_FULL_REQUESTS` | `rules::gui_textures_logistics` (cells (2,12), (3,12) of `icons`); the window is the existing `REDSTONE_REQUESTER` piece of `requester` |

Wire: `create:requester_open` (server: pos, address, switch, 9 ghost items, 9 amounts, inventory picture), `create:requester_inventory` (server, every
10 ticks when the inventory changed), `create:requester_edit` (client, once, on close: address, switch, per slot "keep stack n" / "copy of inventory slot n" /
empty, 9 amounts). Applied in the player's own tick if the player has a session, is not in adventure or spectator mode and the block's box is within
4.5 + 20 blocks of the eyes (`canInteractWithBlock(pos, 20)`), through `RedstoneRequesterMenu.saveData` + `applySettings` (`apply_edit`).

Opening: empty-hand, non-sneaking right click (as `RedstoneRequesterBlockEntity.use`). It still registers the block for `/requester` and, if the screen
could not be sent, prints the old chat summary.

Differences: the lower pane is a picture of the inventory, a click picks a COPY up (as the item screens), the ghost slot takes the stack's components on
the server; amounts follow their slots (Create sends them by slot but applies them by list position, which shifts them when a slot is left empty between
two filled ones); no destination suggestions on the address box; the inventory key does not close; only Shift multiplies the wheel (Create has no Ctrl);
tooltip headers are not coloured (the kit's tooltips are plain text); the block is drawn flat at `(x + 245 + 6, y + 80 + 3)` size 48 (Create's `scale(3)`
model; the 6 and 3 are a guess from the filters' `scale(4)` at `(+8, +4)`); no click sounds, no cursor blink. The Display Link screen's range check is a
plain 20 blocks from the centre; this one is Create's exact rule.

Check in game: sprite `create:gui/requester` and the icons (flat window if not); the 9 slots at `x + 27 + 20 i`, `y + 28`, the amount numbers in the slot's
bottom right (also for 1); the wheel over a slot (Shift +10, clamped 1 to 256), over an empty one nothing; picking an item from the lower pane and clicking
a slot sets it, clicking with an empty cursor clears it (amount back to 1); Shift-click fills the next empty slot; the address box (click selects all,
right click clears, Enter lets go, text in grey); the two switch buttons turn green; confirm and Escape both save; a requester programmed at a Stock
Ticker opens with its order and keeps its recipes if untouched; walking 25+ blocks away before closing drops the edit; the block drawn at the window's right.

## Toolbox radial menu 2026-12-02

Type-checked and unit-tested only, **not built or played**. The key held opens the menu; letting go picks.

| Create | Port |
|---|---|
| `ToolboxHandlerClient.onKeyInput`, `clientTick` (cooldown), `renderOverlay` | `machines/toolbox_radial.rs` (`client_tick_post`, `hud`), decisions in `rules/toolbox_radial.rs` (`Menu::choose`, `marker`) |
| `RadialToolboxMenu` | `rules::toolbox_radial::Radial` (state, hover, wheel, click, number keys, `finish` = `removed()`), drawn by the `Menus` mod screen on `screen_kit` |
| `ToolboxHandler.getNearest`, `withinRange`, `distance` | `rules::reachable`, `nearest`, `packet_in_reach`; the server scans the cube around the player for toolbox blocks |
| `ToolboxEquipPacket`, `ToolboxDisposeAllPacket`, `ToolboxHandler.unequip`, `ToolboxBlockEntity.connectPlayer` | server half of `toolbox_radial.rs` (`equip`, `dispose`, `unequip`), run on the level tick; links stay in `toolbox.rs`'s state (its tick keeps the slot at half a stack and ends the link) |
| `syncData` of `CreateToolboxData` | `create:toolbox_links` (selected slot, linked slots, in range), sent when it changes |

Flow: Left Alt goes down (`Host::is_key_down`, edge, nothing open, `Host::playing`) -> `create:toolbox_request` -> the server answers `create:toolbox_menu`
(state, selected box, boxes, each compartment's item and whether it holds any) -> `kit::open`. The screen ends when the key is let go
(`tick`), Escape or a click; what was chosen goes as `create:toolbox_equip` / `create:toolbox_dispose` (`kit::send`) and the server does it on its
next level tick. `AllGuiTextures` pieces (`TOOLBELT_*`) and `AllIcons` (`I_TOOLBOX`, `I_FLIP`, `I_REFRESH`, `I_DISABLE`) are in `gui_textures_logistics.rs`
(sheets `widgets` and `icons`, already staged). `compat/client.rs::key_name` now knows Left Alt (`key.keyboard.left.alt`).

`Host::is_key_down` reads the person's physical keys only: an agent's key presses (the `game_key` tool) never reach it, so the menu can't be driven by an
agent; test it by hand. The key is fixed to Left Alt (not rebindable), the 1 to 8 keys are the digits.

Differences from Create: the server builds the list (nearest first; Create's client sorts by a random id); the wheel works near the middle (Create's
`mouseScrolled` uses the pointer's Y for X, so it only worked on a near-square window); names are made from ids ("Iron Pickaxe"), so renamed or enchanted
stacks show the plain name; items are flat, not Create's 3D elements, and the icons' half-pixel nudges are left out; the ring fades on wall-clock time
(no partial ticks); Escape closes and still does what the hovered slot says (as Create's `removed()` does); no `cleanItemNBT`; links are not saved
(`toolbox.rs`). The deposit and unequip now do move items (the `unequip` deposit into the compartment, `Dispose all` into the box), which the sneak
click's stand-in did not.

Check in game: hold Left Alt near one toolbox (the 8 compartments appear, empty ones as the plain slot, filled ones with the item; hover highlights and
shows the name; release over one to link the selected hotbar slot, the slot fills to half a stack and a marker shows under it); near two or more (pick a
box first, right click goes back); with a linked slot selected (centre button unequips and puts the stack back, right click on it goes to the box list
with more than one box); walk away more than 10 blocks and hold Alt on a linked slot (detach choice: "Stop tracking and keep item"); the deposit slot on
the right returns the whole inventory (the hotbar too) into the box(es) in reach; the digit keys 1 to 8 pick a compartment; a click closes it and Alt held
does not reopen it until released; the markers (`TOOLBELT_*`) sit over the right hotbar slots in and out of range; the sheets `create:gui/widgets` and
`icons` are in the atlas (flat grey squares otherwise); no `ToolboxScreen`.

## Stock Ticker screens 2026-12-02

Type-checked and unit-tested only, **not built or played**. The request screen and the category screen are real mod screens on the kit
(`machines/screen_kit.rs`), drawn with Create's `stock_keeper`, `stock_keeper_categories` and `player_inventory` sheets (pieces in
`rules/gui_textures_logistics.rs`; flat fallback without them). The `/stock` commands are untouched (`stock_ticker.rs` split `send` and `program` into
quiet `send_order` / `program_order` that the screen's server half shares). Channels: `create:stock_down` (server to screen), `create:stock_up`.

| Create | Port |
|---|---|
| `StockKeeperRequestScreen` (layout, grid, categories, search, order list, scroll bar, sounds) | rules `stock_screen.rs` (layout numbers, `Browser` state machine, wire codecs), `stock_grid.rs` (the shared grid: `Grid`, `Bar`, `Scroll`, the NUMBERS font; the Redstone Requester screen should reuse it), client `machines/stock_screen_client.rs` |
| `StockKeeperRequestMenu`, `LogisticalStockRequestPacket`, `LogisticalStockResponsePacket` | server `machines/stock_screen.rs`: session per player, stock sorted into the ticker's categories and sent in parts of 100 (`divide_for_sending`), refreshed every 15 ticks |
| `PackageOrderRequestPacket`, `StockKeeperLockPacket`, `StockKeeperCategoryHidingPacket` | `Up::Order` / `Up::Lock` / `Up::Leave` in `machines/stock_screen.rs` (order revalidated against an accurate stock, then `send_order` or `program_order`) |
| `StockKeeperCategoryScreen`, `StockKeeperCategoryMenu`, `StockKeeperCategoryEditPacket`, `StockKeeperCategoryRefundPacket` | rules `stock_categories.rs` (layout, `Editor`, codecs), `stock_screen_client.rs`, `stock_screen.rs` (`edit_categories`) |
| `StockTickerInteractionHandler`, `StockTickerBlock.useItemOn`, `BlazeBurnerBlock` | `stock_screen.rs` hooks: `interact_entity` on the seated keeper, Blaze Burner clicks; `stock_ticker.rs` block click opens the category screen when a keeper is present |

Opening: click the seated mob (or a Blaze Burner) beside the ticker for the shop (a Shopping List in the hand is handed over instead); click the ticker
for the category screen (needs a keeper, as in Create); `/stock screen` and `/stock categories` open either one without a keeper. The ticker keeps its
categories as `Categories` (filter stacks) and each player's folded ones as `HiddenCategories`.

What to check in game: the sprite names `create:gui/stock_keeper` and `stock_keeper_categories` found in the atlas (flat window otherwise); the window height
against the screen (`window_height`), the items' 9 columns at 20 px, the NUMBERS counts, the header rows and fold arrows, the scroll bar's size and drag
(the handle follows the pointer while the button is down; released by `screen_mouse_button_released_pre`), wheel over an item changes the order, Shift
adds a stack and Ctrl ten, right click removes, the order row (nine kinds, `[+n]`), `@mod` and `#tag` searches (the `#` one asks the server), the Send
button, the "Request Sent!" banner and its fade, the lock button (network owner only) and its tooltip, "Configure" with a Redstone Requester or Table
Cloth in the hand, the address remembered, the category editor (taking a filter from the inventory picture, rename, move, delete, refunds), and that
the window closes when the player walks away, the ticker is broken or the keeper leaves.

Known differences from Create:
- No JEI sync button, no craftable-recipes strip, no clipboard "schematic list" mode, no address suggestions, no keeper or Blaze Burner drawn beside the window,
  no custom cursor while dragging the scroll bar, no click-to-place cursor in the text boxes, no item tooltips beyond the name.
- A mod screen holds no item slots: items on the wire are numbered per session (`kid`) and the server looks the stack up, so an order cannot name what the stock
  does not hold. The category editor takes a filter from a picture of the inventory, and only when the screen closes (replaced or deleted filters go back then).
- Items at the grid's edges are drawn only when they fit entirely inside the scissor (slots and counts are cut, the item is not); the hover enlarges by 7.5% as in Create.
- The Blaze Burner click goes through `right_click_block` / `use_item_on` after `burner.rs`, whose own item uses win; a keeper is not required for `/stock screen`.
- The "Send" label and the banner fade by switching rather than by alpha (text has no alpha in the kit).

## Play-test 2026-12-02: screens (build 4a510f0)

- **Redstone Requester screen: works in game.** Create's textures load (`requester`, `player_inventory`, `widgets`, `icons`), slots, the wheel amount, the
  address box and the partial/full switch all respond, and confirm saves.
- **Fixed after the test (`screen_kit.rs`, not yet built):** a closing screen's message went out one client tick late, so a block clicked again at once
  reached the server first; the late edit then landed on the new session and ended it, and the next edit was dropped. The kit now ticks the screen
  before sending, so the edit leaves in the same tick. Covers every kit screen.
- **Open, not solved: Stock Link placed by a player ignores its placement rule.** Looking 59 degrees down at a Packager's top gave
  `face=wall, facing=north` (the default) twice; `setblock ...[face=floor]` works, so the property exists. `stock_link.rs` `state_for_placement`
  looks right, so either the hook is not reached (an earlier module in `forward.rs` answering for this item, or the hook not called for it) or
  `state_with_property` fails. Not checked further. Create itself places by the nearest look direction (`canSurvive` is always true), so a shallow
  look giving a wall link is correct; a steep one is not.
- Not tested yet: Stock Ticker screens (blocked by the link above), Toolbox radial menu (needs the person's physical Left Alt), and the earlier screens.


## Encased Fan particles 2026-12-03

Play-test: "an encased fan blowing through lava doesnt have particles". Ported from Create 6.0.10 (`AirCurrent.tick`,
`AirFlowParticle`, `AllFanProcessingTypes.morphAirFlow` and `spawnProcessingParticles`).

**Ported**
- `rules/fan_particles.rs` (pure, unit-tested): the spawn chance (`fanParticleDensity` .5), the start point (face when
  pushing, far end when pulling, +-.25 random), the flight (motion = direction/8 x (reach - (distance - 1)) x .5, lifetime
  40, removed outside the bounds inflated by .25 or past reach + 1), the type per distance (`kind_at_offset`), each type's
  `morphAirFlow` colours (blasting 0xFF4400..0xFF8855, haunting 0..0x126568, smoking 0..0x555555, splashing
  0x4499FF..0x2277FF) and extra particles at Create's chances and speed shares, and each type's `spawnProcessingParticles`
  (1 tick in 8: large smoke, soul flame + smoke, poof, water dust + spit).
- `machines/fan.rs`: each server tick a fan with a current may spawn one flow particle; its whole flight is played at once
  and sent as vanilla particles (`send_particles` with count 0, spread = velocity). Items in a processing segment throw
  their sparks every tick (item entities only). Sent only with a player within 48 blocks (or no player list).
- `compat`: seven more `ParticleType`s (flame, block, bubble, bubble_pop, soul_fire_flame, poof, spit), keys registered with
  the others. The lava drop is `minecraft:block` with the lava default state.

**Untested in game.** Whether vanilla dust honours the velocity of a count-0 send (so it drifts along the current), how long
it lives, and whether the packet rate is comfortable with many fans.

**Differences from Create**
- No custom particle that follows the current: one dust particle per stretch of one type of air, so no colour change
  mid-flight, vanilla dust's life instead of 40 ticks, opaque (drawn smaller: .5 plain, .75 lava) where Create is translucent
  (alpha .25 / .5), no Create sprites.
- Flights over plain air are sent half as often (`PLAIN_THINNING`) to save packets; flights through a processing segment are
  sent at Create's rate.
- Items on belts and depots are not processed by the port, so they throw no sparks.
- Particles are made on the server and sent to everyone near, not on each client.

## Blaze Burner effects 2026-12-03

Type-checked and unit-tested only (`tools/check_module.sh all`), **not built or played**. Rules are `rules/burner_effects.rs` (pure, tested); the glue is
`machines/burner.rs` (its module doc lists the differences). What was ported:
- **Burner particles** (`BlazeBurnerBlockEntity.spawnParticles`): once a client tick, a large-smoke puff (always over an open top, one in eight under a
  basin) and, from fading up, a flame (soul flame when seething) round the head. From the burner's `block_entity_client_tick` (`parts.rs` -> `burner::observe`,
  `ClientHost::add_particle`). Needs `flame`, `soul_fire_flame` and `lava` particle keys (`compat::host_services` registers them).
- **Fuel burst** (`spawnParticleBurst`): twenty flames (soul flames for a Blaze Cake or a creative cake that makes it seethe) when a player's click is taken
  (`try_insert`), sent by the server with `send_particles` (count 0 = velocity).
- **Crackle** (`BlazeBurnerBlock.animateTick`) and the **Lit Blaze Burner's `animateTick`** (large smoke, crackle, soul or lava): Horizon has no block
  `animateTick`, so the client tick asks it with the chance vanilla's random sampling (667 tries of range 16 and 32, `nextInt(r) - nextInt(r)` per axis)
  would give that block from the camera (`animate_chance`, checked to sum to the tries over the whole box).
- **The head's rise** eased (`headAnimation` chase 0.25, started at 0 when first drawn) over a basin or a Fluid Tank; the Blaze model switches to its active look
  once `animation > .125`, as in Create. A Ponder scene's burner still goes up at once.
- **The scrolling flame** (`blaze_burner/flame`, drawn from `block_above`, rotated with the head, full bright) with `draw_terrain_model`'s UV shift over
  `blaze_burner_flame_scroll` or `..._superheated_scroll`; a hidden model (`blaze_burner/flame_sprites`, `tools/content/burner.py` `FILES`, committed JSON) names the
  two sprites so the game loads them, as the belt's does.

Differences and what to check in game:
- **The Lit Blaze Burner now has a block entity** (Create has none; `tools/block_entities.txt`), only so it ticks on the client. A lit burner already in a world
  has none until it is lit again, so it shows no smoke there. Its smoke is `add_particle`, not `addAlwaysVisibleParticle` (not seen from far away).
- **Unverified guess: the scroll sprites' size.** `FLAME_SCALE` (0.5, 0.5) assumes `blaze_burner_flame_scroll` and `_superheated_scroll` are twice the 16x16
  flame in each direction (Create scrolls half the sprite's width and height). If the flame shows the wrong part of the texture, change `FLAME_SCALE`. Also unchecked:
  that the flame model uses `create:block/blaze_burner_flame` (the source of the shift), and that `draw_terrain_model` shifts it like the belt's.
- The burst is made by the server for every player near and only for a player's click: a Mechanical Arm or Deployer feeding the burner makes none (Create's server
  side makes none either). The crackle is `play_local_sound` on the blocks' group; a hot burner is not heard far.
- Not ported: the stock keeper's look (`LOGISTICS_HAT`, flame beside a Stock Ticker), the capture particles, and the particles and crackle in a Ponder scene
  (a virtual burner makes none in Create either).
- Check: a fuelled burner smokes and throws flames, a soul-flame ring when seething; clicking fuel on it bursts; a basin above raises the head smoothly over ~1 s,
  and the flame texture scrolls under the basin (faster when hotter); lit burners smoke, crackle and spit lava (soul ones souls); crackle every few seconds
  near a burner.

## Connected textures 2026-12-03: Item Vault

Seen in game on 2026-12-22 (`native-11cd443-0ac8b34aed1b`, daylight): a single vault, 1x1x3, 2x2x4 and 3x3x5 along z and 3x3x5 along x join and are lit.
Breaking the front centre block of a 3x3x5 splits it into smaller vaults that draw as such; two side by side keep their borders; at night
they are dim, not black. Not tried: the Wrench, and a comparison with Create in Java. A play-test found that a merged 3x3 Item Vault looked like nine separate
blocks: the port drew no connected textures anywhere. The vault now draws Create's (`ItemVaultCTBehaviour`); casings, chassis and the
Mechanical Crafter still don't (next steps below).

- **Rules:** `rules/connected_textures.rs` ports `ConnectedTextureBehaviour.buildContext` (up/right directions, UV reversal), every
  `AllCTTypes` type (sheet size, requirement, `getTextureIndex`), `CTSpriteShiftEntry.getTargetU/V`, and what `CTModel` does to a quad
  (vanilla's `FaceInfo` corners, `BlockFaceUV` rotation, a blockstate's `x`/`y` turn). `vault_faces` gives a vault block's outer
  faces, each as a quad on the right sheet (`VAULT_TOP/FRONT/SIDE/BOTTOM`: `_medium` for a vault that isn't `large`, `_large` for one
  that is) plus the plain `_small` quad as a fallback. `rules/item_vault.rs` gained `contains` (same vault = same controller). 11 tests, plus one for `contains`.
- **Glue:** `machines/item_vault.rs` sends `Controller`, `Size` and `Length` in an update tag, syncs a block whenever they change, and
  draws in `block_entity_submit` with `draw_quad` (6 quads at most, inner faces left out), then `keep()`.
- **Sheets:** Create's art, read from the player's own jar by the `[[jar]]` layer; the package carries none of it. The blocks atlas
  lists every `textures/block/**` file, so a sheet in the jar should be a sprite `draw_quad` finds (`create:block/vault/vault_top_medium`).
- **Ponder:** a scene draws a block's own model as well as its block entity, so there the vault shows its plain model only.

**Why the block entity draws it, not the chunk mesh.** Horizon has no hook into section meshing (`docs/design/mod-api/section-meshing.md`
is a proposal), and its OptiFine CTM support joins by block, not by Create's "same vault" rule. An overlay on the chunk-mesh model
would z-fight and be lit by the block's own cell, which is dark inside an opaque block. So the vault leaves the chunk mesh
(`render_shape: ENTITYBLOCK_ANIMATED`, `tools/content/item_vault.py`) and its block entity draws each face. Everything a face needs is
the block's own `Controller`/`Size`/`Length` and state (a vault's blocks all hold the same), not its neighbours, so the geometry is kept
and rebuilt only when those change. The block also says `occludes: false`. Without it, its cell would get no light (a block entity's draw is lit by its own cell)
and the quads would be black.

Costs of that choice (also at the top of `machines/item_vault.rs`):
- Light passes a vault block as it passes leaves (one level less), so a vault wall doesn't fully darken the room behind it.
- The faces are lit flat by the block's own cell: no smooth lighting or ambient occlusion, a little darker than the stone beside them.
- Blocks beside a vault draw their faces against it, hidden but drawn.

**What to check in game** (build, then `create-new`):
1. One vault block: it looks like Create's single vault (the `_medium` sheet's lone tile), all six faces, the right way round.
2. A 1x1x3 line along x and another along z: the sides run as one long vault with no seams; the two ends show the front; top and bottom
   join along the length.
3. A 2x2 and a 3x3 vault (`large`): the 3x3 uses the `_large` sheets; the front shows one picture across nine blocks, and the sides,
   top and bottom run together. Compare with Create in Java if you can: a face that is mirrored or turned 90 degrees means a frame or
   UV-rotation mistake (`vault_frame`, `VAULT_MODEL`), so note which face and axis.
4. Two separate vaults side by side, which Create keeps apart (different axes, or past the maximum length): a seam between them.
5. Break a block of a 3x3: the vault splits and every block shows its lone texture again within a second. Wrench a top face: the block
   turns and stands alone.
6. Lighting: a vault in daylight and in a dark room with a torch. Faces should be lit, not black. Check whether the flat lighting
   bothers you.
7. `latest.log`: no panics; frame time with a few large vaults on screen.

If a vault is invisible, no sprite was found at all: check that Create's jar is layered (`[[jar]]`).
If it shows the plain small texture on every block, the `_small` fallback is being drawn, so the sheets didn't load.

**Next steps (not done):**
- **Casings** (`andesite/brass/copper/shadow_steel/refined_radiance/railway_casing`, OMNIDIRECTIONAL via `EncasedCTBehaviour`): they are
  plain blocks with no block entity, and they connect by their neighbours' blocks (`CasingConnectivity`: same casing, side valid, not
  blocked), not by saved data. Doing them the vault's way needs a block entity per casing, plus a server tick that saves which
  neighbours connect (a mask, as `Rims` does for pipes) so the drawing can be kept. Encased shafts and cogs already have block
  entities (`machines/encased.rs`) and join the same casing walls. The rule side is ready: `CtType::Omnidirectional`, `default_frame`,
  `build_context`.
- **Linear chassis** (`LinearChassisBlock.ChassisCTBehaviour`: OMNIDIRECTIONAL `linear_chassis_side`/`_end`/`_end_sticky`, its own up,
  right and horizontal reversal): it has a block entity; it needs its frame ported and the connected-neighbour mask.
- **Mechanical Crafter** (`CrafterCTBehaviour`: front `BRASS_CASING`, sides VERTICAL/HORIZONTAL `crafter_side`, `reverseUVs` by
  facing; connects to crafters with the same facing that `CrafterHelper.areCraftersConnected`). It is drawn by `machines/crafter.rs`
  already, and the crafter world knows its connected groups.
