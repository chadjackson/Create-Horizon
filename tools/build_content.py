"""Stage the package's content: the generated declarations, plus the files it derives from Create's jar.

Create's own art isn't copied: `mod/horizon-mod.toml`'s `[[jar]]` layers `assets/create` from the player's own jar, and
the package's files win over the jar's at the same path. So only what the port changes or makes from Create's files is
written here (refitted block states, the wheels' wood models, Ponder's scenes); the rest is checked to be in the jar and
left to the layer. `prune_jar_copies` then removes whatever the build wrote that the jar already has unchanged, and every
language entry whose text is the jar's, so the package carries none of Create's own files or text."""

import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import shutil
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZipFile

from gen_content import ROOT, generate, write
from gui_assets import import_gui
from ponder_assets import import_ponder
from wheel_woods import WHEEL_WOODS, textures as wheel_textures


CREATE_SHA256 = "ef87fe5709f1ba1f5b8bb20a2925b5afb4669e178fd6d8bf10c167759eefe37a"
PREFIX = "assets/create/"
# What the belt's block entity draws (`BeltRenderer`, `AllPartialModels.BELT_*`).
BELT_MODELS = [f"block/belt/{part}{half}" for part in ("start", "middle", "end")
               for half in ("", "_bottom")] + ["block/belt_pulley"]


def find_models(value, found):
    """Every `create:` model a blockstate or item definition names."""
    if isinstance(value, dict):
        for key, inner in value.items():
            if key == "model" and isinstance(inner, str):
                if inner.startswith("create:"):
                    found.add(inner.removeprefix("create:"))
            else:
                find_models(inner, found)
    elif isinstance(value, list):
        for inner in value:
            find_models(inner, found)


def fit_blockstate(state, declared):
    """Create's blockstate file for a block declared here with only the `declared` state
    properties: variants are kept where every other property (`waterlogged`, `powered`...) is
    `false` or, for one that is never `false`, its first value, and those properties are dropped
    from the keys. A multipart file is passed on as it is."""
    variants = state.get("variants")
    if variants is None:
        return state
    seen = {}
    for key in variants:
        for pair in filter(None, key.split(",")):
            name, _, value = pair.partition("=")
            seen.setdefault(name, []).append(value)
    resting = {name: "false" if "false" in values else values[0]
               for name, values in seen.items() if name not in declared}
    out = {}
    for key, value in variants.items():
        pairs = [pair.partition("=") for pair in filter(None, key.split(","))]
        if any(resting.get(name, v) != v for name, _, v in pairs):
            continue
        out[",".join(f"{name}={v}" for name, _, v in pairs if name in declared)] = value
    return {"variants": out}


def import_assets(jar: ZipFile, content: Path, c, ponder_models=()):
    """Checks that Create's jar has everything the declarations in `c` (gen_content.collect) draw with, and writes the
    files the port changes. The jar's own files reach the game through the `[[jar]]` layer, not the package."""
    entries = set(jar.namelist())

    def copy(name):
        """Create's file `name`, which must be in the jar. It isn't written: the `[[jar]]` layer supplies it."""
        if PREFIX + name not in entries:
            raise SystemExit(f"Create's jar has no {PREFIX}{name}")
        return jar.read(PREFIX + name)

    models = {"block/shaft_half", "block/hand_crank/handle", "block/water_wheel/wheel",
              "block/mechanical_press/head", *BELT_MODELS,
              *(name.removeprefix("create:") for name in c.models), *ponder_models}
    for path in (content / PREFIX / "items").glob("*.json"):
        find_models(json.loads(path.read_text(encoding="utf-8")), models)
    for name, declaration in c.blocks.items():
        path = f"blockstates/{name}.json"
        if name in c.blockstates:
            # A plugin's own mapping: a blockstate file, or a function of Create's (None if
            # Create has none) that answers one.
            custom = c.blockstates[name]
            if callable(custom):
                custom = custom(json.loads(jar.read(PREFIX + path)) if PREFIX + path in entries
                                else None)
            write(content / PREFIX / path, custom)
            find_models(custom, models)
            continue
        state = json.loads(copy(path))
        if name == "belt":
            # Every state draws the empty particle model; the block entity draws the belt.
            variants = state["variants"]
            state = {"variants": {key.replace(",waterlogged=false", ""): value
                                  for key, value in variants.items()
                                  if key.endswith("waterlogged=false")}}
        elif name == "hand_crank":
            variants = state["variants"]
            state = {"variants": {key.split(",")[0]: value for key, value in variants.items()
                                  if key.endswith("waterlogged=false")}}
        elif name == "water_wheel":
            variants = state["variants"]
            state = {"variants": {f"axis={axis}": variants[f"facing={face}"]
                                  for axis, face in {"x": "east", "y": "up", "z": "south"}.items()}}
        elif name not in c.base_blocks and declaration.get("template") == "minecraft:glass":
            # A `block()` declaration has only the states it declares. A block on any other
            # template (a door, a slab, a ladder) has its template's states, as Create's has.
            state = fit_blockstate(state, set(declaration.get("state_properties", {})))
            write(content / PREFIX / path, state)
        if name in ("belt", "hand_crank", "water_wheel"):
            write(content / PREFIX / path, state)
        find_models(state, models)

    copied = set()
    textures = set()
    # The models a plugin writes itself (`FILES`, as `belts_ii.py`'s sprite list) name textures
    # of Create's too.
    for path, value in c.files.items():
        if path.startswith(f"{PREFIX}models/") and isinstance(value, dict):
            textures.update(
                sprite.removeprefix("create:") for sprite in value.get("textures", {}).values()
                if isinstance(sprite, str) and sprite.startswith("create:"))
    while models:
        name = models.pop()
        if name in copied:
            continue
        copied.add(name)
        if f"{PREFIX}models/{name}.json" in c.files:
            continue  # A model a plugin writes itself (`FILES`): its textures are imported above.
        model = json.loads(copy(f"models/{name}.json"))
        if model.get("loader") == "neoforge:obj":
            mesh = PurePosixPath(model["model"].removeprefix("create:"))
            for line in copy(mesh.as_posix()).decode().splitlines():
                if line.startswith("mtllib "):
                    copy(mesh.with_name(line.split()[1]).as_posix())
        parent = model.get("parent", "")
        if parent.startswith("create:"):
            models.add(parent.removeprefix("create:"))
        # An item model's overrides name models too.
        find_models(model.get("overrides", []), models)
        textures.update(
            sprite.removeprefix("create:") for sprite in model.get("textures", {}).values()
            if isinstance(sprite, str) and sprite.startswith("create:")
        )
        # A `neoforge:composite` model's children (the display link, the nixie tube) have
        # textures and parents of their own.
        for child in (model.get("children") or {}).values():
            if not isinstance(child, dict):
                continue
            if child.get("parent", "").startswith("create:"):
                models.add(child["parent"].removeprefix("create:"))
            textures.update(
                sprite.removeprefix("create:") for sprite in child.get("textures", {}).values()
                if isinstance(sprite, str) and sprite.startswith("create:")
            )

    # Create draws a placed wheel in its material, spruce until changed, by swapping the oak template sprites at runtime
    # (WaterWheelRenderer.generateModel, material SPRUCE_PLANKS). Horizon has no such swap: a model of each wheel for every
    # wood (`rules::wheel_material`) names Create's model as its parent and only that wood's sprites, so the geometry stays
    # in Create's jar. The wheel draws the one its `Material` names.
    for base, large in (("water_wheel/wheel", False), ("large_water_wheel/block", True),
                        ("large_water_wheel/block_extension", True)):
        source = content / PREFIX / f"models/block/{base}.json"
        copy(f"models/block/{base}.json")  # Create's: the parent must be in the jar
        for wood, *_ in WHEEL_WOODS:
            write(source.with_name(f"{source.stem}_{wood}.json"),
                  {"parent": f"create:block/{base}", "textures": wheel_textures(wood, large)})

    # Create's sound events (`AllSoundEvents`) and the `.ogg` files they name, so a module may play
    # `create:whistle` and the rest. Events that name vanilla sounds need no file.
    sounds = json.loads(copy("sounds.json"))
    for event in sounds.values():
        for sound in event.get("sounds", []):
            name = sound if isinstance(sound, str) else sound.get("name", "")
            kind = "file" if isinstance(sound, str) else sound.get("type", "file")
            if kind == "file" and name.startswith("create:"):
                copy(f"sounds/{name.removeprefix('create:')}.ogg")

    for sprite in sorted(textures):
        name = f"textures/{sprite}.png"
        copy(name)
        if PREFIX + name + ".mcmeta" in entries:
            copy(name + ".mcmeta")


def same_json(a: bytes, b: bytes) -> bool:
    """Whether two files hold the same JSON value (formatting aside); a file that isn't JSON compares by its bytes."""
    try:
        return json.loads(a) == json.loads(b)
    except ValueError:
        return a == b


def prune_jar_copies(jar: ZipFile, dest: Path):
    """Removes from `dest/assets/create` every file Create's jar has with the same content, and from each language file
    every entry whose text is the jar's: the `[[jar]]` layer supplies them, and the game merges language files entry by
    entry across packs (Horizon `Language::load`). Returns (files removed, entries removed)."""
    entries = set(jar.namelist())
    root = dest / "assets" / "create"
    files = strings = 0
    for path in sorted(p for p in root.rglob("*") if p.is_file()):
        name = PREFIX + path.relative_to(root).as_posix()
        if name not in entries:
            continue
        ours, theirs = path.read_bytes(), jar.read(name)
        if path.parent.name == "lang" and path.suffix == ".json":
            mine, create = json.loads(ours), json.loads(theirs)
            kept = {key: text for key, text in mine.items() if create.get(key) != text}
            strings += len(mine) - len(kept)
            if kept:
                write(path, kept)
            else:
                path.unlink()
                files += 1
        elif same_json(ours, theirs):
            path.unlink()
            files += 1
    for folder in sorted((p for p in root.rglob("*") if p.is_dir()), key=lambda p: len(p.parts), reverse=True):
        if not any(folder.iterdir()):
            folder.rmdir()
    return files, strings


def stage(create_jar: Path, dest: Path, owner=None):
    """Assembles the content's `assets/` and `data/` under `dest`: the generated declarations plus what the port derives
    from Create's own jar. Create's art itself stays in the jar (`[[jar]]` in the manifest). Used by
    tools/stage_package.py to build the package; `dest` is never committed."""
    with create_jar.open("rb") as source:
        if hashlib.file_digest(source, "sha256").hexdigest() != CREATE_SHA256:
            raise SystemExit("Expected the original Create 6.0.10 for Minecraft 1.21.1 (NeoForge) JAR.")
        # Generated into target/, so the committed content/ is left as it is.
        generated = ROOT.parent / "target" / (f"content-check-{owner}" if owner else "package-content") / "content"
        shutil.rmtree(generated, ignore_errors=True)
        collected = generate(generated, owner)
        with ZipFile(source) as jar:
            shutil.rmtree(dest / "assets", ignore_errors=True)
            shutil.rmtree(dest / "data", ignore_errors=True)
            shutil.copytree(generated / "assets", dest / "assets")
            shutil.copytree(generated / "data", dest / "data")
            # The airship stage's namespaces (tools/content_airship.py), committed as they are.
            for kind in ("assets", "data"):
                for namespace in ("simulated", "aeronautics", "offroad"):
                    if (ROOT / kind / namespace).is_dir():
                        shutil.copytree(ROOT / kind / namespace, dest / kind / namespace, dirs_exist_ok=True)
            import_ponder(jar, dest)
            import_gui(jar, dest)
            import_assets(jar, dest, collected)
            files, strings = prune_jar_copies(jar, dest)
            print(f"Left to the [[jar]] layer: {files} files and {strings} language entries identical to Create's")


def main():
    raise SystemExit("The content mod is no longer a package of its own: it is part of the flat package "
                     "(mod/). Run `python tools/stage_package.py` to assemble target/package/ with Create's art.")


if __name__ == "__main__":
    main()
