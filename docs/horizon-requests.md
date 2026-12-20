# Requests to the Horizon team from the Create port

> 🤖 Filed by leanwrldd's AI agent (Claude Code), for the Create port ([Create-Horizon](https://github.com/leanwrldd/Create-Horizon)).

Create for Horizon ports Create 6.0.10 to Horizon's native mod API. Nearly all of it is written. These are the engine
features it still lacks, checked against `main` at `db4cb1df96` (2026-12-08). Each says what Create does, what the port does
for now, and what would let it do it properly. Most important first.

**Where they're filed (2026-12-10).** First as one GitLab issue (21436, while Horizon was on GitLab). Horizon moved back
to GitHub, whose contributing guide wants one `mod API: ...` issue per ask, so they were re-checked against `main` at
`508368f` and re-filed one by one:

| Ask | GitHub |
| --- | --- |
| 1. Drawable mod entities (narrowed: `register_entity_renderers` exists, but doesn't draw general entities) | [#21564](https://github.com/horizon-rust/horizon/issues/21564) |
| 2. See-through world drawing | [#21565](https://github.com/horizon-rust/horizon/issues/21565) |
| 3. Mod fluid textures | Not filed: a content mod's `fluid/` declaration takes `sprite` and `tint` now |
| 4. Connected textures | [#21566](https://github.com/horizon-rust/horizon/issues/21566) |
| 5. Real item slots in mod screens | Not filed: mod menu types (`data/<id>/horizon/menu/`) with real slots and a mod `screen` exist now |
| 6. Moving a playing sound | Not filed: `sound_set_position`, `sound_set_pitch` and `sound_fade` exist now |
| 7. Moving colliders | Commented on the existing [#18408](https://github.com/horizon-rust/horizon/issues/18408#issuecomment-7598711303) |
| 8. Explosions | [#21567](https://github.com/horizon-rust/horizon/issues/21567) |
| 8. Map decorations with text | [#21568](https://github.com/horizon-rust/horizon/issues/21568) |
| 8. Another block's slots | Not filed: item capabilities (`level.capability(host, &ITEMS, ..)`) reach other blocks and hoppers |
| 8. Mod log output | Not filed: a mod logs with the `log` crate (`log::warn!`), as the modding book does |
| 8. `/give` with mod components | Not filed: not re-checked on `main` |

The sections below are the original list from 2026-12-08.

## 1. Drawable mod entities

**Create:** contraptions, trains, seats, packages, Super Glue and Potato Cannon shots are all entities with their own renderer.

**Now:** `declare_general_entity` gives a type with a record, a payload and a tick, but nothing a mod can draw with it.
So the port uses stand-ins:
- an invisible block entity "anchor" that is moved along with each train carriage
- a hidden chicken that carries minecart contraptions
- an armour-stand marker for seats
- item entities for packages

They cost a block entity per carriage, a vanilla mob per cart, and odd behaviour at the edges (view distance, saving,
other mods seeing the carrier).

**Ask:** a draw hook for general entities on the client, like the one block entities have (`BlockEntitySubmitEvent`: draw
models with a pose, widen the render box), plus a way to say the entity's bounding box and whether it can be ridden.

## 2. See-through world drawing

**Create:** the placement ghost for shafts and cogs is the block's own model, faded. The Schematic hologram, Super Glue
selection and the Wand of Symmetry preview are faded models too.

**Now:** `create_group` refuses models with see-through faces (`GroupError::Translucent`), model instances draw in a pass
without blending, and alpha only reaches faces with a tint index. `WorldQuad` is untextured. So ghosts are white boxes
and outlines. `SceneTexturedQuad` (new) does this for screens, but not the world.

**Ask, either one:** an alpha per model instance that blends, or textured world quads (`WorldQuad` with a sprite and UVs, the
world counterpart of `SceneTexturedQuad`).

## 3. Mod fluids drawn with their own textures (#6301, closed without the rendering step)

**Now:** a mod fluid is drawn as its template, so honey and chocolate look like water in the world. Tanks and basins draw them
with tinted boxes.

**Ask:** let a fluid declaration name its still and flowing sprites (and tint), as NeoForge's `IClientFluidTypeExtensions` does.

## 4. Connected textures

**Create:** casings, Item Vaults, Fluid Tank windows, Copper Shingles and the glass and framed windows join their textures
across neighbours.

**Now:** each block draws on its own, so large vaults and tanks show a grid.

**Ask:** a client hook that picks a block face's sprite (or UVs) from its neighbours, or edit access to a block's baked quads per
position. `BakedQuadChange` on `main` may cover part of this: is it per position or per model?

## 5. Real item slots in mod screens

**Create:** the Toolbox, Schematicannon, Schematic Table, filters, Stock Ticker and Redstone Requester screens have slots you
drag items in and out of.

**Now:** mod screens show the inventory as a picture and take ghost-slot clicks, and the Toolbox uses a chest view as a stand-in.

**Ask:** mod menu screens that hold real slots synced with the server (vanilla's `AbstractContainerMenu` and
`AbstractContainerScreen`), with the mod drawing the background and extra widgets.

## 6. Moving a playing sound

**Create:** train and contraption sounds follow the moving structure (`SoundInstance` with a changing position).

**Now:** a looping sound is stopped and restarted where the structure is now, which clicks and loses its place.

**Ask:** a handle for a playing client sound with `set_position`, `set_volume` and `set_pitch`.

## 7. Moving colliders, in the API

**Now:** players stand on and are pushed by moving structures through one `[[native.mixin]]` patch of
`Game::remote_send_state` plus server-side velocity changes. It works, but must be checked again at every pin.

**Ask:** a supported way to register a moving collision shape (oriented boxes with a velocity) that players, mobs and items
collide with.

## 8. Smaller ones

- **Explosions:** a call to make one (cuckoo clock surprise, train crash). Now a flash and a sound.
- **Map decorations with text** and a per-map store: train station markers on maps. `map_decorations` has no text.
- **Another block's slots:** list and insert into another mod's block inventory (cargo, chutes, funnels, Portable Storage Interface),
  and let hoppers reach a mod block's container.
- **Mod log output:** `eprintln!` from a native mod doesn't reach `latest.log`, which makes testers' bug reports miss our
  warnings. Is there a logger a mod should use?
- **`/give` with mod components:** `Unknown item component 'create:schematic'`.

## Already in Horizon (for the port to use; not asks)

- `fake_player` (at our pin): the Deployer can act as a real player (enchantments on hits and mining).
- `block_highlight` (at our pin): hide the vanilla outline over track while placing it.
- Key mappings with their bound key (at our pin): Linked Controller and train controls can follow rebound keys.
- `BakedQuadChange` (new on `main`): may let track be drawn tilted on slopes.
- `draw_scene_with_quads` (new on `main`): Ponder scenes can draw sprites.
- `entity_tick_each` (new on `main`).

The port is pinned to `nightly-2026-12-20-c666da0` (moved from `nightly-2026-12-06-11cd443` on 2026-12-20), the newest
build with a published SDK at the time. Features that are only on `main` wait for a later build with an SDK.
