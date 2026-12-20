"""Check that a release tag matches the tree it tags, before the release workflow publishes anything.

    python tools/release_check.py v0.1.0-beta4

A release (AGENTS.md, "Releases") bumps the manifest's version, points both installers' default tag at the new tag
and writes its notes. This checks that all of it happened, so a tag can't publish a package the installers don't
install or a build the installers don't pick:
- the tag is `v<major>.<minor>.<patch>` with an optional `-<pre-release>` (`v0.1.0-beta4`);
- `install.ps1` and `install.sh` default to this tag;
- both installers name the Horizon nightly of the manifest's pin (`[native] horizon`);
- `docs/releases/<tag>.md` has the release notes.
It prints each problem and exits 1 if there is any.
"""
import os
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TAG = re.compile(r"^v\d+\.\d+\.\d+(-[0-9A-Za-z.]+)?$")
# The installers' defaults: `[string]$Release = "v…"` and `$Horizon = "nightly-…"` in install.ps1,
# `RELEASE="v…"` and `HORIZON="nightly-…"` in install.sh.
DEFAULTS = {
    "install.ps1": (re.compile(r'^\s*\[string\]\$Release = "([^"]+)"', re.M), re.compile(r'^\$Horizon = "([^"]+)"', re.M)),
    "install.sh": (re.compile(r'^RELEASE="([^"]+)"', re.M), re.compile(r'^HORIZON="([^"]+)"', re.M)),
}


def notes_path(root: Path, tag: str) -> Path:
    return root / "docs" / "releases" / f"{tag}.md"


def problems(root: Path, tag: str) -> list[str]:
    found = []
    if not TAG.match(tag):
        found.append(f"tag {tag!r} is not v<major>.<minor>.<patch>[-<pre-release>]")
    pin = tomllib.loads((root / "mod" / "horizon-mod.toml").read_text(encoding="utf-8"))["native"]["horizon"]
    for name, (release_re, horizon_re) in DEFAULTS.items():
        text = (root / name).read_text(encoding="utf-8")
        release, horizon = release_re.search(text), horizon_re.search(text)
        if release is None:
            found.append(f"{name}: no default release tag found")
        elif release.group(1) != tag:
            found.append(f"{name}: defaults to {release.group(1)}, not {tag}")
        if horizon is None:
            found.append(f"{name}: no Horizon nightly found")
        elif not pin.startswith(horizon.group(1).rsplit("-", 1)[-1]):
            found.append(f"{name}: installs {horizon.group(1)}, but the manifest pins Horizon {pin[:7]}")
    notes = notes_path(root, tag)
    if not notes.is_file() or not notes.read_text(encoding="utf-8").strip():
        found.append(f"no release notes: write {notes.relative_to(root).as_posix()}")
    return found


def main() -> int:
    if len(sys.argv) != 2:
        sys.exit("usage: python tools/release_check.py <tag>")
    found = problems(ROOT, sys.argv[1])
    for problem in found:
        print(f"::error::{problem}" if "GITHUB_ACTIONS" in os.environ else problem)
    if not found:
        print(f"{sys.argv[1]}: installers, pin and notes agree")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
