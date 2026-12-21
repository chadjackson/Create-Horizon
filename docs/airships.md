# Airships: Create Simulated and Create Aeronautics

The first stage of porting [Create Aeronautics](https://modrinth.com/mod/create-aeronautics) 1.3.3 (its three parts:
Simulated, Aeronautics and Offroad) to this port. It's a ship that is one physics body: build it, glue it, assemble it,
lift it with hot air, push it with a propeller, ride it, and set it down again. The rest of the mod, and how it will be
done, is in [Plan](#plan) below.

- **Code:** `mod/src/machines/airship/` (the glue to the game; `plot.rs` keeps live ships' blocks) and
  `mod/src/kinetics/src/rules/airship.rs` and `airship_plot.rs` (the rules, tested without the game).
- **Content:** `tools/content_airship.py` writes the blocks into `content/` in their own namespaces, `simulated:` and
  `aeronautics:`, with the mods' own ids and block states. `tools/content_aeronautics_data.py` imports the mods' MIT
  recipes and tags from the player's jar, keeping only those whose every item, tag and recipe type the port has.
- **Physics:** [Rapier](https://rapier.rs) 0.36, through `sable-core` from the
  [Cogtopia port](https://github.com/a11q1/cogtopia-horizon) (MIT), vendored under `mod/src/vendor/`. Sable's own
  code (PolyForm Shield) isn't used. Credits and licences are in `mod/NOTICE.md`.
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
- **Physics Assembler:** right-click any one on the ship to set the ship down as blocks. That only works when it is
  slow, level and on or near the ground.

**Lift:** a burner fills the balloon above it. The balloon is the space enclosed by Hot Air Envelopes or wool, with the
burner in its floor. The ship rises until lift and weight balance.

**The real art:** with your own copy of `create-aeronautics-bundled-1.21.1-1.3.3.jar`, run this:

```sh
python tools/aeronautics_art.py <the jar> <instance folder>
```

It writes a resource pack of the mods' own models, textures and text into that instance, and turns it on.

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
| Block masses: stone 2, planks 0.5, envelope and wool 0.25, burner 4, iron block 4, slab 1, redstone block 0.5 | measured | done |
| Masses of blocks the lab didn't weigh: planks, logs and glass 0.5; carpet and sails 0.25; metal 4; anything else 1 | assumed | adapted |
| Gravity 10.951 blocks/s², damping 0.08962 per second | measured | coded |
| A redstone-powered burner fills the balloon above it, from the top down | docs | adapted: on a ship the burner is switched by a click, and redstone is read only when the ship is assembled |
| The balloon is the space enclosed by airtight blocks (`#aeronautics:envelope` and wool); other blocks inside take room | docs, data (tag) | coded |
| Burners side by side in the floor share one balloon | assumed | coded |
| Lift is capped by the balloon's size and scaled by redstone power | docs | coded |
| Lift: 1.5 (`hotAirStrength`) × gravity newtons per cell of hot air, falling with height (pressure scale height 128 blocks), none above the build height | config (1.5), docs (weakens with altitude), assumed (the formula, the 128) | done: a 6 × 6 × 6 balloon climbs from y 97 and settles near y 139 |
| The balloon fills and empties at 1.5 % of the gap each tick (about 8 s to 90 %) | assumed | done |
| Envelopes and wool drag the ship through the air: quadratic in speed, so that the measured shell falls at 8 blocks/s | measured (the terminal speed), assumed (quadratic, shared by the airtight blocks) | done: the climb settles instead of bobbing |
| A player standing on or in a moving ship is carried with it | docs ("remain completely interactable") | done |
| A propeller pushes along its facing; reversing its spin, or a wrench, reverses the thrust; thrust fades as the ship flies into its own airflow | docs | done for the push and its direction (128 RPM: 3.5 blocks along its axis in 5 s); the wrench and the fade are coded |
| Propeller thrust: 2 N per RPM; airflow 0.1 block/s per RPM (`woodenPropellerAirflow`) | config (the 0.1), assumed (the 2 N, the meaning of airflow) | coded |
| A propeller is a kinetic block: it turns with the Create network on its shaft, also on a flying ship, and takes a stress impact of 4 | config (the impact) | done: a creative motor in the plot turns it at 128 RPM through a clutch |
| A ship's blocks keep existing and working while it flies: they live in a storage plot near the world border, kept loaded, where machines, redstone and burners run as usual | docs ("remain completely interactable") | done: the plot goes live with all 160 blocks |
| Clicking a burner, lever, door or other block on a flying ship uses the real block in the plot | docs | done for the burner and a lever (the lever closes a clutch in the plot) |
| A burner on a flying ship follows its redstone and its own state; a propeller follows its live speed | docs | done for the propeller (0 → 128 RPM as its clutch closes, back to 0 as it opens) |
| A change in the plot rebuilds the drawn ship and its physics body; a ship that comes apart becomes several ships | docs ("Disconnected sections … will split off") | done for a change (a lever set in the plot stops the flying ship's propeller); splitting is coded |
| The chunks under a flying ship stay loaded | assumed (needed to play) | coded |
| A Propeller Bearing pushes its ship along its facing with the sails attached in front: thrust `3.409 · ω^1.0598 · sails^0.6745` N (ω in rad/s), reversed by its spin or a wrench, nothing with fewer than 2 sails | measured (the law, at rest), docs (the 2 sails, the reversing), assumed (on a ship, sails count when joined to the block in front through sails; the airflow fade is the propellers') | done: eight sails at 256 RPM lift a plank raft 5.6 blocks; one sail pushes nothing |
| Create's sails, sail frames and Simulated's Symmetric Sails count as a bearing's sails | data (`#create:windmill_sails`) | done for Create's sails |
| A Gyroscopic Propeller Bearing pushes by the bearing's law but holds its push upright (straight down when it faces down), turning it back by up to 45°; a redstone signal sets it along its facing | docs (its ponder), assumed (the 45°) | done for holding it upright: eight sails at 256 RPM lift a raft 53 blocks, tilting at most 13° where a plain bearing's raft turns over; the redstone signal is coded |
| Levitite and Pearlescent Levitite hold a ship up, each block 10 mass units of it, never more than its weight (a ship can't climb on levitite alone), and resist motion: strongly when slow, much less from 3 blocks a second | docs (its ponder), data (`floating_materials/levitite`: lift 10, transition 3, frictions 2/0.1 up and down, 1.5/0.05 sideways), assumed (the units) | done: four blocks hold a stone raft between y 109.4 and 110.1 in mid-air for 10 s without lifting it; one block lets it down |
| A Steam Vent fills the balloon above it like a burner, opened and scaled by its redstone level, its full output the boiler's engine efficiency times the burner's; it counts as one engine on its boiler, so vents and engines share the heat | docs (its ponder), assumed (its boiler is the tank right below it; its full output is the burner's, as its value panel isn't ported) | coded |
| A Steering Wheel turns its shaft a step at a time (45° a click, the other way when sneaking) within 90° either way; a comparator reads its share of that, 0 to 15 | docs (its ponder), assumed (the 90°: its value panel isn't ported) | done: a comparator reads 8 at 45° and 15 at 90°, a click past 90° is refused, a sneak-click turns it back; `adapted`: clicked a step at a time where the original is grabbed and turned with the mouse |
| An Envelope Encased Shaft is a shaft through an envelope: it turns as a shaft and is airtight, a balloon's wall | docs (its name), data (`#aeronautics:envelope` in the mod's tags) | coded |
| Honey Glue glues a box as Super Glue does, but only a Physics Assembler takes it: Create's moving structures ignore it, while a ship takes both glues; it leaves the level with the ship and comes back at set-down | docs (its ponder) | done: a raft glued with Honey Glue alone becomes a ship and falls; `assumed`: one in a stack with 99 uses, as Super Glue; its recipe (honey poured on Super Glue) waits for fluids |
| A Mounted Potato Cannon takes the Potato Cannon's ammunition into one slot (hoppers and funnels fill it, as does a click with ammunition); rotation charges it; a redstone signal fires it out of its barrel once charged, again and again while it stays; a block in front stops it | docs (its ponder), assumed (full charge after one turn of its shaft; stress impact 4; the blocked front) | done: a click loads 16 potatoes, a redstone block fires four in three seconds at 64 RPM, and without it the cannon stops |
| An Altitude Sensor gives a signal that rises with its height: 0 at y -64, 15 at y 320 (about 26 blocks a level), on every side, and strongly into the block it's put on; a comparator reads it too | docs (its ponder: "outputs a redstone signal based on its elevation", "travelling upwards increases the signal"), assumed (the range: its UI, which sets the range and can make it fall with height, isn't ported; the comparator) | coded |
| A Wrench on an Altitude Sensor turns its dial (`dial` linear or radial) and tells its height and air pressure on the action bar; the pressure is the one that weakens lift, 100 % at sea level and below, 0 % from the build height | docs (its ponder: goggles show "air pressure and exact altitude", "A Wrench can also be used to see more precise changes"), data (`dial`), assumed (the pressure curve, shown on the action bar for the goggles) | coded; `adapted`: the goggle readout is on the action bar |
| A Velocity Sensor measures its speed along its facing axis only, 1 level per block a second (15 at 15 blocks/s); its signal comes out of the face away from its motion (`powered` 1: its front, 2: its back, 0: still); a Wrench switches it to the face towards its motion | docs (its ponder), data (`powered` 0/1/2), assumed (15 blocks/s: its value box isn't ported; the wrench for its "Towards"/"Away" selection) | coded |
| A Gimbal Sensor gives a signal out of its downhill sides, each horizontal axis on its own: full at a 45° tilt; level gives nothing | docs (its ponder: "emitted downhill", "Each axis operates independently"), assumed (45°: its value boxes, which set the angle and invert it, aren't ported; `axis` only orients the block) | coded |
| An Optical Sensor casts its beam up to 16 blocks where it looks (`target`: up for ceiling, down for floor, along its facing for wall) and gives 15 for a block against it, falling evenly to 1 at 16 blocks, 0 for none; `powered` shows a hit | docs (its ponder: "signal strength is relative to its detected block's distance"), data (`target`, `powered`), assumed (16 blocks, the scale, what `target` means, any block with a collision shape stops the beam; its filter isn't ported) | coded |
| A Laser Pointer shines along its facing, up to 32 blocks, while it has a redstone signal, its laser's power the signal's level; a Wrench inverts it (15 less the level, so it shines unpowered); blocks stop the laser | docs (its ponder), data (`inverted`, `powered`), assumed (32 blocks; the power is its input level; the laser isn't drawn) | coded |
| A Laser Sensor gives the power of the strongest laser that reaches it, from any side, while it reaches it | docs (its ponder: "emit a signal dependent on the laser power"), assumed (any side; the strongest; colour filters aren't ported) | coded |
| The sensors are placed: the Altitude Sensor like a lever; the Velocity Sensor and Laser Pointer pointing away from the face clicked; the Optical and Laser Sensors looking away from it; the Gimbal Sensor along the player's look | data (their states), assumed (the rules) | coded |
| On a flying ship a sensor reads its ship's real pose, not its plot's: its altitude, its speed (the ship's velocity at that block, turning included), its tilt; its beams are cast both in the plot (the ship's own blocks) and in the world from where it really is, turned with the ship, and the nearer hit counts. Off a ship it is a still, level block | docs ("remain completely interactable"), assumed (how) | coded; `adapted`: a laser from the world doesn't reach a sensor on a flying ship |
| A Throttle Lever gives an analog signal of 0 to 15 like Create's Analog Lever; a wrench inverts it (15 less the level) | docs | done: five clicks give 5, a wrench makes it 10, a sneak-click then 11; `adapted`: set by clicks (click raises, sneak-click lowers) where the original is dragged |
| A Smart Propeller pushes across its pivot axis, as near straight up as it can, driven through a shaft along that axis; a wrench reverses it | docs (its tooltip), assumed (the shaft, and the wooden propeller's thrust) | coded |
| Each block collides with its own shape (slabs, carpets, levers), and weighs its mass whatever the shape; shapes thinner than 1/16 block are thickened, and a block with no shape holds its mass in a tiny core | assumed | coded |
| Setting down: refused when faster than 5 blocks/s, turning faster than π/2 rad/s, tilted more than 4°, out of the world, or not near the ground | config (the limits), assumed ("near": ground within a block or two under the lowest blocks) | coded |
| A ship that is set down returns to blocks, squared to the nearest quarter turn, with its glue | docs, assumed (the tolerance is on the tilt only; a turn about the vertical is squared) | done: 151 envelopes back in the world after landing |
| A ship is saved with the world and comes back after a restart | assumed (needed to play) | coded |

## Differences from the original

- **Placing and breaking blocks on a flying ship** doesn't work yet: Horizon has no call to use a block, or open its
  menu, at a far position on a player's behalf. Clicks that only change a block's state (burners, levers, doors, a
  wrench on a propeller) do work. Burners have no value panel yet.
- **A Propeller Bearing doesn't turn its sails:** they stay where they are on the ship, drawn still, while it pushes.
  Symmetric Sails don't yet give the drag they give in flight.
- **No merging.** Two ships can't be joined with a slime ball yet. Splitting is coded.
- **Collision:** the world under a ship is whole cubes for the physics (the ship's own blocks have their real shapes),
  and no block is slippery or fragile.
- **Placement:** blocks are placed in their default state. The assembler always stands on the floor facing north, and
  a propeller points up until set by a command or wrench.
- **Only these blocks so far:** Physics Assembler, Hot Air Burner, the 16 envelopes, the Wooden and Andesite
  Propellers, the Smart Propeller, the Propeller Bearing and its Gyroscopic sibling, Levitite and Pearlescent Levitite, the Steam Vent, the 16 Symmetric Sails, the 16 Envelope Encased Shafts, the Steering Wheel, the Throttle Lever, the Mounted Potato Cannon, and Simulated's Altitude, Velocity, Gimbal, Optical and Laser Sensors and Laser Pointer, with the mods' recipes for them (65 recipes and 5 tags imported; the rest wait for their blocks: the Gimbal Sensor's needs the Gyroscopic Mechanism).
- **Storage plots** sit near the world border (x from 29 000 000), one 256-block square per ship. Near the top or bottom
  of the world, the anchor that draws a ship stays at the limit.
- **The numbers marked `assumed`** in the table are this port's, not the original's.

## Plan

1. **Live ships** (in place, except placing and breaking blocks on a flying ship, which waits for a Horizon API).
2. **Data and environment.** Done: recipes and tags, drag, burner redstone, real collision shapes for a ship's blocks.
   Still to do: physics block properties and floating materials as data, water buoyancy, the burner's value panel.
3. **Flight content:**
   - the Propeller Bearing with Simulated's symmetric sails, the Smart and Gyroscopic propellers;
   - the Steering Wheel and Throttle Lever;
   - Levitite Blend (the fluid that crystallises);
   - Merging Glue, and joining ships.
4. **Simulated's mechanisms:**
   - joints, springs, ropes, docking and magnets;
   - the redstone parts and the Portable Engines (the sensors are in, without their value panels, UIs and filters);
   - the Physics Staff and Plunger Launcher.
5. **Offroad:** wheels, suspension, tyres and steering.
6. **Polish:** art and text from the player's jar, ponder scenes, goggle readouts, config, multiplayer, performance,
   and the Horizon API requests the work turns up.
