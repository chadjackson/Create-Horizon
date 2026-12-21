# Airships: Create Simulated and Create Aeronautics

The first stage of porting [Create Aeronautics](https://modrinth.com/mod/create-aeronautics) 1.3.3 (its three parts:
Simulated, Aeronautics and Offroad) to this port. It's a ship that is one physics body: build it, glue it, assemble it,
lift it with hot air, push it with a propeller, ride it, and set it down again. The rest of the mod, and how it will be
done, is in [Plan](#plan) below.

- **Code:** `mod/src/machines/airship/` (the glue to the game; `plot.rs` keeps live ships' blocks) and
  `mod/src/kinetics/src/rules/airship.rs` and `airship_plot.rs` (the rules, tested without the game).
- **Physics data:** `tools/airship_physics_data.py` writes `rules/airship_physics_data.rs`, every block's mass,
  volume, friction, restitution, "fragile" and floating material, from Simulated's and Aeronautics' own
  `physics_block_properties` and `floating_materials` (the player's jar, MIT) and Sable's rules and tags as the Cogtopia
  port's Java oracle captured them (`tests/java-oracles/sable_block_properties.json`, MIT). `rules/airship_physics.rs`
  reads it, and holds the water rules; `machines/airship/water.rs` and `fragile.rs` are their glue.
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
| Levitite and Pearlescent Levitite hold a ship up, each block 10 mass units of it, never more than its weight (a ship can't climb on levitite alone), and resist motion: strongly when slow, much less from 3 blocks a second | docs (its ponder; the mod shows lift and mass in the same unit, "kpg"), data (`floating_materials/levitite`, read from the data table: lift 10, transition 3, frictions 2/0.1 up and down, 1.5/0.05 sideways), assumed (the resistance as a deceleration in the share of the weight held) | done: four blocks hold a stone raft between y 109.4 and 110.1 in mid-air for 10 s without lifting it; one block lets it down |
| End stone blocks (`#sable:end_stones`, the End Stone Brick slab at half) float a ship as levitite does, 2 mass units a block, resisting motion less | data (`sable:end_stone`: lift 2, transition 2, frictions 0.4/0.02 and 0.3/0.01) | coded |
| In water a ship's blocks float: each block under water is pushed up by the water it displaces (its volume from the data, water weighing 1 a block), at its own centre, so planks (0.5), wool and envelopes float and stone (2) sinks; the water brakes each block, quadratic in its speed with a little linear drag, so a ship settles at the surface and sinks slowly | data (the volumes), assumed (the water's weight, the Cogtopia core's float drag coefficient of 1, the linear drag of 0.5, a block's submersion by its centre's height, the source surface at 8/9 of its block) | coded |
| A Hot Air Burner's value panel (on its four sides) sets the most hot air it gives, 0 to 500, scaled by its redstone; a lower setting lifts less, so the ship settles lower | docs ("The input panel can be used to select the maximum Hot Air output"), config (`hot_air_burner_max` 500), assumed (the sides; the top to start) | coded |
| A Steam Vent fills the balloon above it like a burner, opened and scaled by its redstone level; its value panel sets its full output, 0 to 5000 steam, times the boiler's engine efficiency; it counts as one engine on its boiler, so vents and engines share the heat | docs (its ponder), config (`steam_vent_hot_air_amount` 5000; steam lifts as hot air, `steamStrength` 1.5), assumed (its boiler is the tank right below it; the panel's sides and starting value) | coded |
| A Steering Wheel turns its shaft a step at a time (45° a click, the other way when sneaking) within 90° either way; a comparator reads its share of that, 0 to 15 | docs (its ponder), assumed (the 90°: its value panel isn't ported) | done: a comparator reads 8 at 45° and 15 at 90°, a click past 90° is refused, a sneak-click turns it back; `adapted`: clicked a step at a time where the original is grabbed and turned with the mouse |
| An Envelope Encased Shaft is a shaft through an envelope: it turns as a shaft and is airtight, a balloon's wall | docs (its name), data (`#aeronautics:envelope` in the mod's tags) | coded |
| Honey Glue glues a box as Super Glue does, but only a Physics Assembler takes it: Create's moving structures ignore it, while a ship takes both glues; it leaves the level with the ship and comes back at set-down | docs (its ponder) | done: a raft glued with Honey Glue alone becomes a ship and falls; `assumed`: one in a stack with 99 uses, as Super Glue; its recipe (honey poured on Super Glue) waits for fluids |
| A Mounted Potato Cannon takes the Potato Cannon's ammunition into one slot (hoppers and funnels fill it, as does a click with ammunition); rotation charges it; a redstone signal fires it out of its barrel once charged, again and again while it stays; a block in front stops it | docs (its ponder), assumed (full charge after one turn of its shaft; stress impact 4; the blocked front) | done: a click loads 16 potatoes, a redstone block fires four in three seconds at 64 RPM, and without it the cannon stops |
| A Throttle Lever gives an analog signal of 0 to 15 like Create's Analog Lever; a wrench inverts it (15 less the level) | docs | done: five clicks give 5, a wrench makes it 10, a sneak-click then 11; `adapted`: set by clicks (click raises, sneak-click lowers) where the original is dragged |
| A Smart Propeller pushes across its pivot axis, as near straight up as it can, driven through a shaft along that axis; a wrench reverses it | docs (its tooltip), assumed (the shaft, and the wooden propeller's thrust) | coded |
| An Auger Shaft or Auger Cogwheel is a kinetic block along its axis (a shaft; the cog also meshes with cogs), stress impact 0.5; a wrench swaps one for the other, an Industrial Iron Block encases it | docs (its ponder), config (the impact), data (its states `axis`, `encased`, `section`) | coded |
| Powered, a line of augers carries items along its axis, the way its spin says, and puts them into the block past its far end; each auger carries one stack, so a shaft in the middle keeps taking the same item from hoppers and funnels while it waits; they put items into the shafts in the middle of the line, never into a cog or either end | docs ("Powered Auger Shafts will transport items"; "Moving %s stacks / second"; "Items cannot be inserted or extracted from the Auger Cog… or either end"), assumed (1 block a second per 32 RPM; a positive spin carries towards the axis' positive side; the ends are `front` on the positive side and `end` on the negative, `middle` between; nothing is taken out of the middle either) | coded; collecting from harvesting actors is not ported |
| A Navigation Table holds one Navigation Item (`#simulated:rotate_with_nav_arrow`: a click puts it in, an empty-handed click takes it out, hoppers too) and gives a redstone signal out of the face towards the item's target, weaker as a face turns away: 15 × the cosine of the angle across the four faces round its top, nothing from its top and bottom; a compass points at its lodestone, or at the world spawn in the Overworld | docs (its ponder), data (the tag), assumed (the cosine law, the faces, one item) | coded; the Recovery Compass (its holder's last death) and the Redstone Magnet give nothing yet, and on a flying ship the table reads from its plot |
| Nameplates side by side with the same facing read as one row (`position` left, middle, right or single); a name tag writes its name along the row, a dye colours the name, honeycomb locks it, and the name is drawn across the row | docs (its tooltip), data (its states), assumed (black text to start; dye and honeycomb used up, the name tag kept; at most 32 plates and 50 characters) | coded; `adapted`: named with a name tag where the original opens an editor; naming the ship (all its nameplates share its name) waits for ship names |
| Holding the use button on a Handle hangs the player on it, pulled back to where they grabbed it (which breaks a fall) until they let go or are 3 blocks off | docs (its tooltip, "Break a very long fall by grabbing on to a Handle"), assumed (the pull of 0.4 of the gap a tick, the 3 blocks, 6 ticks after the last click heard) | coded; moving a ship by its handle (sneaking) and the scroll to change the distance are not ported |
| Each block collides with its own shape (slabs, carpets, levers), and weighs its mass whatever the shape; shapes thinner than 1/16 block are thickened, and a block with no shape holds its mass in a tiny core | assumed | coded |
| Setting down: refused when faster than 5 blocks/s, turning faster than π/2 rad/s, tilted more than 4°, out of the world, or not near the ground | config (the limits), assumed ("near": ground within a block or two under the lowest blocks) | coded |
| A ship that is set down returns to blocks, squared to the nearest quarter turn, with its glue | docs, assumed (the tolerance is on the tilt only; a turn about the vertical is squared) | done: 151 envelopes back in the world after landing |
| A ship is saved with the world and comes back after a restart | assumed (needed to play) | coded |

## Differences from the original

- **Placing and breaking blocks on a flying ship** doesn't work yet: Horizon has no call to use a block, or open its
  menu, at a far position on a player's behalf. Clicks that only change a block's state (burners, levers, doors, a
  wrench on a propeller) do work. A burner's or vent's value panel is set before assembly (or in the plot); on a
  flying ship it isn't reachable yet.
- **A Propeller Bearing doesn't turn its sails:** they stay where they are on the ship, drawn still, while it pushes.
  Symmetric Sails don't yet give the drag they give in flight.
- **No merging.** Two ships can't be joined with a slime ball yet. Splitting is coded.
- **Collision:** the world under a ship is whole cubes for the physics (the ship's own blocks have their real shapes);
  their friction is the data's. Fragile blocks break only on the ship, and when it crashes (the original's trigger isn't
  known). A block's inertia override (Create's Flywheel) isn't used: a ship's inertia comes from its blocks' shapes.
- **Water:** the push and the drag are this port's model (nothing published measures the original's); a block's
  submersion is read at its centre, so a turned ship is approximate, and flowing water counts as still water. The
  mods' block tooltip of physical properties ("Properties:", the weight class, "Slippery", "Fragile") isn't shown.
- **Placement:** blocks are placed in their default state. The assembler always stands on the floor facing north, and
  a propeller points up until set by a command or wrench.
- **Only these blocks so far:** Physics Assembler, Hot Air Burner, the 16 envelopes, the Wooden and Andesite
  Propellers, the Smart Propeller, the Propeller Bearing and its Gyroscopic sibling, Levitite and Pearlescent Levitite, the Steam Vent, the 16 Symmetric Sails, the 16 Envelope Encased Shafts, the Steering Wheel, the Throttle Lever, the Mounted Potato Cannon, the Auger Shaft and Auger Cogwheel, the Navigation Table, the 16 Nameplates and the 18 Handles, with the mods' recipes for them (100 recipes and 6 tags imported; the rest wait for their blocks).
- **Storage plots** sit near the world border (x from 29 000 000), one 256-block square per ship. Near the top or bottom
  of the world, the anchor that draws a ship stays at the limit.
- **The numbers marked `assumed`** in the table are this port's, not the original's.

## Plan

1. **Live ships** (in place, except placing and breaking blocks on a flying ship, which waits for a Horizon API).
2. **Data and environment.** Done: recipes and tags, drag, burner redstone, real collision shapes for a ship's blocks,
   physics block properties and floating materials as data (mass, volume, friction, restitution, fragile, levitite
   and end stone), water buoyancy and drag, the burner's and the vent's value panels. Still to do: the physical
   properties tooltip, and the value panels on a flying ship.
3. **Flight content:**
   - the Propeller Bearing with Simulated's symmetric sails, the Smart and Gyroscopic propellers;
   - the Steering Wheel and Throttle Lever;
   - Levitite Blend (the fluid that crystallises);
   - Merging Glue, and joining ships.
4. **Simulated's mechanisms:**
   - done: the Auger Shaft and Cogwheel, the Navigation Table, Nameplates and Handles (their rows above say what is
     still missing);
   - joints, springs, ropes, docking and magnets;
   - the sensors, the redstone parts and the Portable Engines;
   - the Physics Staff and Plunger Launcher.
5. **Offroad:** wheels, suspension, tyres and steering.
6. **Polish:** art and text from the player's jar, ponder scenes, goggle readouts, config, multiplayer, performance,
   and the Horizon API requests the work turns up.
