# Horizon API requests from the airship port (drafts)

Drafts of the mod API requests the Aeronautics port turned up, written for the user to post to Horizon if they want
to; nothing here has been posted. Each one was checked against the pinned SDK (nightly `c666da0`). Where the port
works round a gap, the workaround is named, so a request can be dropped if the workaround is good enough.

## 1. `mod API: use a block at a position on a player's behalf, beyond reach`

**Not needed: the pinned SDK has it.** `PlayerRef::perform_action_scoped(host, PlayerAction::UseOn { .. },
PlayerActionSetup::new(stack, eye, yaw, pitch, sneaking))` on a fake player (`host.fake_player`) makes the use in the
ship's plot with the player's stack and hands back what it holds (`ScopedActionResult`); a menu it can't open
(`ActionOutcome::EffectBlocked(FakeEffect::Menu)`) is opened for the player with `PlayerRef::open_menu(host,
host.block_entity(level, pos))`; and the `block_interaction_range` hook keeps the menu valid while the player is near
the ship. The port uses them in `machines/airship/use_block.rs`. A workstation without a
block entity (a crafting table, an anvil, a stonecutter, a loom...) opens with `PlayerRef::open_station`. Still without a
call: a sign's editor and an enchanting table at a position; this is all the draft below would still ask for.

**Four more notes from the ships' plots:** `host.player(uuid)` never finds a fake player, though `acting_player` is the
fake during its action, so a hook that looks its clicker up by id gets nothing (the port asks `acting_player` then:
`compat/host_services.rs`). The game's own level events (`Level.levelEvent`: a record in a jukebox, a composter, a
brewing stand) have no hook, so the ones made in a plot can't be shown at the ship.
`play_level_sound_at_position` says it is asked for every server sound not bound to an entity, but isn't for the ones
the game's own blocks make (a door, a piston, a note block): `Hub::prepare_captured_sounds` sends every captured sound
that comes before the first one bound to a new entity, without asking the mods, and `lan_broadcast_effects`, which
asks, then finds none left. Seen in the game: a trace in the hook shows a mod's sounds and never a block's. The port
tells those sounds from the game events instead (`rules/ship_sounds.rs`). And `PlayerRef::container_menu` answers
`None` for a station that `open_station` opened, so there is no `MenuRef` to call `close_container` on; the port opens
an empty menu in its place and closes that (`machines/airship/use_block.rs`).

**A note for the docs, not a request:** `host.fake_player` answers `None` while a player's own packet is being
handled (a click's hook, with that player's state swapped in), which its documentation doesn't say; the port makes
the use in the next level tick instead (`machines/airship/use_block.rs`). Worth a line in `fake_player`'s and
`level_use_item_on_block`'s docs.

**What:** a server call that does what a player's right click on `pos` (face, hand, hit point) would do, without the
reach and line-of-sight checks: `Block.useItemOn` / `useWithoutItem`, and the menu it opens staying valid
(`AbstractContainerMenu.stillValid`) while the player is far from `pos`.

**Why:** a flying ship's real blocks live in a storage plot near the world border (`machines/airship/plot.rs`), so a
click on a ship has to act on a block thousands of blocks away. Clicks that only change a block's state are written
by the port itself (levers, doors, burners), and placing and breaking are done in the plot
(`machines/airship/build.rs`), but a chest, a furnace, a crafting table or any modded block with its own use can't be
used on a flying ship, and the held item can't be used on a block there (a bucket, a dye, a spring).

**NeoForge:** `ServerPlayerGameMode.useItemOn(player, level, stack, hand, hitResult)` with a constructed
`BlockHitResult`; menus check `Player.canInteractWithBlock`, which a mod overrides per menu.

## 2. `mod API: read the fluid at a position` (not needed)

**Not needed: the pinned SDK has `LevelRef::fluid_state`** (`Level.getFluidState`: the fluid's key, amount, source and
falling flags), with `LevelRef::fluid_height` (`FluidState.getHeight`), `Host::fluid_in_tag` and
`Host::state_fluid_state`. Water buoyancy (`machines/airship/water.rs`) now reads any `#minecraft:water` fluid at its
own height, and Levitite Blend (`machines/levitite_blend.rs`) is told source from flowing by its fluid state; a
catalyst item used on the blend finds it with a fluid-stopping `LevelRef::clip` (`ClipFluid::Any`).

## 3. `mod API: allow or refuse an extraction from a container, per face and slot`

**What:** the twin of `container_accepts`: a hook asked before a hopper, funnel or pipe takes items out of a mod
block's slot, with the face and the slot.

**Why:** Simulated's Auger Shaft takes items out at one end of its line only. With inserts alone covered, every slot
of every auger can be emptied from any side.

**NeoForge:** `IItemHandler.extractItem(slot, amount, simulate)` from a side-aware capability
(`Capabilities.ItemHandler.BLOCK` with a `Direction` context).

**Covered by the pinned SDK; not to post.** The SDK's `ITEMS` capability is NeoForge's: a mod's provider
(`Registrar::block_entity_capability_before_game`) answers with a `ResourceHandler` whose `extract` gets the side
(`BlockSide.side`) and the slot, and hoppers, funnels and pipes reach mod blocks through it. The port already answered
`ITEMS` for its block entities (`compat/containers.rs`, to enforce `container_accepts`); its handler now also asks the
port's own `container_gives` before each extraction, and the Auger Shaft refuses it at a cog and either end. (A
`ModContainer`'s `outputs` and its `facing` property cover the static cases: slots fixed per face, turning with a
direction property; the auger's ends follow its line, so it needs the handler.)

## 4. `mod API: consume a key press`

**What:** a way for a client mod to take a key press so the game doesn't act on it: a cancellable `input_key`, or a
call that consumes the key for this tick.

**Why:** Simulated's Linked Typewriter turns keys into Redstone Link signals while a player types on it. The SDK's
`InputKeyEvent` is documented as not cancellable, so a bound key's own action still happens: binding `E` opens the
inventory, which ends the typing session.

**NeoForge:** `InputEvent.Key` is not cancellable either, but `InputEvent.InteractionKeyMappingTriggered` is, and mods
consume a `KeyMapping` with `consumeClick()`.

**Covered by the pinned SDK; not to post.** `key_mapping_pre` (client, cancellable) is told of each press of a physical
key bound to a vanilla mapping before the game acts on it; cancelling it drops the press for every mapping on that key
and the game holds nothing, while the release always goes through. It names the mapping, not the key, so the port
looks the key up in `ClientHost::all_keybinds()`. The Linked Typewriter cancels presses of its bound keys while a
player types (and the bind key in bind mode). Two things it doesn't cover, worth a comment if they matter: another
mod's own key mappings aren't asked (they hear the key through `input_key`, which can't be cancelled), and the
control socket's `key` command doesn't seem to go through `key_mapping_pre` (only the window's key path calls it in
the pinned client), so a scripted press can't be taken; the hook's doc says agent control is included.

## 5. `mod API: register a custom entity type` (mostly covered by the pinned SDK; the port uses it)

**Covered:** a content mod declares an entity type as data, `data/<ns>/horizon/entity_type/<id>.json`, copying one of
the SDK's templates (`ENTITY_TEMPLATES`: `minecraft:snowball` for a thrown projectile, or a living mob). A thrown
type names the mod's own item that throws it and is drawn as that item (or by a renderer registered with
`register_entity_renderers`), with its `damage`. A native mod fires one with an owner from a living entity's eyes
(`spawn_projectile_from_rotation(owner, type, stack, offset, power, inaccuracy)`), hears where it lands
(`projectile_impact`, gated by `hears_projectile_impacts`) and cancels the impact. Code-declared general entities
(`declare_general_entity`, ticked by `general_entity_tick`, spawned by `level_spawn_entity`) are there too. The Plunger
Launcher now fires a real plunger, `simulated:launched_plunger`, a copy of the snowball (`content_airship.py`,
`machines/airship/joints/plungers.rs`): it flies, falls and can miss, and sticks where it lands.

**Still missing** (small, and only for faithfulness):

- A thrown type flies as the snowball does: its gravity, drag and box can't be set in its file, and there is no
  arrow-like template that stays stuck in a block (`AbstractArrow`'s `inGround`). So the stuck plunger can't stay as
  an entity: the port removes it and keeps the plunger in its own table, undrawn.
- A projectile can't hit a moving structure: a ship's real blocks are in its plot, so the port casts its own ray along
  each tick's move against the drawn ship (part of request 6).
- `level_spawn_entity`'s `Thrown` family is not backed yet, and no spawned family keeps an owner, so a thrown type is
  fired only from a living entity's eyes along its look (not from a block, or at a velocity of the mod's choosing).

**NeoForge:** `DeferredRegister<EntityType<?>>`, `EntityRenderersEvent.RegisterRenderers`,
`ThrowableItemProjectile.getDefaultGravity`, `AbstractArrow`.

## 6. Moving structures (existing: issues #5313 and #25236)

The port builds its own moving structures (ships are physics bodies drawn through an anchor block, with their blocks
kept in plots). A first-class moving-structure API would replace the plots and the anchor, and make every
interaction above work without request 1. Worth a comment on those issues with what the port needed:
per-tick pose updates for the client, collision for entities standing on the structure, ray tests against it for
clicks and for other mods' raycasts (a laser beam from the world doesn't hit a ship today), and block entities that
keep ticking while it moves.

## 7. Native mixin mods with `cargo horizon-mod build` (existing: issue #25626)

`cargo horizon-mod build` packs the `.hmod` and then refuses `[[native.mixin]]`; the port is built by the launcher's
`native-build` (0.2.110) instead. Already filed; nothing to add.

## Checked and not needed

- `is_signal_source` and `has_analog_output` carry no position: neither does the game's own
  `BlockState.isSignalSource()` / `hasAnalogOutputSignal()`, so this matches the original; the port keys them by state.
- Scrolling and key presses for items (the Physics Staff's distance and turn): the SDK has `mouse_scrolling` and key
  hooks; they aren't used yet, which is the port's to do.
- Left clicks aimed at the air are client-only in the game too (`LeftClickEmpty`); the port sends its own message.
