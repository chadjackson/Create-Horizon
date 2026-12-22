"""Make a private resource pack of Create Aeronautics', Create Simulated's and Create Offroad's own art from a player's
copy of the Aeronautics jar, so the airship blocks look like theirs, and turn it on in an instance.

    python tools/aeronautics_art.py <create-aeronautics-bundled-1.21.1-1.3.3.jar> <instance folder>
    python tools/aeronautics_art.py <the jar> --out <folder> [--create-jar <create-1.21.1-6.0.10.jar>]

The first form writes the pack into `<instance>/resourcepacks/aeronautics-art` and turns it on in `options.txt`. The
second only writes the pack into `<folder>` and checks it (nothing is turned on anywhere): give it Create's jar, which
the game layers from the player's own copy too, to check the models and textures the mods borrow from Create.

The art is All Rights Reserved (the jar's LICENSE.md): it stays on the player's computer. Nothing here is committed or
packaged. The mod's package carries placeholders; this pack sits above them. The jar's code is never read: only
`assets/aeronautics/`, `assets/simulated/` and `assets/offroad/` of its three bundled jars.

What is taken, and what is checked before anything is written:

- every block state file, model (with the tires' OBJ models and their `.mtl` files: Horizon's model loader reads
  `neoforge:obj` itself, so they are copied as they are), texture and language file of the three namespaces;
- a mod block state file whose states don't match the port's block (a property or value the port's block doesn't have,
  or a state of the port's block no variant covers) is left out, so that block keeps its placeholder; the check says so;
- every block and item of the port (`content/assets/<ns>/blockstates`, `items`) is matched to its art: its block state
  file, or its item model (the port's item model names the block's model, which the pack replaces, where the mod has
  no item model of its own, as for the dyed Symmetric Sails);
- every model, parent, texture and OBJ material the pack's files name must be in the pack, in the port's own content,
  in Create's jar (`create:`) or in vanilla (`minecraft:`, not checked);
- the Ponder scenes' structures (`ponder/`): the port's Ponder library plays its own storyboards for the three mods on
  them (`mod/src/ponder/airship.rs`); without the pack those scenes aren't listed.
"""
import hashlib
import io
import json
import sys
from itertools import product
from pathlib import Path
from zipfile import ZipFile

PACK = "aeronautics-art"
NAMESPACES = ("aeronautics", "simulated", "offroad")
# The bundled jars (META-INF/jarjar/<prefix>...): their art only.
INNER = ("dev.eriksonn.aeronautics.", "dev.simulated_team.simulated.", "dev.ryanhcode.offroad.")
# `ponder/`: the Ponder scenes' structure files, which the port's storyboards (`rules/ponder_airship`) are played on.
PARTS = ("blockstates/", "models/", "textures/", "lang/", "ponder/")
CONTENT = Path(__file__).resolve().parent.parent / "content"
# Models every game has without a file.
BUILTIN = {"minecraft:builtin/generated", "minecraft:builtin/entity", "builtin/generated", "builtin/entity"}


def read_art(jar: Path) -> dict:
    """The art files of the three namespaces: {"assets/<ns>/...": bytes}."""
    files = {}
    with ZipFile(jar) as outer:
        inner_names = [n for n in outer.namelist()
                       if n.startswith("META-INF/jarjar/") and n.endswith(".jar")
                       and n.split("/")[-1].startswith(INNER)]
        if len(inner_names) != len(INNER):
            raise SystemExit(f"{jar} is not the bundled Aeronautics jar (found {inner_names})")
        for inner_name in inner_names:
            with ZipFile(io.BytesIO(outer.read(inner_name))) as inner:
                for entry in inner.namelist():
                    parts = entry.split("/", 2)
                    if entry.endswith("/") or len(parts) < 3 or parts[0] != "assets" or parts[1] not in NAMESPACES:
                        continue
                    if parts[2].startswith(PARTS):
                        files[entry] = inner.read(entry)
    return files


def read_create(jar):
    """Create's model and texture names, from its jar (None: not checked)."""
    if jar is None:
        return None
    with ZipFile(jar) as z:
        return {n for n in z.namelist() if n.startswith("assets/create/") and not n.endswith("/")}


def loc(name: str, default_ns="minecraft"):
    """`ns:path` of a resource name."""
    if ":" in name:
        ns, path = name.split(":", 1)
    else:
        ns, path = default_ns, name
    return ns, path


# --- the port's blocks -------------------------------------------------------------------------------------------

def port_states(ns: str, name: str):
    """The port block's state properties: {name: [values]}; None when the port declares none it knows."""
    path = CONTENT / "data" / ns / "horizon" / "block" / f"{name}.json"
    if not path.is_file():
        return None
    declared = json.loads(path.read_text(encoding="utf-8")).get("state_properties", {})
    props = {}
    for key, spec in declared.items():
        if spec.get("type") == "boolean":
            props[key] = ["true", "false"]
        elif spec.get("type") == "enum":
            props[key] = [str(v) for v in spec["values"]]
        elif spec.get("type") in ("int", "integer"):
            props[key] = [str(v) for v in range(int(spec.get("min", 0)), int(spec.get("max", 15)) + 1)]
        else:
            return None
    return props


def condition_matches(condition: dict, state: dict) -> bool:
    if "OR" in condition:
        return any(condition_matches(c, state) for c in condition["OR"])
    if "AND" in condition:
        return all(condition_matches(c, state) for c in condition["AND"])
    for key, want in condition.items():
        wanted = str(want).lower().split("|") if isinstance(want, bool) else str(want).split("|")
        if key not in state or state[key] not in wanted:
            return False
    return True


def used_properties(blockstate: dict) -> dict:
    """{property: {values}} a block state file names."""
    used = {}

    def walk(condition):
        for key, want in condition.items():
            if key in ("OR", "AND"):
                for c in want:
                    walk(c)
            else:
                values = str(want).lower().split("|") if isinstance(want, bool) else str(want).split("|")
                used.setdefault(key, set()).update(values)

    if "variants" in blockstate:
        for key in blockstate["variants"]:
            for pair in filter(None, key.split(",")):
                prop, _, value = pair.partition("=")
                used.setdefault(prop, set()).add(value)
    for part in blockstate.get("multipart", []):
        if "when" in part:
            walk(part["when"])
    return used


def state_mismatch(blockstate: dict, props: dict):
    """Why the mod's block state file doesn't fit the port's block, or None when it does."""
    for prop, values in used_properties(blockstate).items():
        if prop not in props:
            return f"its states name `{prop}`, which the port's block doesn't have"
        extra = sorted(values - set(props[prop]))
        if extra:
            return f"`{prop}` takes {extra} there, which the port's block doesn't"
    keys = list(props)
    for combo in product(*(props[k] for k in keys)):
        state = dict(zip(keys, combo))
        if "variants" in blockstate:
            covered = any(all(state.get(p) == v for p, _, v in (pair.partition("=") for pair in key.split(",") if pair))
                          for key in blockstate["variants"])
        else:
            covered = any("when" not in part or condition_matches(part["when"], state)
                          for part in blockstate.get("multipart", []))
        if not covered:
            return f"no variant draws the port's state {state}"
    return None


# The two axes a face spans.
FACE_AXES = {"north": (0, 1), "south": (0, 1), "east": (2, 1), "west": (2, 1), "up": (0, 2), "down": (0, 2)}


def flat(element: dict, face: str) -> bool:
    """Whether `face` of a model element has no area (a side of a flat element)."""
    a, b = FACE_AXES.get(face, (0, 1))
    lo, hi = element.get("from", [0, 0, 0]), element.get("to", [16, 16, 16])
    return lo[a] == hi[a] or lo[b] == hi[b]


def models_of(blockstate: dict):
    """The model names a block state file names."""
    entries = []
    for value in blockstate.get("variants", {}).values():
        entries.extend(value if isinstance(value, list) else [value])
    for part in blockstate.get("multipart", []):
        apply = part.get("apply", [])
        entries.extend(apply if isinstance(apply, list) else [apply])
    return [e["model"] for e in entries if isinstance(e, dict) and "model" in e]


# --- the pack ----------------------------------------------------------------------------------------------------

class Pack:
    def __init__(self, files: dict, create_files):
        self.files = files
        self.create = create_files
        self.problems = []
        self.borrowed = {"create": set(), "minecraft": set()}

    def has(self, ns: str, rel: str) -> str:
        """Where `assets/<ns>/<rel>` comes from: 'pack', 'port', 'create', 'vanilla', or '' when nowhere."""
        entry = f"assets/{ns}/{rel}"
        if entry in self.files:
            return "pack"
        if (CONTENT / "assets" / ns / rel).is_file():
            return "port"
        if ns == "create":
            if self.create is None or entry in self.create:
                self.borrowed["create"].add(rel)
                return "create"
            return ""
        if ns == "minecraft":
            self.borrowed["minecraft"].add(rel)
            return "vanilla"
        return ""

    def model_json(self, ns, path):
        entry = f"assets/{ns}/models/{path}.json"
        if entry in self.files:
            return json.loads(self.files[entry])
        port = CONTENT / "assets" / ns / "models" / f"{path}.json"
        if port.is_file():
            return json.loads(port.read_text(encoding="utf-8"))
        return None

    def check_model(self, name: str, owner: str, seen: set):
        """`name` and its parents resolve, and every texture they name, once their variables are filled."""
        if name in BUILTIN or name in seen:
            return
        seen.add(name)
        chain = []
        current = name
        while current and current not in BUILTIN:
            ns, path = loc(current)
            if not self.has(ns, f"models/{path}.json"):
                self.problems.append(f"{owner}: model {ns}:{path} is missing")
                return
            model = self.model_json(ns, path)
            if model is None:  # vanilla or Create: not read here
                break
            chain.append((ns, model))
            current = model.get("parent")
            if len(chain) > 32:
                self.problems.append(f"{owner}: model {name} has a parent loop")
                return
        textures = {}
        for _, model in reversed(chain):
            textures.update(model.get("textures", {}))

        def resolve(value, depth=0):
            while isinstance(value, str) and value.startswith("#") and depth < 16:
                value = textures.get(value[1:])
                depth += 1
            return value

        for key, value in textures.items():
            target = resolve(value)
            if target is None:
                continue  # a variable no element uses may stay open, as in vanilla's templates
            if isinstance(target, dict):  # `{"sprite": ...}`
                target = target.get("sprite")
            ns, path = loc(target)
            if not self.has(ns, f"textures/{path}.png"):
                self.problems.append(f"{owner}: texture {ns}:{path} (#{key} of {name}) is missing")
        for _, model in chain:
            for element in model.get("elements", []):
                for face, spec in element.get("faces", {}).items():
                    ref = spec.get("texture", "")
                    if flat(element, face):
                        continue  # no area, nothing drawn (the mods leave `#missing` on such edges)
                    if ref.startswith("#") and resolve(ref) is None:
                        self.problems.append(f"{owner}: {name} draws {face} with {ref}, which no texture fills")
            if model.get("loader") == "neoforge:obj":
                self.check_obj(model, resolve, owner, name)

    def check_obj(self, model, resolve, owner, name):
        ns, rel = loc(model.get("model", ""))
        entry = f"assets/{ns}/{rel}"
        if entry not in self.files:
            self.problems.append(f"{owner}: {name}'s OBJ model {ns}:{rel} is missing")
            return
        folder = rel.rsplit("/", 1)[0]
        for line in self.files[entry].decode("utf-8", "replace").splitlines():
            if not line.startswith("mtllib "):
                continue
            mtl = f"assets/{ns}/{folder}/{line.split(None, 1)[1].strip()}"
            if mtl not in self.files:
                self.problems.append(f"{owner}: {name}'s material file {mtl} is missing")
                continue
            for m in self.files[mtl].decode("utf-8", "replace").splitlines():
                if m.startswith("map_Kd "):
                    ref = m.split(None, 1)[1].strip()
                    target = resolve(ref) if ref.startswith("#") else ref
                    if target is None:
                        self.problems.append(f"{owner}: {name}'s material names {ref}, which no texture fills")
                    elif isinstance(target, str):
                        tns, tpath = loc(target)
                        if not self.has(tns, f"textures/{tpath}.png"):
                            self.problems.append(f"{owner}: texture {tns}:{tpath} of {name}'s material is missing")


def build(files: dict, create_files):
    """Check the art against the port and decide what goes in the pack. Returns (files to write, report lines, problems)."""
    pack = Pack(files, create_files)
    report = []
    left_out = set()
    for ns in NAMESPACES:
        blocks = sorted(p.stem for p in (CONTENT / "assets" / ns / "blockstates").glob("*.json"))
        items = sorted(p.stem for p in (CONTENT / "assets" / ns / "items").glob("*.json"))
        placeholders = []
        for name in blocks:
            entry = f"assets/{ns}/blockstates/{name}.json"
            if entry not in files:
                placeholders.append(name)
                continue
            props = port_states(ns, name)
            blockstate = json.loads(files[entry])
            why = state_mismatch(blockstate, props) if props is not None else None
            if why:
                left_out.add(entry)
                report.append(f"  {ns}:{name}: the mod's block states left out ({why}); its placeholder stays")
                continue
            for model in models_of(blockstate):
                pack.check_model(model if ":" in model else f"minecraft:{model}", f"{ns}:{name}", set())
        item_art = 0
        for name in items:
            own = f"assets/{ns}/models/item/{name}.json"
            if own in files:
                pack.check_model(f"{ns}:item/{name}", f"item {ns}:{name}", set())
                item_art += 1
                continue
            port_model = pack.model_json(ns, f"item/{name}")
            parent = port_model.get("parent") if port_model else None
            if parent:
                pns, ppath = loc(parent)
                if f"assets/{pns}/models/{ppath}.json" in files:
                    pack.check_model(parent, f"item {ns}:{name}", set())
                    item_art += 1
                    continue
            if name not in placeholders:
                pack.problems.append(f"item {ns}:{name}: no art for it in the jar")
        report.append(f"{ns}: {len(blocks) - len(placeholders)} of {len(blocks)} blocks and {item_art} of "
                      f"{len(items)} items get the mod's art" + (f"; placeholders only: {', '.join(placeholders)}"
                                                                 if placeholders else ""))
    # The tires the Wheel Mount draws (`rules::offroad::tire_model`): models of their own, not items' or blocks'.
    for tire in ("small_tire", "tire", "large_tire", "monstrous_tire"):
        pack.check_model(f"offroad:item/{tire}/{tire}", f"the mount's {tire}", set())
    # What a tied rope shows (`rules::airship_draw`): the strand, a connector's knot, a winch's coil.
    for model in ("rope/rope", "rope_connector/knot", "rope_winch/rope_coil"):
        pack.check_model(f"simulated:block/{model}", f"a tied rope's {model}", set())
    out = {entry: data for entry, data in files.items() if entry not in left_out}
    if pack.borrowed["create"]:
        checked = "checked in Create's jar" if create_files is not None else "not checked: no --create-jar"
        report.append(f"borrowed from Create: {len(pack.borrowed['create'])} files ({checked})")
    if pack.borrowed["minecraft"]:
        report.append(f"borrowed from vanilla: {len(pack.borrowed['minecraft'])} files (not checked)")
    return out, report, sorted(set(pack.problems))


def write_pack(out_dir: Path, files: dict):
    for entry, data in files.items():
        target = out_dir / entry
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
    (out_dir / "pack.mcmeta").write_text(json.dumps({"pack": {
        "description": "Create Aeronautics' own art, from your copy of its jar (not for redistribution)",
        "pack_format": 97, "min_format": [97, 0], "max_format": [999, 0]}}, indent=2), encoding="utf-8")


def turn_on(instance: Path):
    options = instance / "options.txt"
    lines = options.read_text(encoding="utf-8").splitlines()
    for i, line in enumerate(lines):
        if line.startswith("resourcePacks:"):
            packs = json.loads(line.split(":", 1)[1] or "[]")
            if f"file/{PACK}" not in packs:
                packs.append(f"file/{PACK}")
            lines[i] = "resourcePacks:" + json.dumps(packs, separators=(",", ":"))
            break
    else:
        lines.append(f'resourcePacks:["file/{PACK}"]')
    options.write_text("\n".join(lines) + "\n", encoding="utf-8")
    return options


def main(argv):
    args = list(argv)
    create_jar = None
    if "--create-jar" in args:
        i = args.index("--create-jar")
        create_jar = Path(args[i + 1])
        del args[i:i + 2]
    out_only = "--out" in args
    if out_only:
        args.remove("--out")
    if len(args) != 2:
        raise SystemExit(__doc__)
    jar, target = Path(args[0]), Path(args[1])
    if not out_only and not (target / "options.txt").is_file():
        raise SystemExit(f"{target} is not an instance folder (no options.txt)")
    print(f"jar sha512 {hashlib.sha512(jar.read_bytes()).hexdigest()[:16]}...")
    files, report, problems = build(read_art(jar), read_create(create_jar))
    print("\n".join(report))
    if problems:
        print(f"{len(problems)} problem(s):")
        print("\n".join(f"  {p}" for p in problems))
    out_dir = target if out_only else target / "resourcepacks" / PACK
    write_pack(out_dir, files)
    print(f"wrote {len(files)} files to {out_dir}")
    if not out_only:
        print(f"turned the pack on in {turn_on(target)}")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
