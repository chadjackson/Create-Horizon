# Airships: Create Simulated and Create Aeronautics

The first stage of porting [Create Aeronautics](https://modrinth.com/mod/create-aeronautics) 1.3.3 (its three parts:
Simulated, Aeronautics and Offroad) to this port. It's a ship that is one physics body: build it, glue it, assemble it,
lift it with hot air, push it with a propeller, ride it, and set it down again. The rest of the mod, and how it will be
done, is in [Plan](#plan) below.

- **Code:** `mod/src/machines/airship/` (the glue to the game; `plot.rs` keeps live ships' blocks, `joints.rs` joins ships: the Swivel Bearing and Merging Glue) and
  `mod/src/kinetics/src/rules/airship.rs`, `airship_plot.rs` and `airship_joints.rs` (the rules, tested without the game).
- **Physics data:** `tools/airship_physics_data.py` writes `rules/airship_physics_data.rs`, every block's mass,
  volume, friction, restitution, "fragile" and floating material, from Simulated's and Aeronautics' own
  `physics_block_properties` and `floating_materials` (the player's jar, MIT) and Sable's rules and tags as the Cogtopia
  port's Java oracle captured them (`tests/java-oracles/sable_block_properties.json`, MIT). `rules/airship_physics.rs`
  reads it, and holds the water rules; `machines/airship/water.rs` and `fragile.rs` are their glue.
- **Content:** `tools/content_airship.py` writes the blocks into `content/` in their own namespaces, `simulated:` and
  `aeronautics:`, with the mods' own ids and block states. `tools/content_aeronautics_data.py` imports the mods' MIT
  recipes and tags from the player's jar, keeping only those whose every item, tag and recipe type the port has.
- **Physics:** [Rapier](https://rapier.rs) 0.36, through `sable-core` from the
  [Cogtopia port](https://github.com/a11q1/cogtopia-horizon) (MIT), vendored under `mod/src/vendor/`; joints between ships use the same port's
  `simulated-core` soft constraint solver. Sable's own code (PolyForm Shield) isn't used. Credits and licences are in `mod/NOTICE.md`.
- **Art:** the mods' art is All Rights Reserved, so the package draws placeholders. Players who own the Aeronautics
  jar can layer the real art over them (below). Nothing of it is committed or packaged.

No code of Simulated, Aeronautics or Sable was read. The behaviour comes from three sources:

- the mods' pages and in-game texts (their ponder scenes and tooltips);
- their data files and config defaults;
- measurements of the running Java game, made by the Cogtopia port's lab (`reports/workstreams/` there).

## Playing it

1. Build a ship. Its blocks must be held together, as Create's glue requires.
2. Select it with Super Glue, from one corner to the opposite one.
3. Put a **Physics Assembler** next to it (or inside the glue), and right-click it.
4. The glued blocks become one ship, which falls and rests like any heavy thing.

**On a ship:**

- **Hot Air Burner:** right-click it to light it or put it out.
- **Propeller:** right-click it to stop or restart it. A wrench reverses its thrust.
- **Value panels** (a burner's most hot air, a wheel's limit): as in the world, look at the panel and hold the right
  button for its board.
- **Physics Assembler:** right-click any one on the ship to set the ship down as blocks. That only works when it is
  slow, level and on or near the ground.

**Lift:** a burner fills the balloon above it. The balloon is the space enclosed by Hot Air Envelopes or wool, with the
burner in its floor. The ship rises until lift and weight balance.

**The real art:** with your own copy of `create-aeronautics-bundled-1.21.1-1.3.3.jar`, run this:

```sh
python tools/aeronautics_art.py <the jar> <instance folder>
```

It writes a resource pack of the three mods' own models, textures and text into that instance, and turns it on. The
pack also holds the mods' Ponder structures and texts, which the port's Ponder scenes for the three mods play on
(below): rerun it after updating, or the scenes aren't listed. With
`--out <folder>` instead of the instance it only writes the pack there and checks it (`--create-jar <Create's jar>`
also checks what the mods borrow from Create). Before writing, it matches every block and item of the port to its art
(all of them but the invisible ship anchor have some), leaves out a mod block state file whose states don't fit the
port's block (that block keeps its placeholder) and checks that every model, parent, texture and OBJ material named
resolves. Offroad's tires are OBJ models (`neoforge:obj`), which Horizon's model loader reads itself, so they are
copied as they are; the Wheel Mount draws the tire's own model when the pack has it.

**Goggles:** wearing Engineer's Goggles, look at a propeller, a burner or vent, levitite, a Wheel Mount or a sensor
(in the world or on a flying ship) to see what it does. `/airship goggles <x> <y> <z>` (operators) prints the same
lines.

**Config:** `config/create_rs/simulated-server.toml`, `aeronautics-server.toml` and `offroad-server.toml` hold the
mods' own server config keys, with their defaults (a world's `serverconfig/create_rs/` copy wins). They are read when
a world opens and again when a file is saved while it runs. Keys this port doesn't use yet say so in the file.
`/airship config` lists the values that differ from the defaults; `/airship config <key>` tells one.

**Offroad (wheels):** put Wheel Mounts on the sides of a ship, each facing out, and right-click the front of each
with a tire (Small, standard, Large or Monstrous). On a ship each one is a wheel with its suspension: the ship rests
and rolls on them. Turn a mount through a shaft into its back and its tire drives the ship; redstone on its top brakes
it; redstone from one of its sides swings its tire toward that side. Mirrored mounts swing their tires opposite ways
round, so to turn a ship power its front pair from opposite sides (the left one's from the front, the right one's from
the back). Put the tires on before assembling: an item can't be put on a flying ship's block yet.

**For test worlds:** `/airship list` and `/airship clear` (operators only). `clear` removes every ship in the
dimension and puts nothing back.

## Behaviour

**Evidence:**

| Tag | Source |
|---|---|
| `docs` | The mods' in-game texts. |
| `data` | Their data files or block states. |
| `config` | Their generated config defaults, as the Cogtopia lab captured them. |
| `measured` | The Cogtopia lab, watching the Java game. |
| `assumed` | Chosen here. |

**Status:**

| Status | Meaning |
|---|---|
| `done` | Seen working in this game. |
| `coded` | Proven by rules tests only. |
| `adapted` | Works, but differs from the original. |

| Behaviour | Evidence | Status |
|---|---|---|
| Glued blocks next to or under a Physics Assembler become one ship when it's right-clicked | docs (Physics Assembler ponder) | done |
| A ship falls, collides with the world and comes to rest on the ground | docs ("Simulated Contraptions have physics") | done |
| Block masses the lab weighed: stone 2, planks 0.5, envelope and wool 0.25, burner 4, iron block 4, slab 1, redstone block 0.5, slime block, dirt and glass 1, fence 0.25, bedrock 1000 | measured | done for the first seven; coded for the rest |
| Every other block's mass, and each block's volume, friction and restitution, from the data: Sable's weight classes (`#sable:super_light` 0.25, `light` 0.5, `normal` 1, `heavy` 2, `super_heavy` 4, `weightless` 0), volumes (`half_volume` 0.5, `quarter_volume` 0.25), and the mods' own rules (handles and nameplates super light, the Steering Wheel light, a docking connector half when extended); a state can change them (a double slab weighs and displaces twice a slab); an untagged block weighs 1 | data (the mods' jar; Sable's rules and 1.21.1 tags as the Cogtopia oracle captured them, which this port's resolution reproduces block for block) | coded |
| Where the data and the lab disagree the lab's number is kept: the Redstone Block (data 4, as a `#c:storage_blocks` it is `#sable:super_heavy`; weighed 0.5), the Hot Air Burner (no rule, so 1; weighed 4) and the Symmetric Sails (data 0.25, `#sable:super_light`; weighed 1). The earlier guesses by name are gone: glass now weighs 1 (it was 0.5), as the lab weighed it | measured, data | coded |
| Blocks newer than the captured 1.21.1 tags weigh the default 1, except Pale Oak's, which take Oak's; `iron_chain` is the old `chain` | assumed | coded |
| Slippery and sticky blocks, on a ship and under it: ice, packed and blue ice slide (friction 0), honey, soul sand and soil, cactus and Create's belt grip (1.65), mud 0.25, a grindstone 0.05; the rest 0.6 | data (`#sable:slippery`, `#sable:frictive`, `mud`, `grindstone`), measured (the default: the lab's μ ≈ 0.64) | coded |
| Bouncy blocks (`#sable:bouncy`: slime, and the envelopes) give back half the speed they hit with (restitution 0.5); the rest none | data, measured (the lab's 0.518 for 0.5) | coded |
| A ship's fragile blocks (`#sable:fragile`: leaves, ice, melons, pumpkins, cactus, bamboo, lily pads) break when it crashes, dropping their items where they were | data (the tag), docs ("Fragile", the assembler's ponder), assumed (what breaks them: a change of speed of 6 blocks/s in one tick) | coded |
| Gravity 10.951 blocks/s², damping 0.08962 per second | measured | coded |
| A redstone-powered burner fills the balloon above it, from the top down | docs | adapted: on a ship the burner is switched by a click, and redstone is read only when the ship is assembled |
| The balloon is the space enclosed by airtight blocks (`#aeronautics:envelope` and wool); other blocks inside take room | docs, data (tag) | coded |
| Burners side by side in the floor share one balloon | assumed | coded |
| Lift is capped by the balloon's size and scaled by redstone power | docs | coded |
| Lift: 1.5 (`hotAirStrength`) × gravity newtons per cell of hot air, falling with height (pressure scale height 128 blocks), none above the build height | config (1.5), docs (weakens with altitude), assumed (the formula, the 128) | done: a 6 × 6 × 6 balloon climbs from y 97 and settles near y 139 |
| The balloon fills and empties at 1.5 % of the gap each tick (about 8 s to 90 %) | assumed | done |
| Envelopes and wool drag the ship through the air: quadratic in speed, so that the measured shell falls at 8 blocks/s | measured (the terminal speed), assumed (quadratic, shared by the airtight blocks) | done: the climb settles instead of bobbing |
| A player standing on or in a moving ship is carried with it | docs ("remain completely interactable") | done |
| On a dedicated server the same holds over a real connection: a ship assembles, falls, rises on hot air with a player inside (not kicked for flying by the server's anticheat), is pushed by its propeller and answers levers switched on it or in its plot | assumed (needed to play) | done: `ships.py` against a dedicated server on localhost, 12 of 13 checks (the set-down click's aim is less reliable over a connection); a second player on a ship is untested (one account) |
| A propeller pushes along its facing; reversing its spin, or a wrench, reverses the thrust; thrust fades as the ship flies into its own airflow | docs | done for the push and its direction (128 RPM: 3.5 blocks along its axis in 5 s); the wrench and the fade are coded |
| Propeller thrust: 2 N per RPM; airflow 0.1 block/s per RPM (`woodenPropellerAirflow`) | config (the 0.1), assumed (the 2 N, the meaning of airflow) | coded |
| A propeller is a kinetic block: it turns with the Create network on its shaft, also on a flying ship, and takes a stress impact of 4 | config (the impact) | done: a creative motor in the plot turns it at 128 RPM through a clutch |
| A ship's blocks keep existing and working while it flies: they live in a storage plot near the world border, kept loaded, where machines, redstone and burners run as usual | docs ("remain completely interactable") | done: the plot goes live with all 160 blocks |
| Clicking a burner, lever, door or other block on a flying ship uses the real block in the plot | docs | done for the burner and a lever (the lever closes a clutch in the plot) |
| A right click with a block on a flying ship's block puts that block on the ship, in front of the face clicked (a sneaking click does it on a block that has a use of its own; on a live ship the stand-in below places it, with its facing; this port's own placement in the default state is kept for a click the game refuses); a left click breaks a ship's block, its drops going to the player, and the ship grows, shrinks or splits with it | docs ("remain completely interactable"), assumed (default state; survival takes two left clicks a unit of hardness, whatever the tool) | done: stone placed on a hovering raft's top makes it 15 blocks; a creative left click breaks it, a survival one needs three for stone |
| A right click on any other block of a flying ship is the game's own use of it, made in the plot by a stand-in player that holds the player's stack, stands a block and a half back from the point clicked along the player's look turned into the ship's frame, and sneaks when the player sneaks: the block's use with the item, without it, then the item's own use (a water bucket fills a cauldron, a dye colours a sign, flint and steel lights a candle, a spring or rope is joined); a block item is placed as vanilla places it, with the facing the click gives. What the stand-in holds afterwards goes back into the player's hand and anything else to the player; a creative player's hand stays, and only an item they don't have yet is given (vanilla's `createFilledResult`) | docs ("remain completely interactable"), assumed (the stand-in, the 1.5 blocks; an adventure player uses blocks with an empty hand) | coded (`w4_shipuse.py`: the bucket and the furnace's facing) |
| A block with a menu on a flying ship (a chest, a barrel, a furnace, a hopper, a brewing stand) opens it for the player, and it stays open while the player is within reach of the block where it is on the ship now (the reach, plus vanilla's 4 for an open container, from the eye to the block's box as the ship is turned); farther, it closes. The port's own views on a ship (a Toolbox's, a Frogport's) open for the player too | docs ("remain completely interactable") | coded (`w4_shipuse.py`: the chest opens, stays open, keeps what was moved, and closes 20 blocks away) |
| A use the game refuses while a player's own turn runs (a guest's click) waits for the level tick, and is made then if the player still holds the same stack | assumed | coded |
| A burner on a flying ship follows its redstone and its own state; a propeller follows its live speed | docs | done for the propeller (0 → 128 RPM as its clutch closes, back to 0 as it opens) |
| A change in the plot rebuilds the drawn ship and its physics body; a ship that comes apart becomes several ships | docs ("Disconnected sections … will split off") | done for a change (a lever set in the plot stops the flying ship's propeller); splitting is coded |
| The chunks under a flying ship stay loaded | assumed (needed to play) | coded |
| On a ship a Propeller Bearing's sails are drawn turning about its axis at its speed: the block in front and the sails joined to it through sails | docs (its ponders show them turning), assumed (they turn as drawn only: they collide and weigh where they are) | done: a ship's bearing turns its sails as drawn |
| A Propeller Bearing pushes its ship along its facing with the sails attached in front: thrust `3.409 · ω^1.0598 · sails^0.6745` N (ω in rad/s), reversed by its spin or a wrench, nothing with fewer than 2 sails | measured (the law, at rest), docs (the 2 sails, the reversing), assumed (on a ship, sails count when joined to the block in front through sails; the airflow fade is the propellers') | done: eight sails at 256 RPM lift a plank raft 5.6 blocks; one sail pushes nothing |
| Create's sails, sail frames and Simulated's Symmetric Sails count as a bearing's sails | data (`#create:windmill_sails`) | done for Create's sails |
| A Gyroscopic Propeller Bearing pushes by the bearing's law but holds its push upright (straight down when it faces down), turning it back by up to 45°; a redstone signal sets it along its facing | docs (its ponder), assumed (the 45°) | done for holding it upright: eight sails at 256 RPM lift a raft 53 blocks, tilting at most 13° where a plain bearing's raft turns over; the redstone signal is coded |
| Levitite Blend is a fluid with a bucket, mixed in a heated basin from four End Stone Powder, two zinc nuggets and 500 mB of water (500 mB of blend); crushing End Stone gives the powder | data (the mod's recipes, imported), assumed (its colour, and that it flows as water, slower) | coded |
| Heat crystallises Levitite Blend: a torch, fire, lit campfire, magma or lit blaze burner next to it (a cube one block round), or netherrack or a coal block touching it; the crystal then spreads through all the connected blend, a block every 4 ticks; sources become Levitite (Pearlescent Levitite with soul fire, soul torches, soul campfires, soul sand or soul soil), flowing blend vanishes (read from the fluid itself: its source flag); clay, mud, packed mud and coarse dirt touching the new crystal break, as moulds | docs (its ponder), data (the mod's catalyst and mould tags), assumed (the reach, the speed, what flowing blend becomes, the cap of 4096 blocks, and that the moulds break without drops) | done: a torch in a clay mould crystallises a 3 × 3 pool into Levitite and breaks the mould, a soul torch makes Pearlescent Levitite, netherrack under a corner starts it, and a pool with no heat stays blend; reading source and flowing blend from the fluid state is `coded` |
| A catalyst item used on the blend starts the reaction there: flint and steel (it wears by one use), a fire charge (one is used up), a torch or a campfire (kept), and a soul torch or soul campfire for Pearlescent Levitite; a creative player's item isn't spent. The click is the blend's when the player's look, within reach, meets the blend before any block | data (`#aeronautics:levitite_catalyzer`, `levitite_catalyzer_no_consume`, `levitite_soul_catalyzer`), assumed (how the click finds the blend, that flint and steel wears and a fire charge goes by one, the item's own use sound) | coded |
| Levitite and Pearlescent Levitite hold a ship up, each block 10 mass units of it, never more than its weight (a ship can't climb on levitite alone), and resist motion: strongly when slow, much less from 3 blocks a second | docs (its ponder; the mod shows lift and mass in the same unit, "kpg"), data (`floating_materials/levitite`, read from the data table: lift 10, transition 3, frictions 2/0.1 up and down, 1.5/0.05 sideways), assumed (the resistance as a deceleration in the share of the weight held) | done: four blocks hold a stone raft between y 109.4 and 110.1 in mid-air for 10 s without lifting it; one block lets it down |
| End stone blocks (`#sable:end_stones`, the End Stone Brick slab at half) float a ship as levitite does, 2 mass units a block, resisting motion less | data (`sable:end_stone`: lift 2, transition 2, frictions 0.4/0.02 and 0.3/0.01) | coded |
| In water a ship's blocks float: each block under water is pushed up by the water it displaces (its volume from the data, water weighing 1 a block), at its own centre, so planks (0.5), wool and envelopes float and stone (2) sinks; the water brakes each block, quadratic in its speed with a little linear drag, so a ship settles at the surface and sinks slowly | data (the volumes), assumed (the water's weight, the Cogtopia core's float drag coefficient of 1, the linear drag of 0.5, a block's submersion by its centre's height) | done: a plank raft floats with its floor a little under the surface (y 85.0 to 85.2) and a stone raft sinks, braked by the water |
| The water is read as the game holds the fluid: any fluid in `#minecraft:water` buoys (still and flowing water, a waterlogged block, kelp, seagrass, a bubble column, a mod's fluid tagged as water) at its own height in its block (a source 8/9 of the way up, flowing water its amount in ninths, a whole block under more water), so a raft floats lower on flowing water than on still water; lava and other fluids don't buoy | vanilla (`FluidState.getHeight`, `FluidTags.WATER`), assumed (that lava and other fluids don't buoy a ship) | coded |
| A Hot Air Burner's value panel (on its four sides) sets the most hot air it gives, 0 to 500, scaled by its redstone; a lower setting lifts less, so the ship settles lower | docs ("The input panel can be used to select the maximum Hot Air output"), config (`hot_air_burner_max` 500), assumed (the sides; the top to start) | done: at 500 a balloon settles near y 162, at 48 near y 128 |
| A Steam Vent fills the balloon above it like a burner, opened and scaled by its redstone level; its value panel sets its full output, 0 to 5000 steam, times the boiler's engine efficiency; it counts as one engine on its boiler, so vents and engines share the heat | docs (its ponder), config (`steam_vent_hot_air_amount` 5000; steam lifts as hot air, `steamStrength` 1.5), assumed (its boiler is the tank right below it; the panel's sides and starting value) | coded |
| A Steering Wheel turns its shaft a step at a time (45° a click, the other way when sneaking) within its limit either way; a comparator reads its share of that, 0 to 15 | docs (its ponder) | done: a comparator reads 8 at 45° and 15 at 90°; with its panel at 45° one click reads 15 and a second is refused; a sneak-click turns it back |
| The Steering Wheel's value panel, on its rim, sets its limit ("Max Angle"): 45° to 720°, 90° to start | docs ("The maximum turning angle can be configured using the value panel", "proportional to the configured maximum Angle"), assumed (the range, the start, the rim) | coded |
| On a flying ship a block's value panel is used as in the world: looking at it outlines its box and shows its label and hint, holding the right button opens its board, and letting go sets it in the ship's block (in its plot), which acts on it at once (a burner's lower setting lets the ship settle lower); a click on the panel doesn't use the block (a burner's panel doesn't light it); the server refuses a player out of reach, sneaking, or in adventure or spectator mode, and keeps the value in the panel's range. `/airship panel <x> <y> <z> [<side> <value>]` (operators) reads a panel, or sets it through the same checks | docs (Create's value boxes; the burner's and wheel's panels above), assumed (1 block of reach past a world panel's, for the ship's motion; the client's copy of the panels' numbers read again every 10 ticks, at once after a setting) | coded |
| An Envelope Encased Shaft is a shaft through an envelope: it turns as a shaft and is airtight, a balloon's wall | docs (its name), data (`#aeronautics:envelope` in the mod's tags) | coded |
| Honey Glue glues a box as Super Glue does, but only a Physics Assembler takes it: Create's moving structures ignore it, while a ship takes both glues; it leaves the level with the ship and comes back at set-down | docs (its ponder) | done: a raft glued with Honey Glue alone becomes a ship and falls; `assumed`: one in a stack with 99 uses, as Super Glue; its recipe is the mod's: a Spout fills an iron plate with 500 mB of honey |
| A Mounted Potato Cannon takes the Potato Cannon's ammunition into one slot (hoppers and funnels fill it, as does a click with ammunition); rotation charges it; a redstone signal fires it out of its barrel once charged, again and again while it stays; a block in front stops it | docs (its ponder), assumed (full charge after one turn of its shaft; stress impact 4; the blocked front) | done: a click loads 16 potatoes, a redstone block fires four in three seconds at 64 RPM, and without it the cannon stops |
| An Altitude Sensor gives a signal that rises with its height: 0 at y -64, 15 at y 320 (about 26 blocks a level), on every side, and strongly into the block it's put on; a comparator reads it too | docs (its ponder: "outputs a redstone signal based on its elevation", "travelling upwards increases the signal"), assumed (the default range; the comparator) | done: 6 at y 80, 10 at y 200; on a ship, 10 hovering at y 200 and 7 landed at y 121 while its plot stays up |
| The Altitude Sensor's range and direction are value panels: its lowest height on the left of each side, its highest on the right (y -64 to 320), and on its top whether it is stronger upwards or downwards | docs ("The minimum and maximum altitudes can be changed in the UI", "It can also be set to decrease in strength as it travels upwards"), assumed (the panels' places, the bounds, a range set upside down means the same) | done: at y 80 the default gives 6, a range of 70 to 90 gives 8, falling gives 7 |
| A Wrench on an Altitude Sensor turns its dial (`dial` linear or radial) and tells its height and air pressure on the action bar; the pressure is the one that weakens lift, 100 % at sea level and below, 0 % from the build height | docs (its ponder: goggles show "air pressure and exact altitude", "A Wrench can also be used to see more precise changes"), data (`dial`), assumed (the pressure curve, shown on the action bar for the goggles) | coded; `adapted`: the goggle readout is on the action bar |
| A Velocity Sensor measures its speed along its facing axis only, full signal at its panel's speed (15 blocks/s to start: 1 level per block a second); its signal comes out of the face away from its motion (`powered` 1: its front, 2: its back, 0: still), or towards it as its other panel says | docs (its ponder: "The value box can configure the speed of maximum signal", "It can also change the output side"; "Away", "Towards"), data (`powered` 0/1/2), assumed (1 to 64 blocks/s, 15 to start; the panels round its axis, the speed on the left) | done: 0 still; on a falling ship 9, 7, 5, then 0 at rest |
| A Gimbal Sensor gives a signal out of its downhill sides, each horizontal axis on its own: full at its panel's tilt (45° to start); level gives nothing; its top panel inverts it, out of the uphill sides | docs (its ponder: "emitted downhill", "Each axis operates independently", "The value boxes can configure the angle of maximum signal... and invert the output direction"), assumed (1° to 90°, 45° to start; the angle on its sides, the direction on its top; `axis` only orients the block) | coded |
| An Optical Sensor casts its beam as far as its panel on its back says (16 blocks to start) where it looks (`target`: up for ceiling, down for floor, along its facing for wall) and gives 15 for a block against it, falling evenly to 1 at that reach, 0 for none; `powered` shows a hit | docs (its ponder: "signal strength is relative to its detected block's distance", "The maximum distance can be configured using the value panel"), data (`target`, `powered`), assumed (1 to 64 blocks, 16 to start, the back, the scale, what `target` means, any block with a collision shape stops the beam; its filter isn't ported) | done: 13 for stone 3 blocks ahead, 15 against it, 0 without; on a landed ship 15 for the ground under it |
| A Laser Pointer shines along its facing, as far as its panel on its back says (32 blocks to start), while it has a redstone signal, its laser's power the signal's level; a Wrench inverts it (15 less the level, so it shines unpowered); blocks stop the laser | done: a powered pointer lights a Laser Sensor at 15; a block in the beam puts it out |
| A lit Laser Pointer's beam is drawn: a thin red bar from its front to the first block in the way (or its reach), cast against the client's world once a tick | docs (its ponder shows the laser), assumed (the look: a placeholder, 2 pixels across, red; a pointer on a flying ship isn't drawn) | coded | done: a red beam from the pointer to the block in its way |
| A Laser Sensor gives the power of the strongest laser that reaches it, from any side, while it reaches it | docs (its ponder: "emit a signal dependent on the laser power"), assumed (any side; the strongest; colour filters aren't ported) | done (with the Laser Pointer's row) |
| The sensors are placed: the Altitude Sensor like a lever; the Velocity Sensor and Laser Pointer pointing away from the face clicked; the Optical and Laser Sensors looking away from it; the Gimbal Sensor along the player's look | data (their states), assumed (the rules) | coded |
| On a flying ship a sensor reads its ship's real pose, not its plot's: its altitude, its speed (the ship's velocity at that block, turning included), its tilt; its beams are cast both in the plot (the ship's own blocks) and in the world from where it really is, turned with the ship, and the nearer hit counts. Off a ship it is a still, level block | docs ("remain completely interactable"), assumed (how) | done for the altitude, velocity and optical sensors on a falling raft; `adapted`: a laser from the world doesn't reach a sensor on a flying ship |
| A Throttle Lever gives an analog signal of 0 to 15 like Create's Analog Lever; a wrench inverts it (15 less the level) | docs | done: five clicks give 5, a wrench makes it 10, a sneak-click then 11; `adapted`: set by clicks (click raises, sneak-click lowers) where the original is dragged |
| A Smart Propeller pushes across its pivot axis, as near straight up as it can, driven through a shaft along that axis; a wrench reverses it | docs (its tooltip), assumed (the shaft, and the wooden propeller's thrust) | coded |
| A Redstone Accumulator holds an analog signal: a signal at its back raises its output a level each interval, one at a side lowers it, and without either it keeps its level; its output comes out of its front, and a comparator reads it | docs (its ponder), data (`powered`, `side_powered`, `powering`), assumed (a level per interval whatever the strength; back and sides together hold; 10 ticks to start) | done: a back signal charges it to 3, it holds 3, a side signal discharges it 2, 0 |
| A Redstone Inductor's output steps a level each interval towards its input, or towards 15 less it when inverted; a click switches between Copy and Invert | docs (its ponder; `Copy`, `Invert`), data (`inverted`, `powered`), assumed (a level per interval; 10 ticks unless set; `powered` shows an output above 0) | done: steps to 6 and then 15 with 15 at its input; a click inverts it |
| The Accumulator's and Inductor's interval is their value panel on their top, from 2 ticks to an hour, on Create's brass diode board (ticks, seconds, minutes) | docs ("Using the value panel, the rate of change can be configured", "can range up to an hour"), assumed (the board: Create's Pulse Repeater's; the top) | done: set to 2 ticks an Accumulator charges to 11 where the default one reaches 2 |
| A Directional Gearshift relays nothing unpowered, relays rotation with its straight side powered, reverses it with its reverse side powered, and relays nothing with both | docs (its ponder), data (`facing`, `axis_along_first`, `left_powered`, `right_powered`), assumed (the straight side is the left seen from the front with the shaft upright) | done: 0 unpowered, 64 RPM straight, -64 reversed, 0 with both |
| An Analog Transmission is an Encased Cogwheel with a shaft through it; an analog signal gears its cogwheel down against the shaft (through the cogwheel, the shaft up) | docs (its ponder: 10 and 4 RPM, 64 RPM the other way), assumed (the cogwheel at (16 − signal)/16 of the shaft, which gives the scene's numbers from 16 RPM) | done: the neighbour turns 16, 10 and 4 RPM at signals 0, 6 and 12; 16 RPM through the cogwheel gives a 64 RPM shaft at 12 |
| A full signal, or a network through a transmission that would turn too fast, lets its shaft and cogwheel go instead of breaking | docs (its ponder, "Too Fast") | done: at signal 15 the cogwheel lets go, and at 512 RPM the shaft stops and nothing breaks; adapted: the cogwheel that let go stands still and meshes with nothing |
| A Directional Linked Receiver gives the signal of Redstone Links on its frequencies by their angle: full straight ahead, less at a shallower angle, nothing from behind | docs (its ponder), assumed (straight-line falloff with the angle, 0 at 90°; the link's 256-block range; the strongest link wins) | done: 15 straight ahead, 8 at 45°, 0 from behind or without a transmitter |
| A Modulating Linked Receiver gives the signal of Redstone Links on its frequencies by their distance: full within its minimum range, nothing past its maximum, in proportion between | docs (its ponder), assumed (straight-line falloff; ranges 2 and 16 blocks when placed) | done: 15 at 2 blocks, 8 at 9, 0 at 20 |
| The Modulating Linked Receiver's ranges are two value panels on its front, either side of its frequency slots (the minimum on the left, the maximum on the right, 0 to 256 blocks); one set past the other takes it along | docs ("Minimum Range", "Maximum Range": its screen's lines), assumed (0 to 256, the places, the taking along) | coded; `adapted`: value panels where the original has a screen |
| The receivers take their frequencies as Redstone Links do (items on the two slots of the front) | docs ("respect the same item frequencies") | coded |
| On a flying ship the receivers measure from where they are in the world now, their facing turned with the ship (also for transmitters on ships) | assumed (needed to steer by a beacon) | coded |
| An Auger Shaft or Auger Cogwheel is a kinetic block along its axis (a shaft; the cog also meshes with cogs), stress impact 0.5; a wrench swaps one for the other, an Industrial Iron Block encases it | docs (its ponder), config (the impact), data (its states `axis`, `encased`, `section`) | done: a wrench turns a shaft into a cogwheel; a line of five knows its ends |
| Powered, a line of augers carries items along its axis, the way its spin says, and puts them into the block past its far end; each auger carries one stack, so a shaft in the middle keeps taking the same item from hoppers and funnels while it waits; they put items into the shafts in the middle of the line, never into a cog or either end | docs ("Powered Auger Shafts will transport items"; "Moving %s stacks / second"; "Items cannot be inserted or extracted from the Auger Cog… or either end"), assumed (1 block a second per 32 RPM; a positive spin carries towards the axis' positive side; the ends are `front` on the positive side and `end` on the negative, `middle` between) | done: 16 cobblestone from a hopper over the middle reach the chest at one end; spun the other way they wait at the far end, one stack an auger |
| Hoppers, funnels and chutes take the stack in transit out of a shaft in the middle of a line, from any face, but never out of a cog or either end (a lone shaft is both ends): items leave a line only past its far end or from its middle | docs ("Items cannot be inserted or extracted from the Auger Cog… or either end of the Auger"), assumed (every face of a middle shaft gives) | coded (the port's `container_gives`, asked per face and slot by the auger's `ITEMS` handler) |
| A Navigation Table holds one Navigation Item (`#simulated:rotate_with_nav_arrow`: a click puts it in, an empty-handed click takes it out, hoppers too) and gives a redstone signal out of the face towards the item's target, weaker as a face turns away: 15 × the cosine of the angle across the four faces round its top, nothing from its top and bottom; a compass points at its lodestone, or at the world spawn in the Overworld | docs (its ponder), data (the tag), assumed (the cosine law, the faces, one item) | done: with a compass it gives 15 towards the world spawn and 0 on the other sides; without it nothing |
| Nameplates side by side with the same facing read as one row (`position` left, middle, right or single); a name tag writes its name along the row, a dye colours the name, honeycomb locks it, and the name is drawn across the row | docs (its tooltip), data (its states), assumed (black text to start; dye and honeycomb used up, the name tag kept; at most 32 plates and 50 characters) | done: three in a row read left, middle and right; a name tag names the row |
| Holding the use button on a Handle hangs the player on it, pulled back to where they grabbed it (which breaks a fall) until they let go or are 3 blocks off | docs (its tooltip, "Break a very long fall by grabbing on to a Handle"), assumed (the pull of 0.4 of the gap a tick, the 3 blocks, 6 ticks after the last click heard) | coded; moving a ship by its handle (sneaking) and the scroll to change the distance are not ported |
| Each block collides with its own shape (slabs, carpets, levers), and weighs its mass whatever the shape; shapes thinner than 1/16 block are thickened, and a block with no shape holds its mass in a tiny core | assumed | coded |
| Setting down: refused when faster than 5 blocks/s, turning faster than π/2 rad/s, tilted more than 4°, out of the world, or not near the ground | config (the limits), assumed ("near": ground within a block or two under the lowest blocks) | coded |
| A ship that is set down returns to blocks, squared to the nearest quarter turn, with its glue | docs, assumed (the tolerance is on the tilt only; a turn about the vertical is squared) | done: 151 envelopes back in the world after landing |
| A ship is saved with the world and comes back after a restart | assumed (needed to play) | coded |
| The world's colliders round the ships are read again at once when a ship is assembled or set down (or a Docking Connector or Redstone Magnet is put in the world), and every 10 s; then every ship is woken, so one asleep on ground that went falls | assumed (needed: a ship built beside another stood on the first one's old blocks) | done: two merged rafts and a free raft fall when their platform is removed; a raft with a magnet placed after it meets the magnet |
| A Swivel Bearing whose cog turns takes the block in front and what its glue holds (glue holding the bearing itself stays behind) into a ship of its own, hinged at the bearing, in the world or on a ship; the bearing's turning top (the link block) goes with it, in the bearing's own cell of that ship | docs (its ponders), data (the link block drops the bearing; an assembled bearing weighs less) , assumed (which glue it takes) | done: a four-plank arm on a raft becomes its own ship when the bearing turns, the hinge holding it 0.13 blocks off the bearing |
| The hinge holds the link block's centre on the bearing's and turns the ship to the bearing's angle, which follows its speed as a Mechanical Bearing's (0.3° a tick per RPM): a servo of stiffness 1600 s⁻² and damping 40 s⁻¹, as a fixed joint turned by that angle in the Cogtopia port's soft constraint solver | measured (1600, 40), assumed (the angle's rate, the blocked axes as stiff as the servo, a correction speed of up to 40 blocks/s) | coded: rules tests hold a four-block arm on a fixed bearing within 0.15 blocks and turn it at 16 RPM within 10° of the bearing |
| A redstone signal unlocks the bearing: its ship spins freely about the axis, braked by friction; unpowered again it holds the angle the ship had | docs (`Unpowered -> Locked` is the default), config (`swivel_friction` 0.3), assumed (it holds where it is; the friction brakes 0.3 of its spin against its parent a second) | coded |
| The Swivel Bearing's value panel, on the sides round its axis ("Redstone Locking Behavior"), picks when it locks: Unpowered -> Locked (the default), Powered -> Locked, Always Locked, Always Unlocked | docs (the panel's and options' names; "This behavior can be configured using the value panel"), assumed (their order, the sides) | coded |
| The two hinged ships don't collide with each other, and a bearing in the world is no collider for ships | assumed (the link block shares the bearing's cell) | coded |
| A swivel's ship set down leaves its link block behind and lets its bearing go; a bearing whose ship is gone for 10 s lets go too; bearing and ship find each other again after a restart (the bearing keeps the ship's id and its angle) | assumed | coded |
| A slime ball clicked on a face of one ship and then of another merges them into one ship (one body, one plot): the smaller is turned about the vertical and moved so the glued faces touch | docs ("A Slime Ball can be used to merge any two Simulated Contraptions"), data (`simulated:merging_glue` is `#c:slime_balls`), assumed (the smaller one moves, a real merge, no glue block left, its momentum not kept, one slime ball used outside creative) | done: a slime ball on raft A's east face and raft B's west face makes them one ship of 20 blocks, which falls as one |
| Merging Glue refuses two upward or two downward faces, a horizontal face with a vertical one, the same block, the same ship, a block in the way (in front of either face, or where the moved ship's blocks would land), a face whose block isn't solid, and faces more than 4 blocks apart | docs (its lines), config (`mergingGlueRange` 4), assumed (what support and range mean) | done: two upward faces are refused ("Cannot glue two upwards faces together!") |
| A Spring item clicked on a face, then on another (in the world or on ships), puts a spring block in front of each and joins them: stretched past its length the ends pull together, squeezed they push apart, on whichever ships they are on | docs (its tooltip: "Connects two blocks with a spring"), data (its `facing` and `size` states) | done: a spring from a stone ceiling to a raft puts a spring block on each ("Spring attached (3.0m)") |
| Its length is the ends' distance when made (1 to 16 blocks, else "Too compressed!"/"Too stretched!", more than 24 apart "Out of range!"); a click with a spring lengthens it by 0.5, sneaking shortens it; a wrench steps both ends through small, medium and large: 40, 160 and 640 N per block of stretch, damped to seven tenths of critical for the masses joined, kept within what a 20 Hz step can carry for the masses joined | docs (the clicks and their lines), assumed (every number) | done: the sprung raft hangs 2 to 3 blocks under the ceiling while a free one falls |
| A spring end whose partner is gone for 5 s breaks off and drops | assumed | coded |
| A Swivel Bearing turning faster than 96 RPM stops turning its ship | config (`max_swivel_bearing_speed`), assumed (what "Too Fast" does) | coded |
| A Torsion Spring relays rotation from its back to its front shaft while its angle stays within its limit either way (0.3 degrees a tick per RPM), and lets go of its output at the limit while the input pushes on | docs (its ponder), config (stress impact 16), assumed (the input is read from the block behind it) | done: driven, it turns up to its limit (comparator 15) and stays; powered, it holds |
| The Torsion Spring's limit is its value panel on the sides round its axis ("Max Angle"): 1° to 360°, 90° to start | docs ("The angle limit can be configured on the value panel"), assumed (the range, the start, the sides) | done: set to 30° it is at its limit (comparator 15) while one at 90° still turns |
| When the input stops it springs back to its starting angle, driving its output as a generator (capacity 8) at up to 32 RPM; powered by redstone it holds its angle instead | docs (its ponder), config (capacity 8), assumed (the 32 RPM) | done: with the input stopped it springs back to 0; powered by redstone it doesn't, and unpowered again it does |
| A comparator reads the spring's angle as its share of the limit, 0 to 15 | docs ("Redstone Comparators can be used to read the current angle of the spring") | done: 0 still, 15 at its limit |
| A Rope Coupling clicked on a Rope Connector or Winch and then another (in the world or on ships) ties them with a rope as long as they are apart (at most 40 blocks; two winches refuse); a taut rope holds them no further apart, a slack one does nothing; shears cut it | docs (its ponders), config (`max_rope_range` 40) | done: a world winch tied to a raft's connector ("Rope tied (5.0m)") holds the raft up while a free one falls to the ground; two world connectors tie too |
| A Rope Winch is a kinetic block (stress impact 4) that reels its rope in or out, a block per turn of its shaft; a rope stretched 25 blocks past its length snaps | docs ("Rope Winches reel in and out the attached rope"), config (impact 4, `max_rope_winch_stretch_allowed` 25), assumed (the rate, the direction, the snap) | done: a winch at 64 RPM moves the roped raft 3.8 blocks in 4 s |
| A rope is drawn between its two ends, in the world or on ships (an end on a flying ship moves with the ship as it is drawn): straight when taut, hanging by its slack when not | docs (its ponders show it), assumed (the look: a placeholder strand 2 pixels thick, a parabola of its length, at most 12 blocks deep) | done: a strand from a world winch to its connector |
| A redstone signal extends a Docking Connector; two extended ones on different ships (or one in the world), facing each other within 4 blocks, pull together and turn to face each other (1000 N, clamped to 500 blocks/s² and 50 rad/s²), and within 0.5 blocks and 20° lock rigidly, the ships staying two, until either retracts | docs (its ponder), config (strength, clamps, 0.5 and 20°), assumed (redstone extends it, the 4-block reach, the lock's stiffness: the swivel's) | done: two extended connectors pull a raft to the wall's and lock as one docked pair; retracting one undocks; one alone pulls nothing |
| A powered Redstone Magnet pulls or pushes other powered magnets: north pole at its front, south at its back, unlike poles attract and like repel as the inverse square, 1000 N at a block within 8 blocks, scaled by the signal and clamped like the connector's; forces at the poles also turn attracting magnets into line | docs (its ponder), config (strength, clamps), assumed (the law, the reach, the poles) | done: unlike poles lift a raft to the world's magnet (0.75 up); like poles don't |
| A Creative Physics Staff click on a ship drags it where the player looks, as far as it was; another lets go; a sneaking click locks it in place or unlocks it; both hold at 2650 s⁻² and 125 s⁻¹ | docs (its tooltip), config (the linear stiffness and damping; the angular 10000/850 are not used apart), adapted (lock is a sneaking click, not a left click) | done: a clicked raft follows the player 6 blocks east; putting the staff away lets go; the sneaking lock is `coded` |
| A Plunger Launcher click fires a plunger, a `simulated:launched_plunger` entity (drawn as a placeholder item), from the eyes along the look at 3 blocks a tick, with no spread; it flies with a thrown item's gravity and drag (0.03 and 0.99 a tick) and sticks where it first hits a block, at that very point: a world block, or a flying ship's block as the ship is drawn (whichever its move meets first) | docs (its tooltip: "Fires a rope-attached Plunger"), data (the entity's id and its name, `entity.simulated.launched_plunger` "Launched Plunger"), assumed (the speed, no spread, a thrown item's flight) | coded (the instant ray it replaces was seen: a first plunger stuck to a raft and waited; alone it moved nothing) |
| A plunger can miss: one fired into the open falls and lands where it comes down; one farther than 64 blocks from where it was fired, or 10 s in the air, or that hits a mob is lost (nothing waits); one that meets its owner flies on | config (`maxPlungerLauncherRange` 64), assumed (lost past the range, after 10 s and on a mob; no damage) | coded |
| Two of a player's plungers connect when the second sticks: a rope as long as they are apart reels in at 2 blocks a second (never a quarter block ahead of the ends) down to a block, pulling what they stick to together as a Rope Connector's rope does; stretched 25 past its length it snaps; a sneaking click removes them all, flying ones too ("Cleared launched plungers!") | docs ("Two fired Plungers will connect and pull attached blocks together", "Removes all rope-attached Plungers"), assumed (the reel's speed and lead, the block it stops at, the snap) | coded (seen with the instant ray: a second plunger on a wall dragged the raft 9 blocks toward it; a sneaking click cleared them) |
| Stuck plungers and their ropes are saved with the level (the `simulated:plungers` level attachment) and come back after a restart, one on a ship with its ship; a ship set down or removed takes its plungers with it, and a rope whose ship isn't back within 10 s goes | assumed (that they are saved; the 10 s) | coded |
| A plunger on a world block lets go when the block is broken (air, a fluid, or anything replaceable in its place), and its rope with it | assumed | coded |
| A shot drains a worn Backtank's air (a full one is worth 100 shots), or else wears the launcher: 100 shots | docs ("No Durability will be used. Instead, Air pressure is drained"), config (`maxPlungerLauncherShots` 100), assumed (the air per shot) | coded |

| The mods' own art, from the player's jar, for every block and item the port has but the ship anchor (`tools/aeronautics_art.py`): block states, models, textures, language; Offroad's OBJ tires as they are | data (the jar's block states, checked against the port's) | done: the pack is written into an instance and turned on (1264 files, every block and item but the ship anchor); the tires show the mod's art |
| The Symmetric Sails have the mod's `axis` states (x, y, z) and a panel through the middle of the block, 4/16 thick | data (its block states and model) , assumed (the collision shape follows the panel) | done: a sail takes `axis` x, y and z; a `facing` state is refused |
| A Wheel Mount draws its tire with the mod's own model (`offroad:item/<tire>/<tire>`, its axle along the mount's axis) when the player's art pack has it, else a dark disc | data (the model's name and shape) | coded |
| Engineer's Goggles on a propeller or propeller bearing: "Thrust" (its push now, signed, worded in `pN`/`kpN`/`MpN`), "Airflow" (m/s) and, pushing up, "Can lift" (its upward push over gravity, `kpg`), then its kinetic stats | docs (the lang keys `aeronautics.propeller.*`, `aeronautics.unit.*`), assumed (1 mass unit = 1 kpg, 1 N = 1 kpN; "Can lift" from 45° of straight up) | done: a 64 RPM propeller shows 110.77 kpN, 6.4 m/s and can lift 10.12 kpg; a still one 0; a reversed one facing up no lift; then its stress |
| On a burner or vent: its gas's output ("Hot Air output: 500 m³", "Steam output"), its balloon's volume, its fill on a flying ship, and the total lift; "No suitable balloon found" when there is none | docs (`aeronautics.lifting_gas.*`), assumed (in the world the lift is what its output would fill; a burner is on by its `powered` state, at its panel's full setting) | done: a lit burner shows its output, balloon volume and lift; put out, 0; an open shell, "No suitable balloon found" |
| On levitite: "Properties:" and "Floating 10 kpg" (End Stone's 2 is not shown) | docs (`simulated.tooltip.floating`, `simulated.unit.floating`) | done: "Floating 10 kpg" |
| On a Wheel Mount: its tire's name and its Suspension Strength | docs (`offroad.scroll_option.suspension_strength`) | done: "Large Tire" and strength 10; a bare mount only the strength |
| On the sensors: an Altitude Sensor's height and air pressure, a Velocity Sensor's speed and its Away/Towards, a Gimbal Sensor's two angles, an Optical Sensor's detected block and its distance | docs (`simulated.altitude_sensor.*`, `simulated.gimbal_sensor.*`, the Display Link labels) | done: height and pressure (lower higher up), 0 m/s, 0° both ways, the block an Optical Sensor sees and how far |
| On a flying ship the goggles read the ship's block where it is now (its pose, its parts and balloons from the anchor, rewritten every two seconds); a mount's tire and a Velocity Sensor's switch aren't known there | assumed | done: an Altitude Sensor on a hovering raft reads the ship's height, not its plot's |
| Aeronautics' Aviator's Goggles show the same lines once worn (`machines/airship_goggles.rs`: `GOGGLE_ITEMS`, `airship_goggle_lines`) | docs (their tooltip) | coded |
| The three server config files, every key with the mods' default, read when a world opens and again when saved; a missing key or one that doesn't read keeps its default | config (the files the mods generate, as the Cogtopia lab captured them) | done: the files are written with their defaults; an edited `hotAirStrength` is read while the world runs and put back |
| Used from the config: the stress impacts and capacities of the port's blocks, `maxBlocksMoved` (as a lower cap on the port's 4096), `mergingGlueRange`, the set-down limits and `disallowMidAirDisassembly`, the magnets' and connectors' strengths, clamps, lock distance and angle, the swivel's stiffness and damping (also a docked pair's), the staff's linear hold, `max_rope_range`, `max_rope_winch_stretch_allowed`, `max_swivel_bearing_speed`, the propellers' thrust and airflow, `hotAirStrength`, `steamStrength`, `break_blocks_on_levitite_crystallize`, the burner's and vent's panel tops and balloon search ranges | config | coded |
| Read but not used yet: the Portable Engines', Borehead Bearing's, Plunger Launcher's and Docking Connector energy keys (not ported), `honeyGlueRange`, `maxDisassemblyTicks`, `swivel_friction`, `handleMaxForce`, the staff's angular hold, the sensors' range-panel tops (`optical_sensor_max_range`, `laser_pointer_max_range`), `max_rope_zipline_angle`, `recoil_magnitude`, `Primary Disassembly` | config | coded (the file says so) |
| `propellerBearingThrust` and `propellerBearingAirflow` scale the measured bearing law and its fade relative to their defaults (0.2, 0.05); a propeller's `<kind>PropellerThrust` multiplies 2 N per RPM; steam lifts `steamStrength / hotAirStrength` of hot air | config, assumed (what the factors multiply) | coded |
| The config's stress values replace the port's guesses: the Mounted Potato Cannon and the Propeller Bearings take 2 (were 4), the Steering Wheel gives a capacity of 16 (was 8) | config | coded |
| A Linked Typewriter (placed facing the player) keeps keys, each bound to a pair of Redstone Link frequencies; a click starts typing for a player near it (the Lectern Controller's range) and another ends it, as do walking away, a screen opening or breaking it; while typing the movement keys are taken over and each bound key held down transmits its pair at 15 from the typewriter, with the Linked Controller's keepalive and timeout; `powered` shows a player typing | docs (its tooltip: "_Toggles_ the Linked Typewriter. _Movement controls_ and any _assigned keys_ are taken over"; its lines "Now controlling %s", "Stopped controlling %s"), data (`facing`, `powered`), assumed (the range, the transmitter at the typewriter's position, `powered`, any keyboard key but Escape, at most 128 keys, the placement) | done: placed facing the player, unpowered; a click starts typing (powered), walking away ends it |
| The typewriter item right-clicked on a Redstone Link waits for a key ("Press any key to bind this frequency to the respective key") and binds the next key pressed to the link's two frequency items, on the item ("Frequency bound to %1$s"); placing it puts its keys in the block, and breaking the block puts them on the drop | docs (its tooltip: "Enables _Bind Mode_, press _any key_ to bind it to the _Link's Frequency_. (Frequencies are _saved_ when the Linked Typewriter is _broken_)"; its lines) | done: "Frequency bound to G", and G held transmits the link's frequency at 15 |
| While typing, a bound key is the typewriter's alone: E bound to a frequency transmits and doesn't open the inventory (which would end typing), and after typing E opens it again; in bind mode the key pressed only binds. Unbound keys act as usual, and Escape (never bindable) still pauses, which ends typing | docs (its tooltip: "_Movement controls_ and any _assigned keys_ are taken over while it's active"), assumed (bind mode takes its key too; only keys on a vanilla mapping are taken: another mod's own mapping on a bound key still acts) | coded (`key_mapping_pre`) |
| Right-clicking the typewriter with a Linked Controller binds the controller's six pairs to W, S, A, D, Space and Left Shift ("Controller frequencies bound") | docs (its tooltip: "Binds the _Linked Controller's_ frequencies to the typewriter"), assumed (the keys: the controller's own) | coded |
| A sneaking click with an empty hand says how many keys it has ("%1$s configured keys") and asks to confirm; a second within 3 s clears them all | docs (its lines `key_count`, `confirm_delete_all`), assumed (the 3 s) | done: "1 configured keys", then a second click clears them |
| A Portable Engine (16 dyed blocks, placed with its front to the player) is a kinetic source on its back face: while it burns fuel it turns at 16 RPM with a stress capacity of 64 per RPM; `lit` shows it burning | docs (its ponder: "generates rotational force by burning fuel"), config (`stressValues.v2.capacity.<colour>_portable_engine` 64), data (`facing`, `lit`), assumed (16 RPM, the back face, the placement) | done: cold it turns nothing; burning coal it is lit and turns its back shaft at 16 RPM; a wrench reverses it |
| It burns furnace fuels for their furnace burn time, one item at a time from its fuel slot, which hoppers and funnels fill from any side and a click with fuel in hand fills; a fuel's leftover (a lava bucket's bucket) goes to a byproduct slot hoppers empty, and a fuel waits while that slot has no room | docs ("Fuel can be inserted by automated means"; its lines "Fuel: %s", "Burn time: %s", "Byproduct: %s"; an advancement for "over 10 hours of fuel": a slot of coal blocks holds 14 hours) | done: a click with coal shows its fuel and burn time; a hopper feeds it coal; a lava bucket leaves its bucket in the byproduct slot |
| A Blaze Cake superheats it for 3200 ticks of burning, at 32 RPM (clicked in, it goes straight into the superheat when there is none, whatever the fuel slot holds; from a hopper it waits in the slot); a Creative Blaze Cake makes it burn and stay superheated for ever ("Infinite"); clicked with one in hand it turns creative or back, and the cake isn't used up | docs (its ponder: "Using a Blaze Cake, the Portable Engine can be superheated for additional power output"; its lines "Superheated (%s)", "Infinite"), assumed (the Blaze Burner's 3200 ticks, 32 RPM, what the creative cake does) | done: a cake clicked into a burning engine doubles it to 32 RPM |
| A Wrench reverses an engine; a click with an empty hand tells its fuel, burn time left (what burns now and what waits in the slot), superheat and byproduct on the action bar | docs (its ponder: "It can be configured to run in either direction"; its lines) | done: a wrench turns 16 RPM into -16 |
| An engine is dyed by crafting it with a dye (`simulated:portable_engine_dyeing`): sixteen shapeless recipes, any engine and a dye give that colour's engine | data (the recipe type, the dyed blocks) | coded; `adapted`: plain crafting recipes written by the import, which don't carry the engine's fuel over |
| The Gyroscopic Mechanism and the Engine Assembly are made by sequenced assembly from an iron sheet (5 loops of deploying a cogwheel, a shaft and a brass nugget; 8 loops of cutting and pressing), through their incomplete forms, which show the assembly's progress bar and tooltip; the Gyroscopic Propeller Bearing, Smart Propeller, Gimbal Sensor and Red Portable Engine are crafted from them | data (the mods' recipes, imported) | coded |
| Aviator's Goggles (leather and Engineer's Goggles) are worn on the head and show what Engineer's Goggles show | docs (its tooltip is the goggles'), data (its recipe) | done: worn on the head, the goggle box shows on a Creative Motor as with Engineer's Goggles |
| A Contraption Diagram (paper and a Physics Assembler) clicked on a flying ship's block tells its total mass ("Total mass: … kpg") and its centre of mass in the world; on a block of the world it says "This Diagram must be on a Simulated Contraption to be inspected..." | docs (its tooltip and lines), data (its recipe) | done: on a ship it tells the total mass; on a world block it says it must be on a Simulated Contraption |
| A ship's whole cubes of one material (friction, bounce and weight alike) collide as a few merged boxes: it weighs, turns and rests as its blocks would one by one | assumed (`perf`: the plan's "merged into fewer boxes for speed") | coded |
| The world round a moving ship is read again only where it moved to; a block placed where it was read is solid to the ship from the next tick (one taken away makes the terrain read afresh at once, and every ship woken, so a ship resting on it falls) | assumed (`perf`) | coded |
| A client doesn't draw a ship's blocks walled in on all six sides by its opaque whole cubes (`isSolidRender`), which no one can see | assumed (`perf`) | coded |

### Offroad

The third part of the bundle (`offroad:`), from its texts, block states and data, and the Cogtopia lab's measurements
of its wheels (`offroad-core`, vendored; `rules/offroad.rs`, `machines/wheel_mount.rs`, `machines/airship/wheels.rs`;
the Borehead Bearing: `rules/borehead.rs`, `machines/borehead.rs`).

| Behaviour | Evidence | Status |
|---|---|---|
| A Wheel Mount faces one of the four horizontal ways; it is a kinetic block turned through a shaft into its back, with a stress impact of 16 | data (its states), config (the 16), assumed (the back: the tire takes the front) | done (with the tire's row) |
| A tire (Small, standard, Large, Monstrous) goes on the front of an empty mount with a right-click; on another face the mount says "Must be placed on the front of a Wheel Mount!"; the mount keeps it in its `CurrentStack`; a broken mount drops it | docs (the tooltips and the line), measured (`CurrentStack`), assumed (the drop) | done: on a mount's top it says "Must be placed on the front of a Wheel Mount!" |
| A Wheel Mount weighs 2 mass units (stone's); a tire weighs nothing | measured | coded |
| A Wheel Mount's value panel, on its top, sets its Suspension Strength: 1 to 50, 10 to start | docs ("Suspension Strength"), measured (10, its `ScrollValue`), assumed (the range, the top) | coded |
| A tire is drawn at its radius (0.75, 1, 1.25 or 2 blocks) in front of its mount, as a placeholder ring of tread with one lighter piece, turning at the mount's speed; on a ship it is drawn from what the server tells of the plot, swung by its steering | measured (the radii), assumed (the look; it is drawn at the mount's front, not where the suspension holds it) | done: drawn turning on its mount (the mod's model with the art pack) |
| On a ship, a mount with a tire is a wheel: a spring of 400 × Suspension Strength N per block (4 000 at the default 10) with a damper of 0.0265 × that, cast along the ship's down axis against the world; the axle rides 1.2475, 1.4662, 1.7475 or 2.4975 blocks over the ground (tire radius 0.75, 1, 1.25, 2) | measured (`offroad-core`), assumed (the ray starts at the tire's centre, one block in front of the mount at the mount's height) | done: a raft on four tired mounts rests with their centres 1.451 above the ground (measured 1.466), and rolls to a stop when let go; driving it is `coded` |
| The springs of all the wheels on the ground are stepped implicitly together with the ship's body (one physics step a tick is too long for the measured spring pushed explicitly: a light raft rings up and flies apart); at rest they are the measured spring, so the ship sits at the measured height | assumed | adapted |
| The tyre drags the ship 0.880 per second along it and 7.624 per second across it, each wheel on the ground for an even share of the ship's mass; no Coulomb friction | measured | coded |
| A turning mount drives its tire: the ground contact is pulled to the rim's speed (RPM × 2π/60 × radius) with a grip of 7.624 per second, pushing no harder than 0.4 of the tire's share of the ship's weight; a positive speed turns it right-handed about the positive end of its axle; a still mount's tire rolls free | assumed (the grip, the 0.4, the sign) | done: four mounts at 64 RPM roll a raft 14.7 blocks along +z in 4 s, riding 1.45 above the ground |
| Redstone on a mount's top brakes its wheel: a pull of 0.4 g on its share of the ship against its motion, no more than stops it in a tick | docs ("Brakes the attached wheel, increasing friction"), assumed (the lab published no brake law; `offroad-core`'s 1 g tips a tall car onto its nose, 0.4 is the measured tyre's equivalent friction at 5 blocks/s) | coded |
| A tire's drags are no more than stop its contact in one physics step (a light or wide ship's driven tires would overshoot and shake it about the vertical); the measured car keeps the measured drags | assumed | adapted |
| Redstone from a side of a mount swings its tire toward that side, up to 0.6 rad at strength 15 (in proportion below), less at speed (60 % less at 30 blocks/s) | docs ("Steers the wheel toward the side the signal is from"), assumed (`offroad-core`'s angle and fade, the proportion) | coded |
| Off a ship a Wheel Mount is only a kinetic block | assumed | coded |
| A Borehead Bearing takes the block in front of it and what sticks to it when its shaft turns or an empty hand clicks it, as a Mechanical Bearing does; it refuses a structure with no inventory ("Attached structure does not include any inventory blocks.") or no Rock Cutting Wheel ("...A minimum of one is required."), told on the action bar and the goggles | docs (its ponder and lines) | done: its structure turns with a 64 RPM shaft and is set down again when the motor goes; without storage or without a wheel it is refused with the mod's lines |
| Rock Cutting Wheels stick to every block next to them and to each other without Super Glue (on any moving structure, as slime does) | docs ("automatically attach to blocks and each other") | coded |
| Its shaft goes through it across its facing (`axis_along_first`), placed and wrenched like Create's Deployer; the structure turns at a quarter of the input, the other way round | docs ("reverses the direction", "0.25x"), config (`rotation_divisor` 4), data (its states), assumed (the shaft's sides) | coded |
| Its stress impact is 8 per Rock Cutting Wheel on its structure (8 with none) | config (8), assumed (per wheel: its stress tooltip is headed "Rock Cutting Wheels") | coded |
| Each tick it turns, every wheel cuts the blocks within 1.5 blocks of its centre (centre to centre) in front of the bearing's face, sharing the cut out among all of them: a block of hardness `h` takes `10 h n / s` ticks with `n` blocks in reach and `s = RPM / 100` of the input (stone at 64 RPM: 24 ticks alone); ores cut twice and ancient debris four times as fast; air, liquids, unbreakable blocks, `create:non_breakable` and shapeless blocks aren't cut | docs ("break blocks in a range around themselves", "the more blocks ... the slower", "mining speed depends on the Rotational Input"), config (radius 1.5), data (`offroad:borehead_effective` = `#c:ores`, `borehead_super_effective` = ancient debris), assumed (the reach, the in-front rule, the drill's rate, the sharing, the factors 2 and 4) | done: a wheel cuts the three stones on its circle and spares one 3 blocks out; a full storage stops it |
| While anything is in reach the head stands still; it turns again 10 ticks after the last block went | config (`stalling_enabled`, `stall_recovery_ticks` 10), assumed (what stalling does) | coded |
| The drops go into the structure's chests, barrels and vaults; what doesn't fit is thrown out where the block was. With no empty slot left it cuts nothing and says "This contraption is unable to excavate." | docs ("drops are collected into the drill Storage", "When the drill Storage is full..."), assumed ("full" is no empty slot; the spill) | coded |
| Hoppers and funnels take the structure's items out of the bearing | docs ("items can be extracted directly from the Borehead Bearing") | done: a hopper under the bearing takes 3 cobblestone out |
| On a flying ship the bearing (in its plot) cuts the world where its wheels really are, turned with the ship | assumed (needed to tunnel with a ship) | coded |
| The Rock Cutting Wheel weighs 4 mass units | data (`#sable:super_heavy`) | coded |

### Ponder

The mods' 54 Ponder scenes, in the port's Ponder library beside Create's (`rules/ponder_airship/` holds the
storyboards and their tests, `mod/src/ponder/airship.rs` the glue). Each storyboard is the port's: what happens when
was written from the scene's texts and what its structure file holds, never from the mods' code. The structures and
the texts are read at run time from the player's resource pack (`tools/aeronautics_art.py`, above); none of either is
in the repository or the package. `/createdebug ponder` tells how many were listed and whether the last one opened
found its structure.

| Behaviour | Evidence | Status |
|---|---|---|
| The library lists a scene for every header in the mods' language files (35 of Simulated's, 16 of Aeronautics', 3 of Offroad's) after Create's, under its own title, when the player's pack is on; without it none is listed | docs (the language keys `<ns>.ponder.<scene>.header`) | done: 54 airship scenes listed with the art pack on |
| A scene plays its captions (`.text_1` onwards, each once, in order, worded from the pack) over the blocks of its structure (`assets/<ns>/ponder/<path>.nbt`, from the pack), revealing, moving and turning them as its storyboard says; a block the port doesn't have is drawn as a gray block | docs (the texts), data (the structures' blocks) | done (with the next row's scenes) |
| Holding W over an item with a scene opens it ("Hold [W] to Ponder"): levitite and its blend, the Hot Air Burner, envelopes, the Steam Vent, propeller bearings and propellers, the Mounted Potato Cannon, the Physics Assembler, Honey Glue, the Docking Connector, ropes, the Swivel Bearing, Symmetric Sails, the sensors, the redstone parts, the Analog Transmission, the Directional Gearshift, the Torsion Spring, the Auger Shaft, the Steering Wheel and Throttle Lever; and the Nozzle, the Portable Engine, Offroad's Borehead Bearing and Rock Cutting Wheel, which aren't ported | docs (which block each scene's texts are about) | done: levitite, levitite blend, Propeller Bearing, Hot Air Burner, Physics Assembler, Swivel Bearing and Altitude Sensor each open their scene and its structure loads (51 blocks for the Altitude Sensor's); a Wheel Mount opens none |
| The mods' five tags are in the index: Breaks When Crystallizing (clay, mud, packed mud, coarse dirt), Navigation Items (the Redstone Magnet, compass, recovery compass), Physics Behavior, Physics Sensor Blocks and Thrust Producing Blocks | docs (the tags' names and descriptions), data (`#aeronautics:levitite_breakable`, `#simulated:rotate_with_nav_arrow`), assumed (which blocks the last three hold, from their descriptions; their icons) | coded |
| The timing, camera, outlines and motions of every scene, and the speeds and angles they show (a rotor at 18° a tick, tilts of 12 to 20°, the moves of ships across their plates, the drives' RPM where the structure saves none) | assumed | coded |
| Scenes that show flight (levitite, propellers, gyroscopic bearings, air pressure, nozzle, sails, the assembler's contraptions, swivels, ropes, docking, magnets, sensors on the move, the Borehead Bearing) move their contraption a few blocks as a set motion over its plate; hot air and steam fill a balloon as outlines; ropes and lasers are lines; Nixie Tubes show no number. Each scene says why in its `adapted` note (`rules/ponder_airship/`) | assumed | adapted |

## Performance

Measured without the game by `mod/src/machines/airship/bench.rs` (`cargo test --release --lib -- --ignored --nocapture
airship_bench` in the package's check copy): a filled plank hull with a 7 × 7 × 7 envelope balloon over a lit burner,
four turning propellers, a Propeller Bearing with sails and four levitite, resting on a stone floor. Milliseconds, the
median of several runs, before → after this stage's changes:

| Blocks | Colliders | Body (assembly, rebuild) | Forces a tick | Physics step | Terrain read (fresh / moved a block) | Blocks drawn a frame |
|---|---|---|---|---|---|---|
| 2 258 | 2 258 → 19 | 3.96 → 0.47 | 0.28 → 0.08 | 2.75 → 0.29 | 5.53 → 1.83 / 1.43 → 0.18 | 2 258 → 1 000 |
| 5 143 | 5 143 → 19 | 10.9 → 0.98 | 0.63 → 0.20 | 5.52 → 0.51 | 7.09 → 2.83 / 1.76 → 0.29 | 5 143 → 1 720 |
| 10 394 | 10 394 → 19 | 17.4 → 2.01 | 1.31 → 0.41 | 11.4 → 0.84 | 12.6 → 4.38 / 3.89 → 0.40 | 10 394 → 2 746 |

(A ship holds at most 4 096 blocks in the game; the larger ones are for the trend. The test world answers block reads
at once, so the game's terrain reads cost more than these.) What changed:

- **Merged colliders:** a ship's whole cubes of one material are merged into boxes by a greedy sweep
  (`rules::merge_cubes`): the same mass, centre of mass and inertia (tested to 10⁻⁴), and a ship rests where one built
  a collider a block rests (tested). Other shapes keep a collider a box. Each state's shape and physics are worked out
  once per body.
- **The tick's forces** read a tally of the ship's blocks (levitite and their middle, airtight blocks, each
  propeller's block, reversal and sails), counted when its blocks change, instead of walking every block each tick.
- **Terrain:** a moved box reads only the cells it hadn't read since the terrain was last cleared (the colliders of
  the rest are still there), each block name judged once; the `block_changed` hook notes world blocks placed while
  ships fly, so a new block under a ship is not missed.
- **The plot read** every two seconds stops early when nothing in the plot changed (its balloons and parts are not
  worked out again).
- **Drawing:** blocks no one can see aren't drawn (worked out once per structure). Each frame still compares the
  anchor's structure data with the one parsed (`engine::parsed`), 0.06 ms at 2 000 blocks.

## Differences from the original

- **Using a block on a flying ship** is made where its real block is, in the ship's plot, by a stand-in player (a
  connectionless fake) on the player's behalf, and a menu it opens is opened for the player. What still differs: a
  block with a menu but no block entity (a crafting table, an anvil, a stonecutter, a loom, a grindstone, a
  cartography, smithing or enchanting table) opens nothing on a flying ship, and a sign's editor doesn't open (a dye
  or glow ink on a sign works); the use's sounds and particles are made in the plot, where nobody hears or sees them;
  the stand-in's statistics and advancements are its own, not the player's; an adventure player uses a ship's blocks
  with an empty hand. A ship too wide for a plot (no live plot) keeps the older behaviour: a chest opens a view of its
  carried slots, and other blocks take the click and do nothing.
- **Placing and breaking on a flying ship:** a block is placed by the stand-in as vanilla places it, facing and all;
  only a click the game refuses falls back to this port's own placement (the default state, block items only).
  Breaking is this port's and ignores the tool: a survival player breaks a block in two left clicks a unit of its
  hardness.
- **A Propeller Bearing's sails turn as drawn only:** on a ship they are drawn turning, but they collide and weigh where
  they were assembled; in the world a bearing doesn't turn them. Symmetric Sails don't yet give the drag they give in
  flight.
- **Merging** is a real merge: the smaller ship's blocks move into the larger one's plot at once, and no Merging Glue
  block stays between them. A ship joined to another by a swivel isn't let go of when merged.
- **The Swivel Bearing** doesn't pass a shaft's rotation through to its ship, and isn't disassembled by itself: a Physics Assembler on its ship sets that ship down. Its ship is a ship like any other
  (it has its own anchor and plot).
- **Ropes** are drawn as placeholder strands, and there is no sliding down them with a wrench. **Docking Connectors**
  don't pass items, fluids or energy, and comparators don't read them.
- **Value panels** are Create's value boxes, placed where this port chose (each row says where). The Altitude Sensor's
  and the Modulating Linked Receiver's, which the original sets in a screen, are value panels here. On a flying ship
  only number and option panels are reachable: a filter slot on a ship's block (a Smart Chute's, a Brass Funnel's)
  isn't, and its item isn't drawn there.
- **The Creative Physics Staff** locks with a sneaking click instead of a left click, and doesn't turn the ship (Tab)
  or change the distance (scroll). **The Plunger Launcher**'s plunger is a thrown type of
  this port's (a copy of the snowball, drawn as a placeholder item), so it flies as a thrown item does. A ship's real
  blocks are in its plot, so a plunger meets a flying ship by a ray along each tick's move against the ship as it is
  drawn. A stuck plunger and its rope aren't drawn (the entity goes when it sticks); a plunger doesn't hurt or stick to
  mobs (one that hits a mob is lost); one still in the air when the game stops is dropped after the restart.
- **Collision:** the world under a ship is whole cubes for the physics (the ship's own blocks have their real shapes);
  their friction is the data's. Fragile blocks break only on the ship, and when it crashes (the original's trigger isn't
  known). A block's inertia override (Create's Flywheel) isn't used: a ship's inertia comes from its blocks' shapes.
- **Water:** the push and the drag are this port's model (nothing published measures the original's); a block's
  submersion is read at its centre, so a turned ship is approximate; the surface is the fluid's own height in its
  block (flowing water stands lower), and lava doesn't buoy (`assumed`). The
  mods' block tooltip of physical properties ("Properties:", the weight class, "Slippery", "Fragile") isn't shown.
- **Placement:** the assembler always stands on the floor facing north, and a propeller points up until set by a
  command or wrench (when set with a command; placed by a player they face as vanilla's placement says).
- **Offroad:** the Borehead Bearing's structure isn't solid to players and its wheels don't turn on their own (they
  are drawn as their placeholder block); its storage is reached through a one-slot window in the bearing. A tire
  is drawn as a placeholder ring (the mod's model with the player's art pack) and has
  no collision of its own (the ship's blocks still collide); a wheel has no spin of its own: a driven tire pulls the
  ship toward its rim's speed instead; there is no way yet to take a tire off but breaking the mount.
- **The Linked Typewriter** takes its bound keys from the game while a player types (`key_mapping_pre`), but only
  presses the game reads through a vanilla mapping: another mod's own key mapping on a bound key still acts, and a key
  pressed through the control socket isn't taken (the pinned client asks the hook on the window's keys only). Its
  manual Configuration Interface isn't ported: a sneaking click tells the key count and a second clears them.
- **Auger Shafts** give their stack to hoppers, funnels and chutes from any face of a middle shaft; which faces the
  original allows there isn't known.
- **Only these blocks so far:** Physics Assembler, Hot Air Burner, the 16 envelopes, the Wooden and Andesite
  Propellers, the Smart Propeller, the Propeller Bearing and its Gyroscopic sibling, Levitite, Pearlescent Levitite and Levitite Blend (with End Stone Powder), the Steam Vent, the 16 Symmetric Sails, the 16 Envelope Encased Shafts, the Steering Wheel, the Throttle Lever, the Mounted Potato Cannon; Simulated's redstone parts (the Redstone Accumulator and Inductor, the Directional Gearshift, the Analog Transmission, the Directional and Modulating Linked Receivers), its sensors (Altitude, Velocity, Gimbal, Optical and Laser Sensors, and the Laser Pointer), its joints (the Swivel Bearing, the Spring, the Torsion Spring, the Rope Connector, Rope Winch and Rope Coupling, the Docking Connector, the Redstone Magnet, the Creative Physics Staff, and Merging Glue as a slime ball), the Auger Shaft and Cogwheel, the Navigation Table, the 16 Nameplates and the 18 Handles; Offroad's Wheel Mount and four tires, the Borehead Bearing and the Rock Cutting Wheel; the Plunger Launcher; Simulated's 16 Portable Engines, Gyroscopic Mechanism and Engine Assembly, Contraption Diagram and Linked Typewriter, and Aeronautics' Aviator's Goggles; with the mods' recipes for them (all 155 of the mods' recipes and 7 tags imported).
- **Storage plots** sit near the world border (x from 29 000 000), one 256-block square per ship. Near the top or bottom
  of the world, the anchor that draws a ship stays at the limit.
- **The numbers marked `assumed`** in the table are this port's, not the original's.

## Plan

1. **Live ships** (in place; placing, breaking and using a block on a flying ship are coded, menus too; a block
   with a menu but no block entity, such as a crafting table, and a sign's editor are what's left).
2. **Data and environment.** Done: recipes and tags, drag, burner redstone, real collision shapes for a ship's blocks,
   physics block properties and floating materials as data (mass, volume, friction, restitution, fragile, levitite
   and end stone), water buoyancy and drag, the burner's and the vent's value panels, and the value panels of
   Simulated's and Offroad's blocks, also on a flying ship (coded). Still to do: the physical properties tooltip.
3. **Flight content:**
   - the Propeller Bearing with Simulated's symmetric sails, the Smart and Gyroscopic propellers;
   - the Steering Wheel and Throttle Lever;
   - Merging Glue, and joining ships (coded: a slime ball merges two ships).
4. **Simulated's mechanisms:**
   - done: the Auger Shaft and Cogwheel, the Navigation Table, Nameplates and Handles (their rows above say what is
     still missing);
   - joints, springs, the Torsion Spring, ropes, docking and magnets (coded);
   - the Portable Engines (coded, without display sources); the redstone parts are in, the Linked Typewriter without its
     screen; the sensors are in with their value panels, without their filters;
   - the Physics Staff and the Plunger Launcher (coded; the launcher's plunger is a thrown entity type of this port's).
5. **Offroad:** wheels, suspension and its panel, tyres (drawn), brakes and steering, the Borehead Bearing and the Rock Cutting Wheel, also
   on a ship (coded).
6. **Polish:** done: art and text from the player's jar (every block and item, checked), goggle readouts (Create's
   goggles and the Aviator's Goggles' entry point), the mods' config files, and drafts of the Horizon API requests
   (`docs/horizon-api-requests.md`). Done too: the 54 Ponder scenes, as the port's storyboards
   (coded). Done too: performance (merged colliders, a tally of the tick's forces, terrain read where a ship moved,
   unseen blocks not drawn; [Performance](#performance), coded). Multiplayer: seen on a dedicated server with one player;
   two players on one ship are untested (one signed-in account).
