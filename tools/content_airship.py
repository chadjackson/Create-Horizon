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

# The port's own lines (the mods' language files are their art and stay in their jar).
names["simulated"].update({
    "simulated.gui.assembly.exception.nothing_glued": "Glue the blocks to assemble with Super Glue first",
    "simulated.gui.assembly.exception.too_large": "Too many blocks to assemble",
    "simulated.gui.assembly.exception.tooFast": "Moving too fast to disassemble!",
    "simulated.gui.assembly.exception.couldNotAlign": "Could not align Simulated Contraption to disassemble!",
    "simulated.gui.assembly.exception.tooFarFromGround": "Too far from the ground to disassemble!",
    "simulated.gui.assembly.exception.outOfWorld": "Cannot disassemble out of the world!",
    "itemGroup.simulated.base": "Create Simulated",
})
names["aeronautics"].update({
    "aeronautics.burner.on": "Hot Air Burner lit",
    "aeronautics.burner.off": "Hot Air Burner out",
    "aeronautics.propeller.on": "Propeller running",
    "aeronautics.propeller.off": "Propeller stopped",
    "itemGroup.aeronautics.base": "Create Aeronautics",
})
for ns in ("simulated", "aeronautics"):
    write(ROOT / "assets" / ns / "lang" / "en_us.json", dict(sorted(names[ns].items())))
    write(ROOT / "data" / ns / "horizon" / "creative_tab" / "base.json",
          {"title": f"itemGroup.{ns}.base", "icon": tab[ns][0], "items": tab[ns]})
print("airship content:", sum(len(v) for v in tab.values()), "items")
