"""Make a private resource pack of Create Aeronautics' and Create Simulated's own art from a player's copy of the
Aeronautics jar, so the blocks of the airship stage look like theirs, and turn it on in an instance.

    python tools/aeronautics_art.py <create-aeronautics-bundled-1.21.1-1.3.3.jar> <instance folder>

The art is All Rights Reserved (the jar's LICENSE.md): it stays on the player's computer. Nothing here is committed or
packaged, and the pack is written only into the instance given. The mod's package carries placeholders; this pack sits
above them. The jar's code is never read: only `assets/aeronautics/`, `assets/simulated/` and `assets/offroad/` of its bundled
jars. The Ponder scenes' structures (`ponder/`) and texts in the pack are what the port's Ponder library plays its own
storyboards for the three mods on (`mod/src/ponder/airship.rs`); without the pack those scenes aren't listed.
"""
import hashlib
import io
import json
import sys
from pathlib import Path
from zipfile import ZipFile

PACK = "aeronautics-art"
# Each bundled jar, its namespace and the parts of its assets the pack takes. `ponder/` is the Ponder scenes' structure
# files, which the port's storyboards (`rules/ponder_airship`) are played on; Offroad gives only its text and those,
# its blocks' art staying the port's own.
FULL = ("blockstates/", "models/", "textures/", "lang/", "ponder/")
INNER = (("META-INF/jarjar/dev.eriksonn.aeronautics.aeronautics-neoforge-1.21.1-1.3.3.jar", "aeronautics", FULL),
         ("META-INF/jarjar/dev.simulated_team.simulated.simulated-neoforge-1.21.1-1.3.3.jar", "simulated", FULL),
         ("META-INF/jarjar/dev.ryanhcode.offroad.offroad-neoforge-1.21.1-1.3.3.jar", "offroad", ("lang/", "ponder/")))


def main():
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    jar, instance = Path(sys.argv[1]), Path(sys.argv[2])
    if not (instance / "options.txt").is_file():
        raise SystemExit(f"{instance} is not an instance folder (no options.txt)")
    digest = hashlib.sha512(jar.read_bytes()).hexdigest()
    print(f"jar sha512 {digest[:16]}...")
    out = instance / "resourcepacks" / PACK
    files = 0
    with ZipFile(jar) as outer:
        for inner_name, namespace, parts in INNER:
            with ZipFile(io.BytesIO(outer.read(inner_name))) as inner:
                for entry in inner.namelist():
                    if entry.endswith("/") or not entry.startswith(f"assets/{namespace}/"):
                        continue
                    rest = entry.split("/", 2)[2]
                    if not rest.startswith(parts):
                        continue
                    target = out / entry
                    target.parent.mkdir(parents=True, exist_ok=True)
                    target.write_bytes(inner.read(entry))
                    files += 1
    (out / "pack.mcmeta").write_text(json.dumps({"pack": {
        "description": "Create Aeronautics' own art, from your copy of its jar (not for redistribution)",
        "pack_format": 97, "min_format": [97, 0], "max_format": [999, 0]}}, indent=2), encoding="utf-8")
    options = instance / "options.txt"
    lines = options.read_text(encoding="utf-8").splitlines()
    want = f'"file/{PACK}"'
    for i, line in enumerate(lines):
        if line.startswith("resourcePacks:"):
            packs = json.loads(line.split(":", 1)[1] or "[]")
            if f"file/{PACK}" not in packs:
                packs.append(f"file/{PACK}")
            lines[i] = "resourcePacks:" + json.dumps(packs, separators=(",", ":"))
            break
    else:
        lines.append("resourcePacks:[" + want + "]")
    options.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"wrote {files} files to {out} and turned the pack on in {options}")


if __name__ == "__main__":
    main()
