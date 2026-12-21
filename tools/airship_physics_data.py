"""Write the physics properties of blocks a ship is made of, and the floating materials, as a Rust table the rules read:
`mod/src/kinetics/src/rules/airship_physics_data.rs`.

    python -I tools/airship_physics_data.py <create-aeronautics-bundled jar> <Cogtopia sable_block_properties.json>
    python -I tools/airship_physics_data.py <create-aeronautics-bundled jar> --mods-only

With `--mods-only` (or no oracle file) only the mods' own rules and floating materials are written: no number of
Sable's (its weight classes, volumes, slippery, bouncy, fragile, end stone); every other block keeps Sable's defaults
and the lab's measured masses (`WITH_SABLE` in the table says which, and the rules' tests follow it).

Two sources, both data, never code:

- **Simulated's and Aeronautics' own `data/`** (MIT), read from the player's bundled jar as
  `content_aeronautics_data.py` does: their `physics_block_properties/*.json` rules, their `floating_materials/*.json`,
  and the entries they add to Sable's block tags (`data/sable/tags/block/*.json`: the handles and nameplates are
  `#sable:super_light`, ...).
- **Sable's own rules and its tags as the game resolved them**, from the Cogtopia port's Java oracle
  (`tests/java-oracles/sable_block_properties.json`, MIT, github.com/a11q1/cogtopia-horizon): a capture of every
  `physics_block_properties`, `floating_materials` and block tag JSON of the 1.21.1 pack it ran (Sable 2.0.3), with the
  tags expanded to block ids. Only Sable's rules are taken from it (the other mods of that pack aren't in this port);
  its tag lists are the 1.21.1 ones, so blocks added to Minecraft since aren't in them (the rules give those their
  family's values by name, `rules/airship_physics.rs`).

How a block's properties are worked out, as the oracle's capture shows Sable does: every rule whose selector (a block
id or a `#tag`) holds the block applies; for each property the rule with the highest `priority` (1000 unless the file
says) wins, with its `overrides` (block-state conditions such as `type=double`) for that property. A property no rule
sets keeps Sable's default (mass 1, volume 1; friction and restitution: the physics default). The script checks its
resolution against the oracle's own resolved table and prints the differences (there should be none but the blocks
the 1.3.3 jar changed).
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from content_aeronautics_data import nested  # noqa: E402  (the bundled jar's nested jars)

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "mod" / "src" / "kinetics" / "src" / "rules" / "airship_physics_data.rs"
# The namespaces of blocks this port can have.
KEPT = ("minecraft", "create", "simulated", "aeronautics", "offroad")
PROPS = {"sable:mass": "mass", "sable:volume": "volume", "sable:friction": "friction",
         "sable:restitution": "restitution", "sable:fragile": "fragile",
         "sable:floating_material": "floating", "sable:floating_scale": "floating_scale"}
# Per-state values the rules support (inertia isn't: a ship's inertia comes from its colliders).
OVERRIDABLE = ("mass", "volume", "floating_scale")
FLOATING_FIELDS = ("lift_strength", "transition_speed", "slow_vertical_friction", "fast_vertical_friction",
                   "slow_horizontal_friction", "fast_horizontal_friction")
FLOATING_FLAGS = ("prevent_self_lift", "scale_friction_with_gravity", "scale_with_pressure")


def jar_data(bundle: Path) -> dict[str, object]:
    """Every `data/` JSON of the nested Simulated and Aeronautics jars, by path under `data/`."""
    out = {}
    for jar in nested(bundle).values():
        for name in sorted(jar.namelist()):
            if name.startswith("data/") and name.endswith(".json"):
                out[name[len("data/"):]] = json.loads(jar.read(name).decode("utf-8"))
    return out


def main() -> int:
    args = sys.argv[1:]
    mods_only = "--mods-only" in args
    args = [a for a in args if a != "--mods-only"]
    if len(args) not in (1, 2):
        print(__doc__)
        return 2
    data = jar_data(Path(args[0]))
    if mods_only or len(args) == 1:
        mods_only = True
        oracle = {"tags": {}, "rules": [], "blocks": {}, "floating_materials": {}}
    else:
        oracle = json.loads(Path(args[1]).read_text(encoding="utf-8"))

    # --- tags: Sable's as resolved in the oracle's pack, with the jar's entries added; the jar's own tags --------
    def jar_tag(tag: str) -> list:
        ns, path = tag.split(":", 1)
        found = data.get(f"{ns}/tags/block/{path}.json")
        return found["values"] if found else []

    tags: dict[str, set[str]] = {t: set(v["blocks"]) for t, v in oracle["tags"].items()}
    # Selectors that the oracle expanded (for the vanilla tags inside the jar's own, `#minecraft:wool`).
    expanded = {r["selector"]: set(r.get("expanded_blocks", [])) for r in oracle["rules"]}

    def members(tag: str, seen=()) -> set[str]:
        if tag in seen:
            return set()
        out = set(tags.get(tag, set()))
        values = jar_tag(tag)
        if not values and not out:
            return set(expanded.get("#" + tag, set()))
        for v in values:
            v = v["id"] if isinstance(v, dict) else v
            if v.startswith("#"):
                inner = members(v[1:], seen + (tag,))
                if not inner and v[1:] == "minecraft:wool":
                    inner = {f"minecraft:{c}_wool" for c in COLOURS}
                out |= inner
            else:
                out.add(v)
        return out

    for path in data:
        m = re.fullmatch(r"sable/tags/block/(.+)\.json", path)
        if m:
            tags[f"sable:{m.group(1)}"] = members(f"sable:{m.group(1)}")

    # --- rules: Sable's from the oracle, the mods' from the jar -------------------------------------------------
    rules = []
    for r in oracle["rules"]:
        if r["pack"].startswith("sable-"):
            rules.append((r["priority"], r["file"], r["selector"], r["properties"], r.get("overrides", {})))
    for path, rule in data.items():
        if re.fullmatch(r"[a-z_]+/physics_block_properties/.+\.json", path):
            rules.append((rule.get("priority", 1000), "data/" + path, rule["selector"], rule.get("properties", {}),
                          rule.get("overrides", {})))

    def selected(selector: str) -> set[str]:
        return members(selector[1:]) if selector.startswith("#") else {selector}

    # block -> property -> (priority, base value or None, {condition: value})
    won: dict[str, dict[str, tuple]] = {}
    for priority, file, selector, properties, overrides in sorted(rules, key=lambda r: (r[0], r[1])):
        for block in selected(selector):
            slot = won.setdefault(block, {})
            keys = {PROPS[k] for k in properties if k in PROPS}
            for cond, values in overrides.items():
                keys |= {PROPS[k] for k in values if k in PROPS}
            for key in keys:
                if key in slot and slot[key][0] > priority:
                    continue
                base = next((v for k, v in properties.items() if PROPS.get(k) == key), None)
                conds = {cond: v for cond, values in overrides.items() for k, v in values.items() if PROPS.get(k) == key}
                slot[key] = (priority, base, conds)

    # --- check against the oracle's own resolution ----------------------------------------------------------------
    differ = []
    for block, theirs in oracle["blocks"].items():
        if block.split(":")[0] not in KEPT:
            continue
        mine = won.get(block, {})
        for key in ("mass", "volume", "friction", "restitution", "floating", "floating_scale"):
            want = theirs.get("floating_material" if key == "floating" else key)
            got = mine.get(key, (0, None, {}))[1]
            default = {"mass": 1.0, "volume": 1.0}.get(key)
            if (got if got is not None else default) != want and not (want is None and got is None):
                differ.append(f"{block} {key}: oracle {want}, here {got}")
        if bool(theirs.get("fragile")) != bool(mine.get("fragile", (0, None))[1]):
            differ.append(f"{block} fragile: oracle {theirs.get('fragile')}, here {mine.get('fragile')}")

    # --- floating materials ---------------------------------------------------------------------------------------
    floating = {}
    for name, entry in oracle["floating_materials"].items():
        if name.startswith("sable:"):
            floating[name] = entry["values"]
    for path, values in data.items():
        m = re.fullmatch(r"([a-z_]+)/floating_materials/(.+)\.json", path)
        if m:
            floating[f"{m.group(1)}:{m.group(2)}"] = values

    # --- the Rust table -------------------------------------------------------------------------------------------
    def f(v) -> str:
        return repr(float(v))

    def opt(v) -> str:
        return "None" if v is None else f"Some({f(v)})"

    lines = [
        "//! Generated by tools/airship_physics_data.py from Simulated's and Aeronautics' `data/` (MIT, the player's jar)",
        "//! and Sable's rules and tags as the Cogtopia port's Java oracle captured them (MIT): do not edit by hand.",
        "//! `rules/airship_physics.rs` reads it.",
        "",
        "use super::airship_physics::{BlockData, Floating, Over, What, D};",
        "",
        "/// Whether Sable's own rules and tags (through the Cogtopia oracle) are in the table, or only the mods' own.",
        f"pub const WITH_SABLE: bool = {'false' if mods_only else 'true'};",
        "",
        "const fn o(key: &'static str, value: &'static str, what: What, to: f64) -> Over {",
        "    Over { key, value, what, to }",
        "}",
        "",
        "/// Each block a rule sets something for, sorted by id. A field left out is Sable's default.",
        "pub static BLOCKS: &[BlockData] = &[",
    ]
    whats = {"mass": "What::Mass", "volume": "What::Volume", "floating_scale": "What::FloatingScale"}
    count = 0
    for block in sorted(won):
        if block.split(":")[0] not in KEPT:
            continue
        p = won[block]
        get = lambda k: p.get(k, (0, None, {}))[1]  # noqa: E731
        fields = [f'id: "{block}"']
        for key in ("mass", "volume", "friction", "restitution", "floating_scale"):
            if get(key) is not None:
                fields.append(f"{key}: Some({f(get(key))})")
        if get("fragile"):
            fields.append("fragile: true")
        if get("floating") is not None:
            fields.append(f'floating: Some("{get("floating")}")')
        overs = []
        for key in OVERRIDABLE:
            for cond, value in sorted(p.get(key, (0, None, {}))[2].items()):
                k, v = cond.split("=", 1)
                overs.append(f'o("{k}", "{v}", {whats[key]}, {f(value)})')
        if overs:
            fields.append(f"overrides: &[{', '.join(overs)}]")
        lines.append(f"    BlockData {{ {', '.join(fields)}, ..D }},")
        count += 1
    lines += ["];", "", "/// The floating materials (`floating_materials/*.json`), by id.", "pub static FLOATING: &[Floating] = &["]
    for name in sorted(floating):
        v = floating[name]
        fields = ", ".join(f"{k}: {opt(v.get(k))}" for k in FLOATING_FIELDS)
        flags = ", ".join(f"{k}: {str(bool(v.get(k, False))).lower()}" for k in FLOATING_FLAGS)
        lines.append(f'    Floating {{ id: "{name}", {fields}, {flags} }},')
    lines.append("];")
    text = "\n".join(lines) + "\n"
    if not OUT.exists() or OUT.read_text(encoding="utf-8") != text:
        OUT.write_text(text, encoding="utf-8", newline="\n")
    print(f"{count} blocks, {len(floating)} floating materials -> {OUT.relative_to(ROOT)}"
          + (" (the mods' own rules only)" if mods_only else ""))
    print(f"{len(differ)} differences from the oracle's 1.21.1 / 1.3.0 resolution:")
    for d in differ:
        print("  " + d)
    return 0


COLOURS = ["white", "orange", "magenta", "light_blue", "yellow", "lime", "pink", "gray", "light_gray", "cyan",
           "purple", "blue", "brown", "green", "red", "black"]

if __name__ == "__main__":
    sys.exit(main())
