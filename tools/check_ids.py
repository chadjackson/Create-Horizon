#!/usr/bin/env python3
"""Check that every `create:` id our Rust code names is one Create 6.0.10 has.

The ids come from `oracle/results/inventory.json`, which the oracle writes (`oracle/run.py`): every registry entry
and every tag in Create's namespace. Ids Create or the port use outside the registries (a bogey size, a network
channel) are listed with their reason in `tools/ids_outside_registries.txt`.

A string literal `"create:<path>"` in a `.rs` file under `mod/src/` counts, except:

- model and texture ids (`create:block/...`, `create:item/...`, `create:entity/...`), which name resources, not
  registry entries;
- the start of an id the code completes, which ends in `_`, `-` or `/` (`"create:netherite_"`);
- test code: the `tests/` folders, and a file's text after its first `#[cfg(test)]`, where made-up ids are how a
  test checks that unknown blocks are refused.

    python tools/check_ids.py

Exit 0 when every id is known and every listed one is still named, 1 otherwise.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
INVENTORY = REPO / "oracle" / "results" / "inventory.json"
OUTSIDE = REPO / "tools" / "ids_outside_registries.txt"
ID = re.compile(r'"(create:[a-z0-9_./-]*[a-z0-9])"')
RESOURCE_PREFIXES = ("create:block/", "create:item/", "create:entity/", "create:gui/")


def inventory_ids() -> set[str]:
    inventory = json.loads(INVENTORY.read_text(encoding="utf-8"))
    entries = {entry for ids in inventory["registries"].values() for entry in ids}
    tags = {tag for ids in inventory["tags"].values() for tag in ids}
    return entries | tags


def outside_ids() -> set[str]:
    lines = (line.split("#", 1)[0].strip() for line in OUTSIDE.read_text(encoding="utf-8").splitlines())
    return {line for line in lines if line}


def named_ids() -> list[tuple[str, int, str]]:
    """Every id our code names, with its file and line."""
    named = []
    for path in sorted((REPO / "mod" / "src").rglob("*.rs")):
        relative = path.relative_to(REPO).as_posix()
        if "/tests/" in f"/{relative}" or "/target/" in f"/{relative}":
            continue
        text = path.read_text(encoding="utf-8").split("#[cfg(test)]", 1)[0]
        for number, line in enumerate(text.splitlines(), 1):
            for match in ID.finditer(line):
                if not match.group(1).startswith(RESOURCE_PREFIXES):
                    named.append((relative, number, match.group(1)))
    return named


def main() -> int:
    known = inventory_ids()
    outside = outside_ids()
    named = named_ids()
    problems = [
        f"{relative}:{number}: {name} is not one of Create 6.0.10's registry entries or tags"
        for relative, number, name in named
        if name not in known and name not in outside
    ]
    used = {name for _, _, name in named}
    problems += [
        f"{OUTSIDE.relative_to(REPO).as_posix()}: {name} is listed but no code names it"
        for name in sorted(outside - used)
    ]
    problems += [
        f"{OUTSIDE.relative_to(REPO).as_posix()}: {name} is listed but Create has it"
        for name in sorted(outside & known)
    ]
    for line in problems:
        print(line)
    if problems:
        return 1
    print(f"all {len(used)} create: ids in src/ are known: {len(used - outside)} from the inventory, "
          f"{len(used & outside)} listed in {OUTSIDE.name}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
