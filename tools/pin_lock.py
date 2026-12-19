"""Make mod/Cargo.lock agree with the game's own lock.

`horizon-launcher native-lock mod` resolves the NEWEST registry versions, and the launcher then refuses the build
("game or pinned package proc-macro2 moved or changed its dependency graph") when one of them replaces a version the
game is built with (here: unicode-ident, syn, crc32fast, flate2). This rewrites each package of the registry lock that
the game also has to the game's version, checksum and dependencies, copied from the checkout's Cargo.lock.

    python tools/native_lock.py   (runs native-lock, then this)
    python tools/pin_lock.py [path to the Horizon checkout's Cargo.lock]

Without an argument it reads the lock of a `horizon-latest` checkout above the repository, or of $HORIZON_LATEST.
"""
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


def blocks(text):
    """[(name, version, block text)] of a lock file's [[package]] tables."""
    out = []
    for block in re.split(r"(?m)^\[\[package\]\]\n", text)[1:]:
        name = re.search(r'name = "([^"]+)"', block).group(1)
        version = re.search(r'version = "([^"]+)"', block).group(1)
        out.append((name, version, block))
    return out


def main():
    if len(sys.argv) > 1:
        game_path = Path(sys.argv[1])
    else:
        game_path = None
        for parent in ROOT.parents:
            if (parent / "horizon-latest" / "Cargo.lock").is_file():
                game_path = parent / "horizon-latest" / "Cargo.lock"
                break
        env = os.environ.get("HORIZON_LATEST")
        if game_path is None and env and (Path(env) / "Cargo.lock").is_file():
            game_path = Path(env) / "Cargo.lock"
        if game_path is None:
            sys.exit("no horizon-latest checkout found; pass its Cargo.lock or set HORIZON_LATEST")
    lock_path = ROOT / "mod" / "Cargo.lock"
    text, changed = pin(game_path.read_text(encoding="utf-8"), lock_path.read_text(encoding="utf-8"))
    lock_path.write_text(text, encoding="utf-8", newline="\n")
    print("pinned:", ", ".join(changed) or "nothing to change")


def pin(game_text, text):
    """The mod's lock `text` with the game's versions (`game_text`, the game's Cargo.lock), and what changed."""
    game = {}
    for name, version, block in blocks(game_text):
        game.setdefault(name, []).append((version, block))
    head = text[:text.index("[[package]]")]
    mine = blocks(text)

    def compat(version):
        # Cargo's compatible range: the first non-zero part (0.4.x is not 0.2.x).
        parts = version.split("+")[0].split("-")[0].split(".")
        for i, part in enumerate(parts):
            if part != "0":
                return ".".join(parts[: i + 1])
        return version

    # Each package of the mod's lock becomes the game's version of the same compatible range, when the game has one.
    chosen = []
    changed = []
    for name, version, block in mine:
        same = [(v, b) for v, b in game.get(name, []) if compat(v) == compat(version)]
        if same:
            new_version, new_block = same[0]
            if new_version != version:
                changed.append(f"{name} {version} -> {new_version}")
            chosen.append((name, version, new_version, new_block))
        else:
            chosen.append((name, version, version, block))

    # A package copied from the game needs the game's versions of its own dependencies: zip 9.1.3 takes nix 0.31 where
    # native-lock chose nix 0.32 for zip 9.9.0. A mod package of another range that only game copies depend on is
    # replaced by the game's version (repeated, since a newly copied package brings its own dependencies).
    def game_deps(block):
        found = re.search(r"dependencies = \[\n(.*?)\]", block, re.S)
        out = []
        for entry in re.findall(r'"([^"]+)"', found.group(1)) if found else []:
            words = entry.split()
            versions = [v for v, _ in game.get(words[0], [])]
            version = words[1] if len(words) > 1 else (versions[0] if len(versions) == 1 else None)
            if version in versions:
                out.append((words[0], version))
        return out

    while True:
        from_game = {(n, nv) for n, v, nv, b in chosen if any(gb is b for _, gb in game.get(n, []))}
        wanted = {}
        for n, nv, _, b in [(n, nv, None, b) for n, v, nv, b in chosen if (n, nv) in from_game]:
            for dn, dv in game_deps(b):
                wanted.setdefault(dn, set()).add(dv)
        swapped = False
        for i, (n, v, nv, b) in enumerate(chosen):
            if (n, nv) in from_game or n not in wanted or any(compat(w) == compat(nv) for w in wanted[n]):
                continue
            # Kept only if a package that isn't the game's copy still asks for this range.
            asked = any(
                any(e.split()[0] == n and (len(e.split()) == 1 or compat(e.split()[1]) == compat(nv))
                    for e in re.findall(r'"([^"]+)"', (re.search(r"dependencies = \[\n(.*?)\]", ob, re.S) or [None, ""])[1]))
                for on, ov, onv, ob in chosen if (on, onv) not in from_game and on != n
            )
            if asked:
                continue
            gv = sorted(wanted[n])[0]
            gb = next(blk for ver, blk in game[n] if ver == gv)
            changed.append(f"{n} {nv} -> {gv} (for the game's copies)")
            chosen[i] = (n, v, gv, gb)
            swapped = True
        if not swapped:
            break
    final = {}
    for name, _, new_version, _ in chosen:
        final.setdefault(name, [])
        if new_version not in final[name]:
            final[name].append(new_version)

    def dependency(entry):
        """A dependency line's target in the final lock: `name` when the lock has one version of it, else
        `name version`; None when the lock lacks it (an optional feature of the game's copy)."""
        words = entry.split()
        name = words[0]
        versions = final.get(name)
        if not versions:
            return None
        if len(words) > 1:
            fits = [v for v in versions if compat(v) == compat(words[1])]
            if not fits:
                return None
            version = fits[0]
        elif len(versions) == 1:
            version = versions[0]
        else:
            return None
        return name if len(versions) == 1 else f"{name} {version}"

    def rewrite(block):
        def deps(match):
            out = []
            for entry in re.findall(r'"([^"]+)"', match.group(1)):
                target = dependency(entry)
                if target and target not in out:
                    out.append(target)
            return ("dependencies = [\n" + "".join(f' "{d}",\n' for d in out) + "]\n") if out else ""
        return re.sub(r"dependencies = \[\n(.*?)\]\n?", deps, block, flags=re.S)

    out = []
    seen = set()
    for name, _, new_version, block in chosen:
        if (name, new_version) in seen:
            continue
        seen.add((name, new_version))
        out.append("[[package]]\n" + rewrite(block).rstrip("\n") + "\n")
    return head + "\n".join(out), changed


if __name__ == "__main__":
    main()
