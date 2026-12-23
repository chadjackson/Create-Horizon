"""Import Simulated's, Aeronautics' and Offroad's recipes and tags (their `data/`, MIT) for the blocks and items this port has.

    python tools/content_aeronautics_data.py <create-aeronautics-bundled jar> <Horizon checkout>

The bundled jar holds each mod as a nested jar (`META-INF/jarjar/*-neoforge-*.jar`); only their `data/` JSON is read,
never code or art. A recipe is written only when every item, block and tag it names is one the game will have:

- the port's own `aeronautics:`, `simulated:` and `offroad:` blocks and items (`content/data/<ns>/horizon/{block,item}/`), and the tags written here;
- Create's ids (`oracle/results/inventory.json`);
- vanilla's (the item and block names in the checkout's protocol id tables, with 26.3's renames applied). Tags in
  `minecraft:` and `c:` are taken as the game's (it defines the convention tags with macros in
  `horizon-core/src/convention_tags.rs`, which a script can't list): a recipe naming one it lacks is refused with a
  log line when the game loads, so check the log after a change.

The rest is listed at the end with what it misses (a block not ported yet, a fluid), so the import grows with the port
by running this again. Vanilla crafting recipes take 26.3's ingredient form (`"#tag"` and `"id"` strings); Create's
own recipe types keep theirs, as `content/data/create/recipe/` does.
"""
from __future__ import annotations

import io
import json
import re
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CONTENT = ROOT / "content"
NAMESPACES = ("aeronautics", "simulated", "offroad")
# 1.21.1 names that 26.3 renamed (the id tables are 1.21.1's).
RENAMED = {"minecraft:chain": "minecraft:iron_chain"}
# Fluid tags a recipe may name, as the one fluid the port's recipes take (`{"type": "neoforge:single", "fluid": ...}`).
FLUID_TAGS = {"c:water": "minecraft:water", "minecraft:water": "minecraft:water", "c:lava": "minecraft:lava",
              "minecraft:lava": "minecraft:lava"}
# Fluid tags the port's own recipes take as they are (`{"type": "neoforge:tag", "tag": ...}`).
FLUID_TAGS_KEPT = {"c:honey", "c:milk"}
VANILLA_TYPES = ("minecraft:crafting_shaped", "minecraft:crafting_shapeless", "minecraft:stonecutting",
                 "minecraft:smelting", "minecraft:blasting", "minecraft:smoking", "minecraft:campfire_cooking")
# Tags these mods use that only exist for another mod's blocks (Sable's physics), or for things this port has no
# use for yet: not written.
SKIPPED_TAG_NAMESPACES = ("sable",)
# Tags the ship rules read (`rules/airship.rs::is_airtight`).
USED_TAGS = ("aeronautics:airtight", "aeronautics:envelope")


def nested(bundle: Path) -> dict[str, zipfile.ZipFile]:
    outer = zipfile.ZipFile(bundle)
    found = {}
    for name in outer.namelist():
        for ns in NAMESPACES:
            if re.fullmatch(rf"META-INF/jarjar/[^/]*\.{ns}-neoforge-[^/]*\.jar", name):
                found[ns] = zipfile.ZipFile(io.BytesIO(outer.read(name)))
    missing = [ns for ns in NAMESPACES if ns not in found]
    if missing:
        raise SystemExit(f"{bundle} has no nested jar for {missing}")
    return found


def data_files(jars: dict[str, zipfile.ZipFile]):
    """(namespace of the jar, path under data/, parsed JSON) for every data JSON."""
    for ns, jar in jars.items():
        for name in sorted(jar.namelist()):
            if name.startswith("data/") and name.endswith(".json"):
                text = jar.read(name).decode("utf-8")
                yield ns, name[len("data/"):], json.loads(text)


def vanilla_ids(checkout: Path) -> set[str]:
    table = checkout / "crates" / "horizon-protocol" / "src" / "adapter" / "v1_21_1_ids.rs"
    ids = set(re.findall(r'"(minecraft:[a-z0-9_/.]+)"', table.read_text(encoding="utf-8")))
    return (ids - set(RENAMED)) | set(RENAMED.values())


def port_fluids() -> set[str]:
    """Water, lava and every fluid the port declares (`content/data/<ns>/horizon/fluid/`)."""
    fluids = {"minecraft:water", "minecraft:lava"} | {"#" + t for t in FLUID_TAGS_KEPT}
    for f in (CONTENT / "data").glob("*/horizon/fluid/*.json"):
        fluids.add(f"{f.parent.parent.parent.name}:{f.stem}")
    return fluids


def fluid_id(value: dict) -> str:
    """The one fluid a fluid ingredient or result names: its id, or the fluid its tag stands for here."""
    tag = value.get("tag")
    if tag is not None:
        return FLUID_TAGS.get(tag, "#" + tag)
    return value.get("id") or value.get("fluid") or "?"


def game_tag(tag: str) -> bool:
    return tag.split(":")[0] in ("c", "minecraft")


def port_ids() -> set[str]:
    ids = set()
    for ns in NAMESPACES:
        for kind in ("block", "item"):
            for f in (CONTENT / "data" / ns / "horizon" / kind).glob("*.json"):
                ids.add(f"{ns}:{f.stem}")
        # A world fluid brings its bucket (`<id>_bucket`) unless it says otherwise.
        for f in (CONTENT / "data" / ns / "horizon" / "fluid").glob("*.json"):
            ids.add(f"{ns}:{f.stem}_bucket")
    inventory = json.loads((ROOT / "oracle" / "results" / "inventory.json").read_text(encoding="utf-8"))
    ids |= {e for entries in inventory["registries"].values() for e in entries}
    ids |= {e for entries in inventory["tags"].values() for e in entries}
    return ids


def names(value, out: list[tuple[str, str]]):
    """Every (kind, id) a recipe names: kind is item, tag or fluid."""
    if isinstance(value, dict):
        kind = value.get("type")
        if kind in ("neoforge:tag", "fluid_stack", "neoforge:single") or "amount" in value:
            out.append(("fluid", fluid_id(value)))
            return
        for key, inner in value.items():
            if key in ("item", "id") and isinstance(inner, str):
                out.append(("item", inner))
            elif key == "tag" and isinstance(inner, str):
                out.append(("tag", inner))
            elif key not in ("type", "category", "group", "pattern", "heat_requirement", "neoforge:conditions"):
                names(inner, out)
    elif isinstance(value, list):
        for inner in value:
            names(inner, out)
    elif isinstance(value, str) and ":" in value:
        out.append(("tag", value[1:]) if value.startswith("#") else ("item", value))


def ingredient_26(value):
    """1.21.1's `{"item": x}` / `{"tag": t}` / a list of them, as 26.3 writes an ingredient."""
    if isinstance(value, list):
        return [ingredient_26(v) for v in value]
    if isinstance(value, dict) and set(value) == {"item"}:
        return RENAMED.get(value["item"], value["item"])
    if isinstance(value, dict) and set(value) == {"tag"}:
        return "#" + value["tag"]
    return value


def fluid_26(value):
    """A fluid ingredient as the port's recipes take it: one fluid, `neoforge:single`."""
    if isinstance(value, dict) and value.get("type") == "neoforge:tag" and value.get("tag") in FLUID_TAGS:
        return {"type": "neoforge:single", "amount": value["amount"], "fluid": FLUID_TAGS[value["tag"]]}
    return value


def convert(recipe: dict) -> dict:
    recipe = json.loads(json.dumps(recipe))
    if isinstance(recipe.get("ingredients"), list):
        recipe["ingredients"] = [fluid_26(v) for v in recipe["ingredients"]]
    if recipe.get("type") in VANILLA_TYPES:
        if "key" in recipe:
            recipe["key"] = {k: ingredient_26(v) for k, v in recipe["key"].items()}
        if "ingredients" in recipe:
            recipe["ingredients"] = [ingredient_26(v) for v in recipe["ingredients"]]
        if "ingredient" in recipe:
            recipe["ingredient"] = ingredient_26(recipe["ingredient"])
    return recipe


COLOURS = ("white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan",
           "purple", "blue", "brown", "green", "red", "black")
# Special recipe types this script writes as plain recipes instead (`adapted`): the type, and the recipes it stands for.
DYEING = "simulated:portable_engine_dyeing"


def engine_dyeing(path: str) -> list[tuple[str, dict]]:
    """`simulated:portable_engine_dyeing` (a special crafting recipe: a Portable Engine and a dye make the engine of
    that colour) as sixteen shapeless recipes, one a colour, over the port's `#simulated:portable_engines` tag. The
    engine's fuel isn't carried over to the dyed one (`adapted`)."""
    base = path[:-len(".json")]
    return [(f"{base}/{c}.json", {
        "type": "minecraft:crafting_shapeless", "category": "misc",
        "ingredients": ["#simulated:portable_engines", f"minecraft:{c}_dye"],
        "result": {"count": 1, "id": f"simulated:{c}_portable_engine"},
    }) for c in COLOURS]


def known_types() -> set[str]:
    """Vanilla's recipe types, and Create's that the port reads (a folder of `content/data/create/recipe/`)."""
    create = {f"create:{d.name}" for d in (CONTENT / "data" / "create" / "recipe").iterdir() if d.is_dir()}
    return set(VANILLA_TYPES) | create


def write(path: Path, value) -> bool:
    path.parent.mkdir(parents=True, exist_ok=True)
    text = json.dumps(value, indent=2, ensure_ascii=False) + "\n"
    if path.exists() and path.read_text(encoding="utf-8") == text:
        return False
    path.write_text(text, encoding="utf-8", newline="\n")
    return True


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__)
        return 2
    jars = nested(Path(sys.argv[1]))
    checkout = Path(sys.argv[2])
    files = list(data_files(jars))
    known = port_ids() | vanilla_ids(checkout)
    tags_known = port_ids()
    own = {str(f.relative_to(CONTENT / "data").as_posix())[:-len(".json")] for f in (CONTENT / "data").glob("*/tags/**/*.json")}

    def port_tag(tag: str, kind: str) -> bool:
        """A tag the port's own content defines (`content/data/<ns>/tags/<kind>/...`)."""
        ns, _, path = tag.partition(":")
        return f"{ns}/tags/{kind}/{path}" in own

    # Every tag of these mods, its entries the game has. A block tag may name another tag only when it is vanilla's
    # or one the port or this import writes: the client resolves block tags from its own bundle, which has no
    # convention (`c:`) tags, and one it can't resolve leaves every mod's blocks out (seen: `#c:storage_blocks/coal`).
    candidates: dict[tuple[str, str], tuple[str, list, str]] = {}
    for _, path, value in files:
        parts = path.split("/")
        if parts[1] != "tags" or parts[0] not in NAMESPACES:
            continue
        tag_id = f"{parts[0]}:{'/'.join(parts[3:])[:-len('.json')]}"
        candidates[(parts[2], tag_id)] = (path, value.get("values", []), parts[2])

    def entries(key: tuple[str, str]) -> list:
        path, values, kind = candidates[key]
        kept = []
        for entry in values:
            ident = entry if isinstance(entry, str) else entry.get("id", "")
            if ident.startswith("#"):
                ref = ident[1:]
                if (kind, ref) in candidates:
                    ok = entries((kind, ref)) != []
                elif kind == "block":
                    ok = ref.startswith("minecraft:") or port_tag(ref, kind)
                else:
                    ok = game_tag(ref) or port_tag(ref, kind) or ref in tags_known
            else:
                ok = ident in known
            if ok:
                kept.append(entry)
        return kept

    left_out: dict[str, list[str]] = {}
    keep: list[tuple[str, dict]] = []
    converted: list[tuple[str, dict]] = []
    types = known_types()
    fluids = port_fluids()
    for _, path, value in files:
        parts = path.split("/")
        if len(parts) < 3 or parts[1] != "recipe" or parts[0] not in NAMESPACES:
            continue
        if value.get("type") == DYEING:
            engines = [f"simulated:{c}_portable_engine" for c in COLOURS]
            missing = [e for e in engines if e not in known]
            if missing:
                left_out[path] = [f"item {e}" for e in missing]
            else:
                converted.extend(engine_dyeing(path))
            continue
        named: list[tuple[str, str]] = []
        names({k: v for k, v in value.items() if k != "type"}, named)
        misses = sorted({f"{kind} {RENAMED.get(i, i)}" for kind, i in named
                         if (kind == "fluid" and i not in fluids)
                         or (kind == "item" and RENAMED.get(i, i) not in known)
                         or (kind == "tag" and i not in tags_known and not game_tag(i)
                             and not (("item", i) in candidates and entries(("item", i))))})
        if value.get("type") not in types:
            misses.insert(0, f"recipe type {value.get('type')}")
        if misses:
            left_out[path] = misses
            continue
        keep.append((path, value))

    # Only the tags in use: the ones the ship rules read, the ones kept recipes name, and the tags those name.
    wanted = [("block", tag) for tag in USED_TAGS]
    for _, value in keep:
        named = []
        names({k: v for k, v in value.items() if k != "type"}, named)
        wanted += [("item", i) for kind, i in named if kind == "tag" and ("item", i) in candidates]
    tags: dict[tuple[str, str], list] = {}
    while wanted:
        key = wanted.pop()
        if key in tags or key not in candidates:
            continue
        kept = entries(key)
        if kept:
            tags[key] = kept
            wanted += [(key[0], (e if isinstance(e, str) else e["id"])[1:]) for e in kept
                       if (e if isinstance(e, str) else e["id"]).startswith("#")]

    written = 0
    for key, kept in tags.items():
        written += write(CONTENT / "data" / candidates[key][0], {"values": kept})
    for path, value in keep:
        written += write(CONTENT / "data" / path, convert(value))
    for path, value in converted:
        written += write(CONTENT / "data" / path, value)
    recipes = len(keep) + len(converted)

    print(f"{len(tags)} tags and {recipes} recipes kept ({written} files changed); {len(left_out)} recipes left out:")
    for path, misses in sorted(left_out.items()):
        print(f"  {path}: {', '.join(misses)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
