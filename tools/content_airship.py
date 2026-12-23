"""Write the content of the airship stage: Simulated's and Aeronautics' blocks this port has so far, in their own
namespaces (`simulated:`, `aeronautics:`, `offroad:`), under content/assets and content/data.

    python tools/content_airship.py

The ids and block states are the mods' own (read from their jar's block state files: `face`/`facing` for the Physics
Assembler, `powered`/`variant` for the Hot Air Burner, `facing`/`reversed` for the propellers). The models here are
placeholders drawn with vanilla textures: the mods' art is All Rights Reserved and is never committed. A player who
has the Aeronautics jar layers its art over these with `python tools/aeronautics_art.py` (a resource pack of their
own, made from their own copy). The behaviour is `mod/src/machines/airship.rs` and `rules/airship.rs`.

`simulated:ship_anchor` is this port's, as `create:carriage_anchor` is: the invisible block that draws a ship.
"""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent / "content"
COLOURS = ["white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan",
           "purple", "blue", "brown", "green", "red", "black"]
FACINGS = ["north", "south", "east", "west", "up", "down"]
FULL = {"default": [[0, 0, 0, 1, 1, 1]]}


def write(path: Path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    text = json.dumps(value, indent=2, ensure_ascii=False) + "\n"
    if not path.exists() or path.read_text(encoding="utf-8") != text:
        path.write_text(text, encoding="utf-8", newline="\n")


def declare(ns, name, block, model, textures, variants, item=True, name_en=None, loot=True):
    write(ROOT / "data" / ns / "horizon" / "block" / f"{name}.json", block)
    write(ROOT / "assets" / ns / "models" / "block" / f"{name}.json", model if model else
          {"parent": "minecraft:block/cube_all", "textures": textures})
    write(ROOT / "assets" / ns / "blockstates" / f"{name}.json", {"variants": variants})
    if item:
        write(ROOT / "assets" / ns / "models" / "item" / f"{name}.json", {"parent": f"{ns}:block/{name}"})
        write(ROOT / "assets" / ns / "items" / f"{name}.json",
              {"model": {"type": "minecraft:model", "model": f"{ns}:item/{name}"}})
    if loot:
        write(ROOT / "data" / ns / "loot_table" / "blocks" / f"{name}.json", {
            "type": "minecraft:block",
            "pools": [{"rolls": 1, "entries": [{"type": "minecraft:item", "name": f"{ns}:{name}"}],
                       "condition": {"type": "minecraft:survives_explosion"}}],
            "random_sequence": f"{ns}:blocks/{name}",
        })


def props(hardness, sounds, map_color, **more):
    return {"hardness": hardness, "explosion_resistance": hardness * 2, "requires_tool": False, "sounds": sounds,
            "map_color": map_color, **more}


names = {"simulated": {}, "aeronautics": {}, "offroad": {}}
tab = {"simulated": [], "aeronautics": [], "offroad": []}

# Physics Assembler: placed like a lever (`face` and `facing`).
declare("simulated", "physics_assembler", {
    "template": "minecraft:glass", "item": True,
    "properties": props(1.5, "minecraft:copper_block", 15, requires_tool=True),
    "state_properties": {"face": {"type": "enum", "values": ["floor", "wall", "ceiling"]},
                         "facing": {"type": "enum", "values": ["north", "south", "east", "west"]}},
    "default_state": {"face": "floor", "facing": "north"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/copper_block"},
    {f"face={f},facing={d}": {"model": "simulated:block/physics_assembler"} for f in ("floor", "wall", "ceiling")
     for d in ("east", "north", "south", "west")})
names["simulated"]["block.simulated.physics_assembler"] = "Physics Assembler"
tab["simulated"].append("simulated:physics_assembler")

# The anchor: nothing to see, hit or stand on; it only holds the ship's block entity.
declare("simulated", "ship_anchor", {
    "template": "minecraft:glass", "item": False,
    "properties": {**props(0.0, "minecraft:glass", 0), "render_shape": "ENTITYBLOCK_ANIMATED", "occludes": False},
    "shapes": {"default": []}, "collision_shapes": {"default": []},
}, {"textures": {"particle": "minecraft:block/glass"}, "elements": []}, None,
    {"": {"model": "simulated:block/ship_anchor"}}, item=False, loot=False)
names["simulated"]["block.simulated.ship_anchor"] = "Simulated Contraption"

# Hot Air Burner.
declare("aeronautics", "adjustable_burner", {
    "template": "minecraft:glass", "item": True,
    "properties": props(2.0, "minecraft:iron_block", 12, requires_tool=True),
    "state_properties": {"powered": {"type": "boolean"}, "variant": {"type": "enum", "values": ["fire", "soulful"]}},
    "default_state": {"powered": "false", "variant": "fire"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/blast_furnace_top"},
    {f"powered={p},variant={v}": {"model": "aeronautics:block/adjustable_burner"} for p in ("false", "true")
     for v in ("fire", "soulful")})
names["aeronautics"]["block.aeronautics.adjustable_burner"] = "Hot Air Burner"
tab["aeronautics"].append("aeronautics:adjustable_burner")

# Propellers: `facing` (where they push) and `reversed`.
for name, texture, title in (("wooden_propeller", "minecraft:block/oak_planks", "Wooden Propeller"),
                             ("andesite_propeller", "minecraft:block/andesite", "Andesite Propeller")):
    declare("aeronautics", name, {
        "template": "minecraft:glass", "item": True,
        "properties": props(1.0, "minecraft:oak_planks", 13),
        "state_properties": {"facing": {"type": "enum", "values": FACINGS}, "reversed": {"type": "boolean"}},
        "default_state": {"facing": "up", "reversed": "false"},
        "shapes": FULL,
    }, None, {"all": texture},
        {f"facing={d},reversed={r}": {"model": f"aeronautics:block/{name}"} for d in FACINGS for r in ("false", "true")})
    names["aeronautics"][f"block.aeronautics.{name}"] = title
    tab["aeronautics"].append(f"aeronautics:{name}")

# Hot Air Envelopes, airtight like wool.
for colour in COLOURS:
    name = f"{colour}_envelope"
    declare("aeronautics", name, {
        "template": "minecraft:white_wool", "item": True,
        "properties": props(0.8, "minecraft:white_wool", 8),
        "shapes": FULL,
    }, None, {"all": f"minecraft:block/{colour}_wool"}, {"": {"model": f"aeronautics:block/{name}"}})
    title = "Hot Air Envelope" if colour == "white" else f"{colour.replace('_', ' ').title()} Hot Air Envelope"
    names["aeronautics"][f"block.aeronautics.{name}"] = title
    tab["aeronautics"].append(f"aeronautics:{name}")

# Propeller Bearing: a kinetic block, its shaft out of the back, pushing a ship with the sails attached in front.
declare("aeronautics", "propeller_bearing", {
    "template": "minecraft:glass", "item": True,
    "properties": props(2.0, "minecraft:copper_block", 13, requires_tool=True),
    "state_properties": {"facing": {"type": "enum", "values": FACINGS}},
    "default_state": {"facing": "up"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/stripped_spruce_log"},
    {f"facing={d}": {"model": "aeronautics:block/propeller_bearing"} for d in FACINGS})
names["aeronautics"]["block.aeronautics.propeller_bearing"] = "Propeller Bearing"
tab["aeronautics"].append("aeronautics:propeller_bearing")

# Gyroscopic Propeller Bearing: the Propeller Bearing's states (`facing`); it holds its propeller upright.
declare("aeronautics", "gyroscopic_propeller_bearing", {
    "template": "minecraft:glass", "item": True,
    "properties": props(2.0, "minecraft:copper_block", 13, requires_tool=True),
    "state_properties": {"facing": {"type": "enum", "values": FACINGS}},
    "default_state": {"facing": "up"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/stripped_warped_stem"},
    {f"facing={d}": {"model": "aeronautics:block/gyroscopic_propeller_bearing"} for d in FACINGS})
names["aeronautics"]["block.aeronautics.gyroscopic_propeller_bearing"] = "Gyroscopic Propeller Bearing"
tab["aeronautics"].append("aeronautics:gyroscopic_propeller_bearing")

# Smart Propeller: the mod's states (`axis` it pivots about, `ceiling` when hung, `reversed`).
declare("aeronautics", "smart_propeller", {
    "template": "minecraft:glass", "item": True,
    "properties": props(1.5, "minecraft:copper_block", 13),
    "state_properties": {"axis": {"type": "enum", "values": ["x", "z"]}, "ceiling": {"type": "boolean"},
                         "reversed": {"type": "boolean"}},
    "default_state": {"axis": "x", "ceiling": "false", "reversed": "false"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/exposed_copper"},
    {f"axis={a},ceiling={c},reversed={r}": {"model": "aeronautics:block/smart_propeller", **({"y": 90} if a == "z" else {})}
     for a in ("x", "z") for c in ("false", "true") for r in ("false", "true")})
names["aeronautics"]["block.aeronautics.smart_propeller"] = "Smart Propeller"
tab["aeronautics"].append("aeronautics:smart_propeller")

# Throttle Lever: the mod's states (`face`, `facing`, `inverted`); its 0 to 15 output is kept in its block entity.
LEVER_FACINGS = ("east", "north", "south", "west")
declare("simulated", "throttle_lever", {
    "template": "minecraft:glass", "item": True,
    "properties": {**props(0.5, "minecraft:oak_planks", 13), "occludes": False},
    "state_properties": {"face": {"type": "enum", "values": ["floor", "wall", "ceiling"]},
                         "facing": {"type": "enum", "values": list(LEVER_FACINGS)}, "inverted": {"type": "boolean"}},
    "default_state": {"face": "floor", "facing": "north", "inverted": "false"},
    "shapes": {"default": [[0.25, 0, 0.25, 0.75, 0.625, 0.75]]}, "collision_shapes": {"default": []},
}, {"parent": "minecraft:block/block", "textures": {"all": "minecraft:block/polished_andesite",
                                                    "particle": "minecraft:block/polished_andesite"},
    "elements": [{"from": [4, 0, 4], "to": [12, 3, 12],
                  "faces": {f: {"texture": "#all"} for f in ("north", "south", "east", "west", "up", "down")}},
                 {"from": [7, 3, 7], "to": [9, 10, 9],
                  "faces": {f: {"texture": "#all"} for f in ("north", "south", "east", "west", "up", "down")}}]},
    None, {f"face={fc},facing={d},inverted={i}": {"model": "simulated:block/throttle_lever",
                                                   **({"x": 180} if fc == "ceiling" else {"x": 90} if fc == "wall" else {}),
                                                   **({"y": {"north": 0, "east": 90, "south": 180, "west": 270}[d]} if True else {})}
          for fc in ("floor", "wall", "ceiling") for d in LEVER_FACINGS for i in ("false", "true")})
names["simulated"]["block.simulated.throttle_lever"] = "Throttle Lever"
tab["simulated"].append("simulated:throttle_lever")

# Levitite and Pearlescent Levitite: crystal blocks that float a ship (`#aeronautics:levitite`).
for name, texture, title in (("levitite", "minecraft:block/purpur_block", "Levitite"),
                             ("pearlescent_levitite", "minecraft:block/end_stone_bricks", "Pearlescent Levitite")):
    declare("aeronautics", name, {
        "template": "minecraft:glass", "item": True,
        "properties": {**props(1.5, "minecraft:amethyst_block", 16, requires_tool=True), "occludes": True},
        "shapes": FULL,
    }, None, {"all": texture}, {"": {"model": f"aeronautics:block/{name}"}})
    names["aeronautics"][f"block.aeronautics.{name}"] = title
    tab["aeronautics"].append(f"aeronautics:{name}")

# Steam Vent: the mod's states (`facing`, `powered`, `variant` of its metal, `waterlogged`); it stands on a boiler.
declare("aeronautics", "steam_vent", {
    "template": "minecraft:glass", "item": True,
    "properties": props(2.0, "minecraft:copper_block", 6, requires_tool=True),
    "state_properties": {"facing": {"type": "enum", "values": ["north", "south", "east", "west"]},
                         "powered": {"type": "boolean"}, "variant": {"type": "enum", "values": ["gold", "iron"]},
                         "waterlogged": {"type": "boolean"}},
    "default_state": {"facing": "north", "powered": "false", "variant": "gold", "waterlogged": "false"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/iron_trapdoor"},
    {f"facing={d},powered={p},variant={v},waterlogged={w}": {"model": "aeronautics:block/steam_vent"}
     for d in ("north", "south", "east", "west") for p in ("false", "true") for v in ("gold", "iron")
     for w in ("false", "true")})
names["aeronautics"]["block.aeronautics.steam_vent"] = "Steam Vent"
tab["aeronautics"].append("aeronautics:steam_vent")

# Steering Wheel: the mod's states (`facing`, `on_floor`, `waterlogged`); a crank that turns its shaft a step.
WHEEL_TURN = {"north": 0, "east": 90, "south": 180, "west": 270}
declare("simulated", "steering_wheel", {
    "template": "minecraft:glass", "item": True,
    "properties": {**props(1.0, "minecraft:oak_planks", 13), "occludes": False},
    "state_properties": {"facing": {"type": "enum", "values": list(WHEEL_TURN)}, "on_floor": {"type": "boolean"},
                         "waterlogged": {"type": "boolean"}},
    "default_state": {"facing": "north", "on_floor": "false", "waterlogged": "false"},
    "shapes": {"default": [[0.125, 0.125, 0.25, 0.875, 0.875, 0.75]]},
}, {"parent": "minecraft:block/block", "textures": {"all": "minecraft:block/spruce_planks",
                                                    "particle": "minecraft:block/spruce_planks"},
    "elements": [{"from": [2, 2, 6], "to": [14, 14, 9],
                  "faces": {f: {"texture": "#all"} for f in ("north", "south", "east", "west", "up", "down")}},
                 {"from": [7, 7, 9], "to": [9, 9, 16],
                  "faces": {f: {"texture": "#all"} for f in ("north", "south", "east", "west", "up", "down")}}]},
    None, {f"facing={d},on_floor={o},waterlogged={w}": {"model": "simulated:block/steering_wheel",
                                                         **({"x": 90} if o == "true" else {}), "y": WHEEL_TURN[d]}
           for d in WHEEL_TURN for o in ("false", "true") for w in ("false", "true")})
names["simulated"]["block.simulated.steering_wheel"] = "Steering Wheel"
tab["simulated"].append("simulated:steering_wheel")

# Symmetric Sails: a panel through the middle of the block (4/16 thick, as the mod's model), one per dye colour. The
# mod's states: `axis` (`data`: its block states rotate one model by axis); the shapes follow the panel (`assumed`).
SAIL_BOXES = {"x": [0.375, 0, 0, 0.625, 1, 1], "y": [0, 0.375, 0, 1, 0.625, 1], "z": [0, 0, 0.375, 1, 1, 0.625]}
SAIL_TURNS = {"x": {"x": 90, "y": 90}, "y": {}, "z": {"x": 90, "y": 180}}
for colour in COLOURS:
    name = f"{colour}_symmetric_sail"
    shapes = {"property": "axis", "values": {a: [box] for a, box in SAIL_BOXES.items()}}
    declare("simulated", name, {
        "template": "minecraft:glass", "item": True,
        "properties": {**props(2.0, "minecraft:scaffolding", 8), "render_shape": "MODEL", "occludes": False},
        "state_properties": {"axis": {"type": "enum", "values": ["x", "y", "z"]}},
        "default_state": {"axis": "y"},
        "shapes": shapes, "collision_shapes": shapes,
    }, {"parent": "minecraft:block/block", "textures": {"all": f"minecraft:block/{colour}_wool",
                                                         "particle": f"minecraft:block/{colour}_wool"},
        "elements": [{"from": [0, 6, 0], "to": [16, 10, 16],
                      "faces": {f: {"texture": "#all"} for f in ("north", "south", "east", "west", "up", "down")}}]},
        None, {f"axis={a}": {"model": f"simulated:block/{name}", **SAIL_TURNS[a]} for a in SAIL_BOXES})
    title = "Symmetric Sail" if colour == "white" else f"{colour.replace('_', ' ').title()} Symmetric Sail"
    names["simulated"][f"block.simulated.{name}"] = title
    tab["simulated"].append(f"simulated:{name}")

# Envelope Encased Shafts: a shaft through an envelope, airtight; the mod's states (`axis`).
for colour in COLOURS:
    name = f"{colour}_envelope_encased_shaft"
    declare("aeronautics", name, {
        "template": "minecraft:white_wool", "item": True,
        "properties": props(0.8, "minecraft:white_wool", 8),
        "state_properties": {"axis": {"type": "enum", "values": ["x", "y", "z"]}},
        "default_state": {"axis": "y"},
        "shapes": FULL,
    }, None, {"all": f"minecraft:block/{colour}_wool"},
        {f"axis={a}": {"model": f"aeronautics:block/{name}", **({"x": 90} if a == "z" else {"x": 90, "y": 90} if a == "x" else {})}
         for a in ("x", "y", "z")})
    title = f"{colour.replace('_', ' ').title()} Envelope Encased Shaft"
    names["aeronautics"][f"block.aeronautics.{name}"] = title
    tab["aeronautics"].append(f"aeronautics:{name}")

# Honey Glue: an item like Super Glue (one in a stack, 99 uses: `assumed` Super Glue's), glue only Physics Assemblers take.
write(ROOT / "data" / "simulated" / "horizon" / "item" / "honey_glue.json",
      {"template": "minecraft:iron_ingot", "max_stack_size": 1, "components": {"minecraft:max_damage": 99}})
write(ROOT / "assets" / "simulated" / "models" / "item" / "honey_glue.json",
      {"parent": "minecraft:item/generated", "textures": {"layer0": "minecraft:item/honeycomb"}})
write(ROOT / "assets" / "simulated" / "items" / "honey_glue.json",
      {"model": {"type": "minecraft:model", "model": "simulated:item/honey_glue"}})
names["simulated"]["item.simulated.honey_glue"] = "Honey Glue"
tab["simulated"].append("simulated:honey_glue")

# Levitite Blend: a world fluid (its block and its bucket come with it), mixed from End Stone Powder, zinc and water,
# that crystallises into Levitite with heat (`mod/src/machines/levitite_blend.rs`). Its colour is `assumed` (a pale
# violet over water's sprite): the mod's own textures are its art. Flow as water's, slower (`assumed`).
write(ROOT / "data" / "aeronautics" / "horizon" / "fluid" / "levitite_blend.json", {
    "sprite": "minecraft:block/water_still", "tint": 0xFFC9A6E8,
    "world": {"tick_delay": 10, "drop_off": 1, "slope_find_distance": 4},
})
write(ROOT / "assets" / "aeronautics" / "blockstates" / "levitite_blend.json",
      {"variants": {"": {"model": "minecraft:block/water"}}})
write(ROOT / "assets" / "aeronautics" / "items" / "levitite_blend_bucket.json",
      {"model": {"type": "minecraft:model", "model": "minecraft:item/water_bucket"}})
names["aeronautics"].update({"block.aeronautics.levitite_blend": "Levitite Blend",
                             "fluid.aeronautics.levitite_blend": "Levitite Blend",
                             "item.aeronautics.levitite_blend_bucket": "Levitite Blend Bucket"})
tab["aeronautics"].append("aeronautics:levitite_blend_bucket")

# End Stone Powder: crushed End Stone, the blend's solid part.
write(ROOT / "data" / "aeronautics" / "horizon" / "item" / "end_stone_powder.json", {"template": "minecraft:sugar"})
write(ROOT / "assets" / "aeronautics" / "models" / "item" / "end_stone_powder.json",
      {"parent": "minecraft:item/generated", "textures": {"layer0": "minecraft:item/sugar"}})
write(ROOT / "assets" / "aeronautics" / "items" / "end_stone_powder.json",
      {"model": {"type": "minecraft:model", "model": "aeronautics:item/end_stone_powder"}})
names["aeronautics"]["item.aeronautics.end_stone_powder"] = "End Stone Powder"
tab["aeronautics"].append("aeronautics:end_stone_powder")

# Mounted Potato Cannon: the mod's states (`facing`, `axis_along_first` for its shaft, `powered`, `blocked`).
declare("aeronautics", "mounted_potato_cannon", {
    "template": "minecraft:glass", "item": True,
    "properties": props(2.0, "minecraft:copper_block", 15, requires_tool=True),
    "state_properties": {"facing": {"type": "enum", "values": FACINGS}, "axis_along_first": {"type": "boolean"},
                         "powered": {"type": "boolean"}, "blocked": {"type": "boolean"}},
    "default_state": {"facing": "north", "axis_along_first": "false", "powered": "false", "blocked": "false"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/copper_block"},
    {f"axis_along_first={a},blocked={b},facing={d},powered={p}": {"model": "aeronautics:block/mounted_potato_cannon"}
     for a in ("false", "true") for b in ("false", "true") for d in FACINGS for p in ("false", "true")})
names["aeronautics"]["block.aeronautics.mounted_potato_cannon"] = "Mounted Potato Cannon"
tab["aeronautics"].append("aeronautics:mounted_potato_cannon")

# Simulated's redstone parts. Placeholders: a slab for the two diodes, casings for the gearshift and transmission, a
# tablet like the Redstone Link's for the receivers. The states are the mod's own (its block state files).
SIDES4 = ["north", "south", "east", "west"]
TURN4 = {"north": 0, "east": 90, "south": 180, "west": 270}
ALL_FACES = ("north", "south", "east", "west", "up", "down")


def boxes_model(texture, boxes):
    return {"parent": "minecraft:block/block", "textures": {"all": texture, "particle": texture},
            "elements": [{"from": f, "to": t, "faces": {s: {"texture": "#all"} for s in ALL_FACES}} for f, t in boxes]}


DIODE_SHAPE = {"default": [[0, 0, 0, 1, 0.125, 1]]}
for name, texture, title, props_of, defaults in (
        ("redstone_accumulator", "minecraft:block/smooth_stone", "Redstone Accumulator",
         {"facing": SIDES4, "powered": ["false", "true"], "side_powered": ["false", "true"], "powering": ["false", "true"]},
         {"facing": "north", "powered": "false", "side_powered": "false", "powering": "false"}),
        ("redstone_inductor", "minecraft:block/cut_copper", "Redstone Inductor",
         {"facing": SIDES4, "inverted": ["false", "true"], "powered": ["false", "true"]},
         {"facing": "north", "inverted": "false", "powered": "false"})):
    keys = sorted(props_of)
    combos = [{}]
    for k in keys:
        combos = [{**c, k: v} for c in combos for v in props_of[k]]
    declare("simulated", name, {
        "template": "minecraft:glass", "item": True,
        "properties": {**props(0.0, "minecraft:stone", 11), "occludes": False},
        "state_properties": {k: ({"type": "boolean"} if props_of[k] == ["false", "true"] else {"type": "enum", "values": props_of[k]})
                             for k in keys},
        "default_state": defaults,
        "shapes": DIODE_SHAPE, "collision_shapes": DIODE_SHAPE,
    }, boxes_model(texture, [([0, 0, 0], [16, 2, 16]), ([7, 2, 7], [9, 5, 9])]), None,
        {",".join(f"{k}={c[k]}" for k in keys): {"model": f"simulated:block/{name}", "y": TURN4[c["facing"]]}
         for c in combos})
    names["simulated"][f"block.simulated.{name}"] = title
    tab["simulated"].append(f"simulated:{name}")

# Directional Gearshift: `facing`, `axis_along_first` (its shaft across the facing), `left_powered`, `right_powered`.
declare("simulated", "directional_gearshift", {
    "template": "minecraft:glass", "item": True,
    "properties": props(2.0, "minecraft:oak_planks", 11),
    "state_properties": {"axis_along_first": {"type": "boolean"}, "facing": {"type": "enum", "values": FACINGS},
                         "left_powered": {"type": "boolean"}, "right_powered": {"type": "boolean"}},
    "default_state": {"axis_along_first": "false", "facing": "north", "left_powered": "false", "right_powered": "false"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/polished_andesite"},
    {f"axis_along_first={a},facing={d},left_powered={l},right_powered={r}": {"model": "simulated:block/directional_gearshift"}
     for a in ("false", "true") for d in FACINGS for l in ("false", "true") for r in ("false", "true")})
names["simulated"]["block.simulated.directional_gearshift"] = "Directional Gearshift"
tab["simulated"].append("simulated:directional_gearshift")

# Analog Transmission: `axis`, `powered`.
declare("simulated", "analog_transmission", {
    "template": "minecraft:glass", "item": True,
    "properties": props(2.0, "minecraft:copper_block", 15),
    "state_properties": {"axis": {"type": "enum", "values": ["x", "y", "z"]}, "powered": {"type": "boolean"}},
    "default_state": {"axis": "y", "powered": "false"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/cut_copper"},
    {f"axis={a},powered={p}": {"model": "simulated:block/analog_transmission",
                               **({"x": 90} if a == "z" else {"x": 90, "y": 90} if a == "x" else {})}
     for a in ("x", "y", "z") for p in ("false", "true")})
names["simulated"]["block.simulated.analog_transmission"] = "Analog Transmission"
tab["simulated"].append("simulated:analog_transmission")

# The two Linked Receivers: tablets on the block behind them, like the Redstone Link (`facing`, `powered`).
TABLET = {"up": [0.125, 0, 0.125, 0.875, 0.1875, 0.875], "down": [0.125, 0.8125, 0.125, 0.875, 1, 0.875],
          "north": [0.125, 0.125, 0.8125, 0.875, 0.875, 1], "south": [0.125, 0.125, 0, 0.875, 0.875, 0.1875],
          "east": [0, 0.125, 0.125, 0.1875, 0.875, 0.875], "west": [0.8125, 0.125, 0.125, 1, 0.875, 0.875]}
TABLET_TURNS = {"up": {}, "down": {"x": 180}, "north": {"x": 90}, "south": {"x": 90, "y": 180},
                "east": {"x": 90, "y": 90}, "west": {"x": 90, "y": 270}}
for name, texture, title in (("directional_linked_receiver", "minecraft:block/polished_blackstone", "Directional Linked Receiver"),
                             ("modulating_linked_receiver", "minecraft:block/gold_block", "Modulating Linked Receiver")):
    shapes = {"property": "facing", "values": {d: [box] for d, box in TABLET.items()}}
    declare("simulated", name, {
        "template": "minecraft:glass", "item": True,
        "properties": {**props(1.0, "minecraft:oak_planks", 15), "occludes": False},
        "state_properties": {"facing": {"type": "enum", "values": FACINGS}, "powered": {"type": "boolean"}},
        "default_state": {"facing": "up", "powered": "false"},
        "shapes": shapes, "collision_shapes": shapes,
    }, boxes_model(texture, [([2, 0, 2], [14, 3, 14])]), None,
        {f"facing={d},powered={p}": {"model": f"simulated:block/{name}", **TABLET_TURNS[d]}
         for d in FACINGS for p in ("false", "true")})
    names["simulated"][f"block.simulated.{name}"] = title
    tab["simulated"].append(f"simulated:{name}")

# Simulated's sensors (`machines/sensors.rs`): the mod's states. Full cubes, placeholders (`assumed`).
SIDES = ("east", "north", "south", "west")
SENSORS = [
    # Altitude Sensor: placed like a lever (`face`, `facing`); `dial` linear or radial.
    ("altitude_sensor", "Altitude Sensor", "minecraft:block/daylight_detector_top",
     {"dial": {"type": "enum", "values": ["linear", "radial"]},
      "face": {"type": "enum", "values": ["floor", "wall", "ceiling"]},
      "facing": {"type": "enum", "values": list(SIDES)}},
     {"dial": "linear", "face": "floor", "facing": "north"}),
    # Velocity Sensor: `facing` (the axis it measures), `axis_along_first`, `powered` 0 (none), 1 (out of its front)
    # or 2 (out of its back).
    ("velocity_sensor", "Velocity Sensor", "minecraft:block/observer_front",
     {"axis_along_first": {"type": "boolean"}, "facing": {"type": "enum", "values": FACINGS},
      "powered": {"type": "enum", "values": ["0", "1", "2"]}},
     {"axis_along_first": "false", "facing": "up", "powered": "0"}),
    # Gimbal Sensor: `axis` x or z.
    ("gimbal_sensor", "Gimbal Sensor", "minecraft:block/lodestone_top",
     {"axis": {"type": "enum", "values": ["x", "z"]}}, {"axis": "x"}),
    # Optical and Laser Sensors: `facing`, `powered`, `target` (where they look: floor, wall or ceiling).
    ("optical_sensor", "Optical Sensor", "minecraft:block/observer_back",
     {"facing": {"type": "enum", "values": list(SIDES)}, "powered": {"type": "boolean"},
      "target": {"type": "enum", "values": ["floor", "wall", "ceiling"]}},
     {"facing": "north", "powered": "false", "target": "wall"}),
    ("laser_sensor", "Laser Sensor", "minecraft:block/target_top",
     {"facing": {"type": "enum", "values": list(SIDES)}, "powered": {"type": "boolean"},
      "target": {"type": "enum", "values": ["floor", "wall", "ceiling"]}},
     {"facing": "north", "powered": "false", "target": "wall"}),
    # Laser Pointer: `facing`, `inverted`, `powered` (its laser is on).
    ("laser_pointer", "Laser Pointer", "minecraft:block/redstone_lamp",
     {"facing": {"type": "enum", "values": FACINGS}, "inverted": {"type": "boolean"}, "powered": {"type": "boolean"}},
     {"facing": "north", "inverted": "false", "powered": "false"}),
]
for name, title, texture, properties, default in SENSORS:
    declare("simulated", name, {
        "template": "minecraft:glass", "item": True,
        "properties": props(1.5, "minecraft:copper_block", 15, requires_tool=True),
        "state_properties": properties,
        "default_state": default,
        "shapes": FULL,
    }, None, {"all": texture}, {
        ",".join(f"{k}={v}" for k, v in zip(sorted(properties), combo)): {"model": f"simulated:block/{name}"}
        for combo in __import__("itertools").product(*[
            ["false", "true"] if properties[k]["type"] == "boolean" else properties[k]["values"]
            for k in sorted(properties)])
    })
    names["simulated"][f"block.simulated.{name}"] = title
    tab["simulated"].append(f"simulated:{name}")

# Swivel Bearing: the mod's states (`facing`, `assembled`, `powered`); a kinetic block whose cog turns it. Assembled, the
# block in front and its glue become a ship hinged to it, with the link block (the bearing's turning top) in the
# bearing's own cell of that ship. The link block drops the bearing (`data`); Merging Glue is placed by no item and
# drops nothing (`data`: its item tag is `#c:slime_balls`): this port merges at once and never places it.
declare("simulated", "swivel_bearing", {
    "template": "minecraft:glass", "item": True,
    "properties": props(2.0, "minecraft:copper_block", 13, requires_tool=True),
    "state_properties": {"facing": {"type": "enum", "values": FACINGS}, "assembled": {"type": "boolean"},
                         "powered": {"type": "boolean"}},
    "default_state": {"facing": "up", "assembled": "false", "powered": "false"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/stripped_dark_oak_log"},
    {f"assembled={a},facing={d},powered={p}": {"model": "simulated:block/swivel_bearing"}
     for a in ("false", "true") for d in FACINGS for p in ("false", "true")})
names["simulated"]["block.simulated.swivel_bearing"] = "Swivel Bearing"
tab["simulated"].append("simulated:swivel_bearing")

declare("simulated", "swivel_bearing_link_block", {
    "template": "minecraft:glass", "item": False,
    "properties": props(2.0, "minecraft:copper_block", 13, requires_tool=True),
    "state_properties": {"facing": {"type": "enum", "values": FACINGS}},
    "default_state": {"facing": "up"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/dark_oak_planks"},
    {f"facing={d}": {"model": "simulated:block/swivel_bearing_link_block"} for d in FACINGS}, item=False, loot=False)
write(ROOT / "data" / "simulated" / "loot_table" / "blocks" / "swivel_bearing_link_block.json", {
    "type": "minecraft:block",
    "pools": [{"rolls": 1, "entries": [{"type": "minecraft:item", "name": "simulated:swivel_bearing"}],
               "condition": {"type": "minecraft:survives_explosion"}}],
    "random_sequence": "simulated:blocks/swivel_bearing_link_block",
})
names["simulated"]["block.simulated.swivel_bearing_link_block"] = "Swivel Bearing Link Block"

declare("simulated", "merging_glue", {
    "template": "minecraft:glass", "item": False,
    "properties": {**props(0.0, "minecraft:slime_block", 1), "occludes": False},
    "state_properties": {"facing": {"type": "enum", "values": FACINGS}},
    "default_state": {"facing": "up"},
    "shapes": {"default": [[0, 0, 0, 1, 0.0625, 1]]}, "collision_shapes": {"default": []},
}, None, {"all": "minecraft:block/slime_block"},
    {f"facing={d}": {"model": "simulated:block/merging_glue"} for d in FACINGS}, item=False, loot=False)
names["simulated"]["block.simulated.merging_glue"] = "Merging Glue"

# Spring: the block at each end of a spring and its item (the mod's states: `facing`, `size`, which a wrench steps).
SPRING_BOX = [[0.1875, 0.1875, 0.1875, 0.8125, 0.8125, 0.8125]]
declare("simulated", "spring", {
    "template": "minecraft:glass", "item": True,
    "properties": {**props(1.0, "minecraft:iron_block", 6), "occludes": False},
    "state_properties": {"facing": {"type": "enum", "values": FACINGS},
                         "size": {"type": "enum", "values": ["small", "medium", "large"]}},
    "default_state": {"facing": "up", "size": "small"},
    "shapes": {"default": SPRING_BOX}, "collision_shapes": {"default": SPRING_BOX},
}, {"parent": "minecraft:block/block", "textures": {"all": "minecraft:block/iron_bars",
                                                    "particle": "minecraft:block/iron_bars"},
    "elements": [{"from": [3, 3, 3], "to": [13, 13, 13],
                  "faces": {f: {"texture": "#all"} for f in ("north", "south", "east", "west", "up", "down")}}]},
    None, {f"facing={d},size={s}": {"model": "simulated:block/spring"} for d in FACINGS for s in ("small", "medium", "large")})
names["simulated"]["block.simulated.spring"] = "Spring"
tab["simulated"].append("simulated:spring")

# Simulated's smaller blocks (`machines/simulated_parts.rs`): the Auger Shaft and Cogwheel, the Navigation Table, the
# Nameplates and the Handles, with the mods' states. Shapes and models are `assumed` placeholders.
def based(h, m=0.0):
    """A box of height `h` standing on the face opposite `facing` (its base), `m` in from the other sides."""
    lo, hi = m, 1 - m
    return {"up": [lo, 0, lo, hi, h, hi], "down": [lo, 1 - h, lo, hi, 1, hi],
            "north": [lo, lo, 1 - h, hi, hi, 1], "south": [lo, lo, 0, hi, hi, h],
            "west": [1 - h, lo, lo, 1, hi, hi], "east": [0, lo, lo, h, hi, hi]}


FACING_TURNS = {"up": {}, "down": {"x": 180}, "north": {"x": 90}, "south": {"x": 90, "y": 180},
                "east": {"x": 90, "y": 90}, "west": {"x": 90, "y": 270}}
ALL_FACES = ("north", "south", "east", "west", "up", "down")


def element(frm, to, texture="#all"):
    return {"from": frm, "to": to, "faces": {f: {"texture": texture} for f in ALL_FACES}}


AXIS_TURNS = {"x": {"x": 90, "y": 90}, "y": {}, "z": {"x": 90}}
AXIS_CORE = {"x": [0, 0.25, 0.25, 1, 0.75, 0.75], "y": [0.25, 0, 0.25, 0.75, 1, 0.75], "z": [0.25, 0.25, 0, 0.75, 0.75, 1]}
AXIS_COG = {"x": [0.375, 0.0625, 0.0625, 0.625, 0.9375, 0.9375], "y": [0.0625, 0.375, 0.0625, 0.9375, 0.625, 0.9375],
            "z": [0.0625, 0.0625, 0.375, 0.9375, 0.9375, 0.625]}
RAILS = [element([x, 0, z], [x + 2, 16, z + 2]) for x in (2, 12) for z in (2, 12)]
AUGER_SIDES = ("down", "up", "north", "south", "west", "east")
for name, title, cog in (("auger_shaft", "Auger Shaft", False), ("auger_cog", "Auger Cogwheel", True)):
    shapes = {"property": "axis", "values": {a: [AXIS_CORE[a]] + ([AXIS_COG[a]] if cog else []) for a in "xyz"}}
    declare("simulated", name, {
        "template": "minecraft:glass", "item": True,
        "properties": {**props(1.5, "minecraft:iron_block", 6, requires_tool=True), "occludes": False},
        "state_properties": {"axis": {"type": "enum", "values": ["x", "y", "z"]}, "encased": {"type": "boolean"},
                             "section": {"type": "enum", "values": ["single", "front", "middle", "end"]},
                             **{s: {"type": "boolean"} for s in AUGER_SIDES}},
        "default_state": {"axis": "y", "encased": "false", "section": "single", **{s: "false" for s in AUGER_SIDES}},
        "shapes": shapes, "collision_shapes": shapes,
    }, {"parent": "minecraft:block/block", "textures": {"all": "minecraft:block/iron_block", "particle": "minecraft:block/iron_block"},
        "elements": RAILS + ([element([1, 6, 1], [15, 10, 15])] if cog else [])},
        None, {"": {"model": f"simulated:block/{name}"}})
    write(ROOT / "assets" / "simulated" / "models" / "block" / f"{name}_encased.json",
          {"parent": "minecraft:block/cube_all", "textures": {"all": "minecraft:block/smooth_stone"}})
    write(ROOT / "assets" / "simulated" / "blockstates" / f"{name}.json", {"multipart": [
        {"when": {"axis": a, "encased": e}, "apply": {"model": f"simulated:block/{name}{'_encased' if e == 'true' else ''}",
                                                      **AXIS_TURNS[a]}}
        for a in "xyz" for e in ("false", "true")]})
    names["simulated"][f"block.simulated.{name}"] = title
    tab["simulated"].append(f"simulated:{name}")

# Navigation Table: the mod's states (`facing`, its top).
TABLE = based(0.75)
declare("simulated", "navigation_table", {
    "template": "minecraft:glass", "item": True,
    "properties": {**props(1.5, "minecraft:copper_block", 15, requires_tool=True), "occludes": False},
    "state_properties": {"facing": {"type": "enum", "values": list(FACINGS)}},
    "default_state": {"facing": "up"},
    "shapes": {"property": "facing", "values": {d: [b] for d, b in TABLE.items()}},
}, {"parent": "minecraft:block/block", "textures": {"all": "minecraft:block/cartography_table_top",
                                                    "particle": "minecraft:block/cartography_table_top"},
    "elements": [element([0, 0, 0], [16, 12, 16])]},
    None, {f"facing={d}": {"model": "simulated:block/navigation_table", **FACING_TURNS[d]} for d in FACINGS})
names["simulated"]["block.simulated.navigation_table"] = "Navigation Table"
tab["simulated"].append("simulated:navigation_table")

# Nameplates: the mod's states (`facing`, `position` in a row); a plate on the wall behind it.
PLATE = {"south": [0, 0.25, 0, 1, 0.75, 0.125], "north": [0, 0.25, 0.875, 1, 0.75, 1],
         "east": [0, 0.25, 0, 0.125, 0.75, 1], "west": [0.875, 0.25, 0, 1, 0.75, 1]}
PLATE_TURN = {"south": 0, "west": 90, "north": 180, "east": 270}
for colour in COLOURS:
    name = f"{colour}_nameplate"
    shapes = {"property": "facing", "values": {d: [b] for d, b in PLATE.items()}}
    declare("simulated", name, {
        "template": "minecraft:glass", "item": True,
        "properties": {**props(1.0, "minecraft:oak_planks", 8), "occludes": False},
        "state_properties": {"facing": {"type": "enum", "values": ["north", "south", "east", "west"]},
                             "position": {"type": "enum", "values": ["single", "left", "middle", "right"]}},
        "default_state": {"facing": "north", "position": "single"},
        "shapes": shapes, "collision_shapes": shapes,
    }, {"parent": "minecraft:block/block", "textures": {"all": f"minecraft:block/{colour}_wool",
                                                        "particle": f"minecraft:block/{colour}_wool"},
        "elements": [element([0, 4, 0], [16, 12, 2])]},
        None, {f"facing={d},position={p}": {"model": f"simulated:block/{name}", "y": PLATE_TURN[d]}
               for d in PLATE_TURN for p in ("single", "left", "middle", "right")})
    names["simulated"][f"block.simulated.{name}"] = f"{colour.replace('_', ' ').title()} Nameplate"
    tab["simulated"].append(f"simulated:{name}")

# Handles: the mod's states (`facing`, out of the block it is on, and `axis_along_first`), a bar on its block.
HANDLE = based(0.25, 0.125)
for kind, texture in [("iron", "minecraft:block/iron_block"), ("copper", "minecraft:block/copper_block")] + \
        [(c, f"minecraft:block/{c}_wool") for c in COLOURS]:
    name = f"{kind}_handle"
    shapes = {"property": "facing", "values": {d: [b] for d, b in HANDLE.items()}}
    declare("simulated", name, {
        "template": "minecraft:glass", "item": True,
        "properties": {**props(1.0, "minecraft:iron_block", 6), "occludes": False},
        "state_properties": {"facing": {"type": "enum", "values": list(FACINGS)}, "axis_along_first": {"type": "boolean"}},
        "default_state": {"facing": "up", "axis_along_first": "false"},
        "shapes": shapes, "collision_shapes": shapes,
    }, {"parent": "minecraft:block/block", "textures": {"all": texture, "particle": texture},
        "elements": [element([2, 0, 7], [4, 3, 9]), element([12, 0, 7], [14, 3, 9]), element([2, 3, 7], [14, 4, 9])]},
        None, {f"axis_along_first={a},facing={d}": {"model": f"simulated:block/{name}", **FACING_TURNS[d]}
               for a in ("false", "true") for d in FACINGS})
    names["simulated"][f"block.simulated.{name}"] = f"{kind.replace('_', ' ').title()} Handle"
    tab["simulated"].append(f"simulated:{name}")

# Offroad's Wheel Mount: the mod's states (`facing`, the four horizontal ones); its tire is drawn by its block entity.
OFFROAD_TURN = {"north": 0, "east": 90, "south": 180, "west": 270}
declare("offroad", "wheel_mount", {
    "template": "minecraft:glass", "item": True,
    "properties": props(2.0, "minecraft:iron_block", 11),
    "state_properties": {"facing": {"type": "enum", "values": list(OFFROAD_TURN)}},
    "default_state": {"facing": "north"},
    "shapes": FULL,
}, {"parent": "minecraft:block/block", "textures": {"side": "minecraft:block/polished_andesite",
                                                    "front": "minecraft:block/iron_block",
                                                    "particle": "minecraft:block/polished_andesite"},
    "elements": [{"from": [0, 0, 0], "to": [16, 16, 16],
                  "faces": {f: {"texture": "#front" if f == "north" else "#side", "cullface": f}
                            for f in ("north", "south", "east", "west", "up", "down")}}]},
    None, {f"facing={d}": {"model": "offroad:block/wheel_mount", "y": OFFROAD_TURN[d]} for d in OFFROAD_TURN})
names["offroad"]["block.offroad.wheel_mount"] = "Wheel Mount"
tab["offroad"].append("offroad:wheel_mount")

# Offroad's tires: items put on a Wheel Mount's front (`machines/wheel_mount.rs`).
for name, title in (("small_tire", "Small Tire"), ("tire", "Tire"), ("large_tire", "Large Tire"),
                    ("monstrous_tire", "Monstrous Tire")):
    write(ROOT / "data" / "offroad" / "horizon" / "item" / f"{name}.json", {"template": "minecraft:iron_ingot"})
    write(ROOT / "assets" / "offroad" / "models" / "item" / f"{name}.json",
          {"parent": "minecraft:item/generated", "textures": {"layer0": "minecraft:item/dried_kelp"}})
    write(ROOT / "assets" / "offroad" / "items" / f"{name}.json",
          {"model": {"type": "minecraft:model", "model": f"offroad:item/{name}"}})
    names["offroad"][f"item.offroad.{name}"] = title
    tab["offroad"].append(f"offroad:{name}")

# Offroad's Borehead Bearing and Rock Cutting Wheel (`machines/borehead.rs`): the mod's states (`facing`,
# `axis_along_first`, as Create's Deployer). The bearing's top and shaft are drawn by its block entity over a casing;
# the wheel is a placeholder cube (it is drawn the same on the turning structure).
declare("offroad", "borehead_bearing", {
    "template": "minecraft:glass", "item": True,
    "properties": props(3.0, "minecraft:iron_block", 6),
    "state_properties": {"facing": {"type": "enum", "values": FACINGS}, "axis_along_first": {"type": "boolean"}},
    "default_state": {"facing": "up", "axis_along_first": "false"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/polished_andesite"},
    {f"axis_along_first={a},facing={d}": {"model": "offroad:block/borehead_bearing"}
     for a in ("false", "true") for d in FACINGS})
names["offroad"]["block.offroad.borehead_bearing"] = "Borehead Bearing"
tab["offroad"].append("offroad:borehead_bearing")
declare("offroad", "rockcutting_wheel", {
    "template": "minecraft:glass", "item": True,
    "properties": props(3.0, "minecraft:iron_block", 6),
    "state_properties": {"facing": {"type": "enum", "values": FACINGS}, "axis_along_first": {"type": "boolean"}},
    "default_state": {"facing": "up", "axis_along_first": "false"},
    "shapes": FULL,
}, {"parent": "minecraft:block/block", "textures": {"side": "minecraft:block/iron_block",
                                                    "front": "minecraft:block/chiseled_stone_bricks",
                                                    "particle": "minecraft:block/iron_block"},
    "elements": [{"from": [0, 0, 0], "to": [16, 16, 16],
                  "faces": {f: {"texture": "#front" if f in ("up", "down") else "#side", "cullface": f}
                            for f in ALL_FACES}}]},
    None, {f"axis_along_first={a},facing={d}": {"model": "offroad:block/rockcutting_wheel", **FACING_TURNS[d]}
           for a in ("false", "true") for d in FACINGS})
names["offroad"]["block.offroad.rockcutting_wheel"] = "Rock Cutting Wheel"
tab["offroad"].append("offroad:rockcutting_wheel")
# The blocks it cuts faster (the mod's tags, data): ores, and ancient debris most (`rules::borehead::effectiveness`).
write(ROOT / "data" / "offroad" / "tags" / "block" / "borehead_effective.json", {"values": ["#c:ores"]})
write(ROOT / "data" / "offroad" / "tags" / "block" / "borehead_super_effective.json", {"values": ["minecraft:ancient_debris"]})

# Torsion Spring: the mod's states (`facing`, `powered`); a kinetic relay from its back to its front within an angle.
declare("simulated", "torsion_spring", {
    "template": "minecraft:glass", "item": True,
    "properties": props(2.0, "minecraft:iron_block", 6, requires_tool=True),
    "state_properties": {"facing": {"type": "enum", "values": FACINGS}, "powered": {"type": "boolean"}},
    "default_state": {"facing": "north", "powered": "false"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/iron_block"},
    {f"facing={d},powered={p}": {"model": "simulated:block/torsion_spring"} for d in FACINGS for p in ("false", "true")})
names["simulated"]["block.simulated.torsion_spring"] = "Torsion Spring"
tab["simulated"].append("simulated:torsion_spring")

# Rope Connector and Rope Winch: the mods' states (`facing`, `axis_along_first` for the winch's shaft). Their models stand
# on their plate with the shaft along x; `_across` has it along z, which a model turned about x and y can't reach on a wall.
def shaft_axis(facing, along_first):  # `rules::fluid_pipe::valve_rotation_axis`
    return {"y": "xz", "x": "yz", "z": "xy"}[
        "y" if facing in ("up", "down") else "z" if facing in ("north", "south") else "x"][0 if along_first == "true" else 1]


def rope_end_variant(name, facing, along_first):
    shaft = shaft_axis(facing, along_first)
    across = shaft == ("z" if facing in ("up", "down") else "y")
    return {"model": f"simulated:block/{name}" + ("_across" if across else ""), **FACING_TURNS[facing]}


def across(boxes):
    return [([f[2], f[1], f[0]], [t[2], t[1], t[0]]) for f, t in boxes]


CONNECTOR_BOXES = [([3, 0, 3], [13, 2, 13]), ([3, 2, 6], [13, 6, 10])]
WINCH_BOXES = [([0, 0, 4], [16, 3, 12]), ([1, 3, 4], [3, 12, 12]), ([13, 3, 4], [15, 12, 12])]
for name, texture, title, boxes in (("rope_connector", "minecraft:block/stripped_oak_log", "Rope Connector", CONNECTOR_BOXES),
                                    ("rope_winch", "minecraft:block/spruce_log", "Rope Winch", WINCH_BOXES)):
    declare("simulated", name, {
        "template": "minecraft:glass", "item": True,
        "properties": props(1.5, "minecraft:oak_planks", 13),
        "state_properties": {"facing": {"type": "enum", "values": FACINGS}, "axis_along_first": {"type": "boolean"}},
        "default_state": {"facing": "up", "axis_along_first": "false"},
        "shapes": FULL,
    }, boxes_model(texture, boxes), None,
        {f"axis_along_first={a},facing={d}": rope_end_variant(name, d, a) for a in ("false", "true") for d in FACINGS})
    write(ROOT / "assets" / "simulated" / "models" / "block" / f"{name}_across.json", boxes_model(texture, across(boxes)))
    names["simulated"][f"block.simulated.{name}"] = title
    tab["simulated"].append(f"simulated:{name}")

# What a tied rope shows (`rules::airship_draw`): the strand, a connector's knot, the rope on a winch's spool. Placeholders
# under the names of the mods' own models, which the art pack replaces.
for path, box in (("rope/rope", ([7, 0, 7], [9, 16, 9])), ("rope_connector/knot", ([5.5, 5.5, 6], [10.5, 10.5, 10])),
                  ("rope_winch/rope_coil", ([3, 4, 4], [13, 12, 12]))):
    write(ROOT / "assets" / "simulated" / "models" / "block" / f"{path}.json", boxes_model("minecraft:block/brown_wool", [box]))

# Docking Connector (`extended`, `facing`, `powered`) and Redstone Magnet (`facing`, `powered`).
declare("simulated", "docking_connector", {
    "template": "minecraft:glass", "item": True,
    "properties": props(2.0, "minecraft:copper_block", 15, requires_tool=True),
    "state_properties": {"extended": {"type": "boolean"}, "facing": {"type": "enum", "values": FACINGS},
                         "powered": {"type": "boolean"}},
    "default_state": {"extended": "false", "facing": "north", "powered": "false"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/cut_copper"},
    {f"extended={e},facing={d},powered={p}": {"model": "simulated:block/docking_connector"}
     for e in ("false", "true") for d in FACINGS for p in ("false", "true")})
names["simulated"]["block.simulated.docking_connector"] = "Docking Connector"
tab["simulated"].append("simulated:docking_connector")

declare("simulated", "redstone_magnet", {
    "template": "minecraft:glass", "item": True,
    "properties": props(2.0, "minecraft:iron_block", 6, requires_tool=True),
    "state_properties": {"facing": {"type": "enum", "values": FACINGS}, "powered": {"type": "boolean"}},
    "default_state": {"facing": "north", "powered": "false"},
    "shapes": FULL,
}, None, {"all": "minecraft:block/lodestone_side"},
    {f"facing={d},powered={p}": {"model": "simulated:block/redstone_magnet"} for d in FACINGS for p in ("false", "true")})
names["simulated"]["block.simulated.redstone_magnet"] = "Redstone Magnet"
tab["simulated"].append("simulated:redstone_magnet")

# Linked Typewriter (`machines/linked_typewriter.rs`): the mod's states (`facing`, `powered` while a player types on
# it); a low desk of keys, placed facing the player. Shape and model are `assumed` placeholders.
TYPEWRITER_TURN = {"north": 0, "east": 90, "south": 180, "west": 270}
declare("simulated", "linked_typewriter", {
    "template": "minecraft:glass", "item": True,
    "properties": {**props(1.5, "minecraft:iron_block", 15, requires_tool=True), "occludes": False},
    "state_properties": {"facing": {"type": "enum", "values": list(TYPEWRITER_TURN)}, "powered": {"type": "boolean"}},
    "default_state": {"facing": "north", "powered": "false"},
    "shapes": {"default": [[0, 0, 0, 1, 0.5, 1]]}, "collision_shapes": {"default": [[0, 0, 0, 1, 0.5, 1]]},
}, boxes_model("minecraft:block/smooth_stone", [([0, 0, 0], [16, 4, 16]), ([1, 4, 6], [15, 8, 15])]),
    None, {f"facing={d},powered={p}": {"model": "simulated:block/linked_typewriter", "y": TYPEWRITER_TURN[d]}
           for d in TYPEWRITER_TURN for p in ("false", "true")})
names["simulated"]["block.simulated.linked_typewriter"] = "Linked Typewriter"
tab["simulated"].append("simulated:linked_typewriter")

# Items with no block: the Rope Coupling and the Creative Physics Staff (one in a stack, `assumed`).
for name, template, texture, title, stack in (("rope_coupling", "minecraft:lead", "minecraft:item/lead", "Rope Coupling", 64),
                                             ("creative_physics_staff", "minecraft:stick", "minecraft:item/blaze_rod",
                                              "Creative Physics Staff", 1)):
    write(ROOT / "data" / "simulated" / "horizon" / "item" / f"{name}.json", {"template": template, "max_stack_size": stack})
    write(ROOT / "assets" / "simulated" / "models" / "item" / f"{name}.json",
          {"parent": "minecraft:item/handheld" if stack == 1 else "minecraft:item/generated", "textures": {"layer0": texture}})
    write(ROOT / "assets" / "simulated" / "items" / f"{name}.json",
          {"model": {"type": "minecraft:model", "model": f"simulated:item/{name}"}})
    names["simulated"][f"item.simulated.{name}"] = title
    tab["simulated"].append(f"simulated:{name}")

# The Plunger Launcher: an item with no block, one in a stack, 100 shots (`maxPlungerLauncherShots`, config), as the
# Potato Cannon's durability is declared (`machines/airship/joints/plungers.rs`).
write(ROOT / "data" / "simulated" / "horizon" / "item" / "plunger_launcher.json",
      {"template": "minecraft:iron_ingot", "max_stack_size": 1, "components": {"minecraft:max_damage": 100}})
write(ROOT / "assets" / "simulated" / "models" / "item" / "plunger_launcher.json",
      {"parent": "minecraft:item/handheld", "textures": {"layer0": "minecraft:item/crossbow_standby"}})
write(ROOT / "assets" / "simulated" / "items" / "plunger_launcher.json",
      {"model": {"type": "minecraft:model", "model": "simulated:item/plunger_launcher"}})
names["simulated"]["item.simulated.plunger_launcher"] = "Plunger Launcher"
tab["simulated"].append("simulated:plunger_launcher")
# The plunger it fires: the mod's entity id (`simulated:launched_plunger`, "Launched Plunger" in its lang), a thrown
# type copying the snowball (gravity and drag as vanilla's thrown items), no damage (`assumed`). A thrown type is drawn
# as the item that throws it: a placeholder item of the same id, kept out of the creative tab (the port's own; the
# glue refuses its use, so only the launcher fires plungers).
write(ROOT / "data" / "simulated" / "horizon" / "entity_type" / "launched_plunger.json",
      {"template": "minecraft:snowball", "item": "simulated:launched_plunger", "damage": 0})
write(ROOT / "data" / "simulated" / "horizon" / "item" / "launched_plunger.json",
      {"template": "minecraft:stick", "max_stack_size": 1})
write(ROOT / "assets" / "simulated" / "models" / "item" / "launched_plunger.json",
      {"parent": "minecraft:item/generated", "textures": {"layer0": "minecraft:item/lead"}})
write(ROOT / "assets" / "simulated" / "items" / "launched_plunger.json",
      {"model": {"type": "minecraft:model", "model": "simulated:item/launched_plunger"}})
names["simulated"]["entity.simulated.launched_plunger"] = "Launched Plunger"
names["simulated"]["item.simulated.launched_plunger"] = "Launched Plunger"
# Portable Engines (`machines/portable_engine.rs`): the mod's states (`facing`, the front to the player, and `lit`
# while it burns), one per dye colour; a kinetic source with its shaft out of its back. Placeholders: a furnace-like
# cube of the colour's terracotta (`assumed`).
ENGINE_TURN = {"north": 0, "east": 90, "south": 180, "west": 270}
for colour in COLOURS:
    name = f"{colour}_portable_engine"
    declare("simulated", name, {
        "template": "minecraft:glass", "item": True,
        "properties": props(2.0, "minecraft:iron_block", 15),
        "state_properties": {"facing": {"type": "enum", "values": list(ENGINE_TURN)}, "lit": {"type": "boolean"}},
        "default_state": {"facing": "north", "lit": "false"},
        "shapes": FULL,
    }, {"parent": "minecraft:block/orientable", "textures": {"top": f"minecraft:block/{colour}_terracotta",
                                                         "side": f"minecraft:block/{colour}_terracotta",
                                                         "front": "minecraft:block/blast_furnace_front"}},
        None, {f"facing={d},lit={l}": {"model": f"simulated:block/{name}", "y": ENGINE_TURN[d]}
               for d in ENGINE_TURN for l in ("false", "true")})
    names["simulated"][f"block.simulated.{name}"] = f"{colour.replace('_', ' ').title()} Portable Engine"
    tab["simulated"].append(f"simulated:{name}")
# The sixteen engines, for the dyeing recipes `content_aeronautics_data.py` writes for `simulated:portable_engine_dyeing`.
write(ROOT / "data" / "simulated" / "tags" / "item" / "portable_engines.json",
      {"values": [f"simulated:{c}_portable_engine" for c in COLOURS]})

# Plain items (`machines/aero_items.rs`): the sequenced-assembly parts and their incomplete forms (one in a stack, as
# Create's incomplete items), Aviator's Goggles (worn on the head, as Engineer's Goggles) and the Contraption Diagram.
# Placeholder textures (`assumed`).
for ns, name, template, texture, title, extra in (
        ("simulated", "gyroscopic_mechanism", "minecraft:iron_ingot", "minecraft:item/compass_00", "Gyroscopic Mechanism", {}),
        ("simulated", "incomplete_gyroscopic_mechanism", "minecraft:iron_nugget", "minecraft:item/compass_16",
         "Incomplete Gyroscopic Mechanism", {"max_stack_size": 1}),
        ("simulated", "engine_assembly", "minecraft:iron_ingot", "minecraft:item/minecart", "Engine Assembly", {}),
        ("simulated", "incomplete_engine_assembly", "minecraft:iron_nugget", "minecraft:item/iron_nugget",
         "Incomplete Engine Assembly", {"max_stack_size": 1}),
        ("aeronautics", "aviators_goggles", "minecraft:iron_ingot", "minecraft:item/leather_helmet", "Aviator's Goggles",
         {"max_stack_size": 1, "components": {"minecraft:equippable": {"slot": "head"}}}),
        ("simulated", "contraption_diagram", "minecraft:paper", "minecraft:item/map", "Contraption Diagram", {})):
    write(ROOT / "data" / ns / "horizon" / "item" / f"{name}.json", {"template": template, **extra})
    write(ROOT / "assets" / ns / "models" / "item" / f"{name}.json",
          {"parent": "minecraft:item/generated", "textures": {"layer0": texture}})
    write(ROOT / "assets" / ns / "items" / f"{name}.json",
          {"model": {"type": "minecraft:model", "model": f"{ns}:item/{name}"}})
    names[ns][f"item.{ns}.{name}"] = title
    if not name.startswith("incomplete_"):
        tab[ns].append(f"{ns}:{name}")

# The port's own lines (the mods' language files are their art and stay in their jar).
names["simulated"].update({
    "simulated.gui.assembly.exception.nothing_glued": "Glue the blocks to assemble with Super Glue first",
    "simulated.gui.assembly.exception.too_large": "Too many blocks to assemble",
    "simulated.merging_glue.only_between_sub_levels": "Can only glue between Simulated Contraptions!",
    "simulated.merging_glue.same_sub_level": "Cannot glue on the same Simulated Contraption!",
    "simulated.merging_glue.same_block": "Same block position!",
    "simulated.merging_glue.invalid_directions.up_up": "Cannot glue two upwards faces together!",
    "simulated.merging_glue.invalid_directions.down_down": "Cannot glue two downwards faces together!",
    "simulated.merging_glue.invalid_directions.horizontal_vertical": "Cannot glue horizontal and vertical faces together!",
    "simulated.merging_glue.out_of_range": "Out of range!",
    "simulated.merging_glue.block_exists": "A block exists here!",
    "simulated.merging_glue.not_enough_support": "This face does not have enough support!",
    "simulated.merging_glue.connection_terminated": "Selection discarded",
    "simulated.spring.block_exists": "A block exists here!",
    "simulated.spring.not_enough_support": "This face does not have enough support!",
    "simulated.spring.out_of_range": "Out of range!",
    "simulated.spring.same_block": "Same block position!",
    "simulated.spring.too_compressed": "Too compressed!",
    "simulated.spring.too_stretched": "Too stretched!",
    "simulated.spring.new_length": "Length set to %sm",
    "simulated.spring.min_length": "Length at minimum (%sm)",
    "simulated.spring.max_length": "Length at maximum (%sm)",
    "simulated.rope.two_winches": "A pair of Rope Winches cannot connect",
    "simulated.rope.first": "First end selected",
    "simulated.rope.tied": "Rope tied (%sm)",
    "simulated.spring.attached": "Spring attached (%sm)",
    "simulated.spring.first": "First end selected",
    "simulated.merging_glue.first": "First face selected",
    "simulated.rope.same_block": "Same block position!",
    "simulated.rope.out_of_range": "Out of range!",
    "simulated.keyinfo.rotate_mode": "Physics Staff Rotate Mode",
    "simulated.physics_staff.dragging": "Dragging",
    "simulated.physics_staff.locked": "Locked in place",
    "simulated.physics_staff.released": "Released",
    "simulated.gui.assembly.exception.tooFast": "Moving too fast to disassemble!",
    "simulated.gui.assembly.exception.couldNotAlign": "Could not align Simulated Contraption to disassemble!",
    "simulated.gui.assembly.exception.tooFarFromGround": "Too far from the ground to disassemble!",
    "simulated.gui.assembly.exception.outOfWorld": "Cannot disassemble out of the world!",
    "itemGroup.simulated.base": "Create Simulated",
    "simulated.nameplate.waxed": "The Nameplate is locked",
    "simulated.plunger_launcher.clear_plungers": "Cleared launched plungers!",
    # The value panels (`rules::sim_panels`): the mod's own labels where it has them, this port's otherwise.
    "simulated.scroll_option.swivel_default_locked": "Redstone Locking Behavior",
    "simulated.generic.swivel_default_locked": "Unpowered -> Locked",
    "simulated.generic.swivel_default_unlocked": "Powered -> Locked",
    "simulated.generic.swivel_default_always_locked": "Always Locked",
    "simulated.generic.swivel_default_always_unlocked": "Always Unlocked",
    "simulated.torsion_spring.angle_limit": "Max Angle",
    "simulated.steering_wheel.angle_limit": "Max Angle",
    "simulated.redstone_diode.interval": "Interval",
    "simulated.altitude_sensor.min_height": "Lowest Height",
    "simulated.altitude_sensor.max_height": "Highest Height",
    "simulated.altitude_sensor.direction": "Signal Direction",
    "simulated.altitude_sensor.rising": "Stronger Upwards",
    "simulated.altitude_sensor.falling": "Stronger Downwards",
    "simulated.velocity_sensor.description": "Max Speed",
    "simulated.velocity_sensor.output_side": "Output Side",
    "simulated.velocity_sensor.selection.away": "Away",
    "simulated.velocity_sensor.selection.towards": "Towards",
    "simulated.gimbal_sensor.max_angle": "Max Signal Angle",
    "simulated.gimbal_sensor.direction": "Output Direction",
    "simulated.gimbal_sensor.downhill": "Downhill",
    "simulated.gimbal_sensor.uphill": "Uphill",
    "simulated.optical_sensor.max_length": "Max Detection Distance",
    "simulated.laser_pointer.max_length": "Max Casting Distance",
    "simulated.gui.modulating_linked_receiver.minimum_range": "Minimum Range",
    "simulated.gui.modulating_linked_receiver.maximum_range": "Maximum Range",
    "simulated.portable_engine.fuel": "Fuel: %s",
    "simulated.portable_engine.time": "Burn time: %s",
    "simulated.portable_engine.byproduct": "Byproduct: %s",
    "simulated.portable_engine.infinite": "Infinite",
    "simulated.portable_engine.none": "None",
    "simulated.portable_engine.superheated": "Superheated",
    "simulated.portable_engine.superheated_time": "Superheated (%s)",
    "simulated.contraption_diagram.cannot_use": "This Diagram must be on a Simulated Contraption to be inspected...",
    "simulated.contraption_diagram.total_mass": "Total mass: ",
    "simulated.contraption_diagram.center_of_mass": "Center of Mass: ",
    "simulated.contraption_diagram.mass": "%s kpg",
    "simulated.contraption_diagram.inspected": "%s%s",
    "simulated.linked_typewriter.start_controlling": "Now controlling %s",
    "simulated.linked_typewriter.stop_controlling": "Stopped controlling %s",
    "simulated.linked_typewriter.controller_bound": "Controller frequencies bound",
    "simulated.linked_typewriter.bind_item": "Press any key to bind this frequency to the respective key",
    "simulated.linked_typewriter.key_bound": "Frequency bound to %1$s",
    "simulated.linked_typewriter.key_count": "%1$s configured keys",
    "simulated.linked_typewriter.confirm_delete_all": "This will delete all current keybinds. Click again to confirm.",
    "simulated.linked_typewriter.full": "No more keys can be bound",
})
names["aeronautics"].update({
    "aeronautics.burner.on": "Hot Air Burner lit",
    "aeronautics.burner.off": "Hot Air Burner out",
    "aeronautics.propeller.on": "Propeller running",
    "aeronautics.propeller.off": "Propeller stopped",
    "aeronautics.scroll_option.hot_air_amount": "Max Hot Air Output",
    "itemGroup.aeronautics.base": "Create Aeronautics",
})
names["offroad"].update({
    "item.offroad.tire.placement_error": "Must be placed on the front of a Wheel Mount!",
    "offroad.exceptions.borehead_bearing.insuffecient_inventory_blocks":
        "Attached structure does not include any inventory blocks.",
    "offroad.exceptions.borehead_bearing.insuffecient_rockcutting_wheels":
        "Attached structure does not include any Rock Cutting Wheels:\nA minimum of one is required.",
    "offroad.exceptions.borehead_bearing.too_many_items": "This contraption is unable to excavate.",
    "offroad.scroll_option.suspension_strength": "Suspension Strength",
    "itemGroup.offroad.base": "Offroad",
})
# The goggle readouts (`rules/airship_goggles.rs`, whose `ENGLISH` holds the same text): the mods' own keys and words.
GOGGLE_LINES = {
    "aeronautics.propeller.thrust": "Thrust: %s",
    "aeronautics.propeller.airflow": "Airflow: %s",
    "aeronautics.propeller.can_lift": "Can lift: %s",
    "aeronautics.generic.hot_air": "Hot Air",
    "aeronautics.lifting_gas.steam": "Steam",
    "aeronautics.lifting_gas.gas_output": "%s output: %s",
    "aeronautics.lifting_gas.balloon_volume": "Balloon volume: %s",
    "aeronautics.lifting_gas.fill": "Fill... %s",
    "aeronautics.lifting_gas.total_lift": "Total lift: %s",
    "aeronautics.lifting_gas.no_suitable_balloon": "No suitable balloon found",
    "aeronautics.unit.pn": "%s pN",
    "aeronautics.unit.kpn": "%s kpN",
    "aeronautics.unit.mpn": "%s MpN",
    "aeronautics.unit.gpn": "%s GpN",
    "aeronautics.unit.kpg": "%s kpg",
    "aeronautics.unit.mpg": "%s Mpg",
    "aeronautics.unit.gpg": "%s Gpg",
    "aeronautics.unit.meter_cubed": "%s m³",
    "aeronautics.unit.meters_per_second": "%s m/s",
    "simulated.tooltip.properties": "Properties:",
    "simulated.tooltip.floating": "Floating",
    "simulated.unit.floating": "%s kpg",
    "simulated.altitude_sensor.height": "Height: %s",
    "simulated.altitude_sensor.air_pressure": "Air Pressure: %s",
    "simulated.display_source.velocity_sensor.speed": "Relative Speed",
    "simulated.velocity_sensor.selection.away": "Away",
    "simulated.velocity_sensor.selection.towards": "Towards",
    "simulated.gimbal_sensor.x_angle": "X Angle: %s",
    "simulated.gimbal_sensor.z_angle": "Z Angle: %s",
    "simulated.display_source.optical_sensor.detected_block": "Detected Block",
    "simulated.display_source.optical_sensor.block_distance": "Block Distance",
    "simulated.unit.length_blocks": "Blocks",
    "offroad.scroll_option.suspension_strength": "Suspension Strength",
}
for key, text in GOGGLE_LINES.items():
    names[key.split(".", 1)[0]][key] = text
for ns in ("simulated", "aeronautics", "offroad"):
    write(ROOT / "assets" / ns / "lang" / "en_us.json", dict(sorted(names[ns].items())))
    write(ROOT / "data" / ns / "horizon" / "creative_tab" / "base.json",
          {"title": f"itemGroup.{ns}.base", "icon": tab[ns][0], "items": tab[ns]})
print("airship content:", sum(len(v) for v in tab.values()), "items")
