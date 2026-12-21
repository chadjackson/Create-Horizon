"""Write the content of the airship stage: Simulated's and Aeronautics' blocks this port has so far, in their own
namespaces (`simulated:`, `aeronautics:`), under content/assets and content/data.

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


names = {"simulated": {}, "aeronautics": {}}
tab = {"simulated": [], "aeronautics": []}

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

# Symmetric Sails: thin panels like Create's sails (same `facing` and shapes), one per dye colour.
SAIL_BOXES = {"north": [0, 0, 0.375, 1, 1, 0.6875], "south": [0, 0, 0.3125, 1, 1, 0.625],
              "east": [0.3125, 0, 0, 0.625, 1, 1], "west": [0.375, 0, 0, 0.6875, 1, 1],
              "up": [0, 0.3125, 0, 1, 0.625, 1], "down": [0, 0.375, 0, 1, 0.6875, 1]}
SAIL_TURNS = {"up": {}, "down": {"x": 180}, "north": {"x": 90}, "south": {"x": 90, "y": 180},
              "east": {"x": 90, "y": 90}, "west": {"x": 90, "y": 270}}
for colour in COLOURS:
    name = f"{colour}_symmetric_sail"
    shapes = {"property": "facing", "values": {d: [box] for d, box in SAIL_BOXES.items()}}
    declare("simulated", name, {
        "template": "minecraft:glass", "item": True,
        "properties": {**props(2.0, "minecraft:scaffolding", 8), "render_shape": "MODEL", "occludes": False},
        "state_properties": {"facing": {"type": "enum", "values": FACINGS}},
        "default_state": {"facing": "up"},
        "shapes": shapes, "collision_shapes": shapes,
    }, {"parent": "minecraft:block/block", "textures": {"all": f"minecraft:block/{colour}_wool",
                                                         "particle": f"minecraft:block/{colour}_wool"},
        "elements": [{"from": [0, 5, 0], "to": [16, 10, 16],
                      "faces": {f: {"texture": "#all"} for f in ("north", "south", "east", "west", "up", "down")}}]},
        None, {f"facing={d}": {"model": f"simulated:block/{name}", **SAIL_TURNS[d]} for d in FACINGS})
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

# The port's own lines (the mods' language files are their art and stay in their jar).
names["simulated"].update({
    "simulated.gui.assembly.exception.nothing_glued": "Glue the blocks to assemble with Super Glue first",
    "simulated.gui.assembly.exception.too_large": "Too many blocks to assemble",
    "simulated.gui.assembly.exception.tooFast": "Moving too fast to disassemble!",
    "simulated.gui.assembly.exception.couldNotAlign": "Could not align Simulated Contraption to disassemble!",
    "simulated.gui.assembly.exception.tooFarFromGround": "Too far from the ground to disassemble!",
    "simulated.gui.assembly.exception.outOfWorld": "Cannot disassemble out of the world!",
    "itemGroup.simulated.base": "Create Simulated",
    "simulated.nameplate.waxed": "The Nameplate is locked",
})
names["aeronautics"].update({
    "aeronautics.burner.on": "Hot Air Burner lit",
    "aeronautics.burner.off": "Hot Air Burner out",
    "aeronautics.propeller.on": "Propeller running",
    "aeronautics.propeller.off": "Propeller stopped",
    "aeronautics.scroll_option.hot_air_amount": "Max Hot Air Output",
    "itemGroup.aeronautics.base": "Create Aeronautics",
})
for ns in ("simulated", "aeronautics"):
    write(ROOT / "assets" / ns / "lang" / "en_us.json", dict(sorted(names[ns].items())))
    write(ROOT / "data" / ns / "horizon" / "creative_tab" / "base.json",
          {"title": f"itemGroup.{ns}.base", "icon": tab[ns][0], "items": tab[ns]})
print("airship content:", sum(len(v) for v in tab.values()), "items")
