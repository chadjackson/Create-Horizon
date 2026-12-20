# Airships: Create Simulated and Create Aeronautics, first stage

The first stage of porting [Create Aeronautics](https://modrinth.com/mod/create-aeronautics) 1.3.3 (its three parts:
Simulated, Aeronautics and Offroad) to this port. It's a ship that is one physics body: build it, glue it, assemble it,
lift it with hot air, push it with a propeller, ride it, and set it down again. The rest of the mod, and how it will be
done, is in [Plan](#plan) below.

- **Code:** `mod/src/machines/airship.rs` (the glue to the game) and `mod/src/kinetics/src/rules/airship.rs` (the
  rules, tested without the game).
- **Content:** `tools/content_airship.py` writes the blocks into `content/` in their own namespaces, `simulated:` and
  `aeronautics:`, with the mods' own ids and block states.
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
| A propeller pushes along its facing; reversing its spin, or a wrench, reverses the thrust; thrust fades as the ship flies into its own airflow | docs | done for the push and its direction (16 RPM, +z); the wrench and the fade are coded |
| Propeller thrust: 2 N per RPM; airflow 0.1 block/s per RPM (`woodenPropellerAirflow`) | config (the 0.1), assumed (the 2 N, the meaning of airflow) | coded |
| A propeller is driven by the Create rotation it had when the ship was assembled, and is switched by a click on the ship | assumed | adapted |
| Setting down: refused when faster than 5 blocks/s, turning faster than π/2 rad/s, tilted more than 4°, out of the world, or not near the ground | config (the limits), assumed ("near": ground within a block or two under the lowest blocks) | coded |
| A ship that is set down returns to blocks, squared to the nearest quarter turn, with its glue | docs, assumed (the tolerance is on the tilt only; a turn about the vertical is squared) | done: 151 envelopes back in the world after landing |
| A ship is saved with the world and comes back after a restart | assumed (needed to play) | coded |

## Differences from the original

- **Blocks on a flying ship don't run.** Machines, redstone, chests and doors only work again once the ship is set
  down. In Aeronautics they keep working while it flies. This is the next stage of the plan below.
- **Burners and propellers on a ship are switched by clicking them.** Burners don't follow redstone and have no value
  panel. Propellers don't follow live rotation.
- **No splitting or merging.** A ship doesn't break in two when a block that holds it together is removed, and two
  ships can't be joined with a slime ball.
- **Collision:** every block is a whole cube for the physics, and no block is slippery or fragile.
- **Placement:** blocks are placed in their default state. The assembler always stands on the floor facing north, and
  a propeller points up until set by a command or wrench.
- **Only these blocks so far:** Physics Assembler, Hot Air Burner, the 16 envelopes, and the Wooden and Andesite
  Propellers. There are no recipes yet, so they come from the creative tabs.
- **A ship needs its anchor's chunk loaded to be drawn and solid.** A ship that drifts into chunks nobody has loaded
  keeps flying on the server but can't place its anchor there, so players lose sight of it, and the world under it
  reads as air. Keeping the chunks round a moving ship loaded is the first item of the next stage. Near the top or
  bottom of the world, the anchor stays at the limit.
- **The numbers marked `assumed`** in the table are this port's, not the original's.

## Plan

1. **Live ships.** A ship's blocks are kept in a hidden storage area of the world, kept loaded, so machines, redstone,
   chests and real Create rotation keep running. The blocks are synced to nearby players and drawn where the ship is.
   Using, placing and breaking blocks on a ship works there, and ships split when a block that held them together goes.
2. **Data and environment.** The mods' MIT data (physics block properties, floating materials, recipes, tags, loot),
   drag and water buoyancy, redstone and value panels for burners, and real collision shapes.
3. **Flight content:**
   - the Propeller Bearing with Simulated's symmetric sails, the Smart and Gyroscopic propellers;
   - the Steering Wheel and Throttle Lever;
   - levitite, the Steam Vent, envelope-encased shafts and the Mounted Potato Cannon;
   - Honey Glue and Merging Glue.
4. **Simulated's mechanisms:**
   - joints, springs, ropes, docking and magnets;
   - the sensors, the redstone parts and the Portable Engines;
   - the Physics Staff and Plunger Launcher.
5. **Offroad:** wheels, suspension, tyres and steering.
6. **Polish:** art and text from the player's jar, ponder scenes, goggle readouts, config, multiplayer, performance,
   and the Horizon API requests the work turns up.
