"""Refuse a package that carries Create's own art: no file under `assets/` may be byte-identical to one in Create's jar.

    python tools/check_provenance.py <create_rs.hmod or a staged package folder> <create jar>

Create's assets (models, textures, sounds, language text, Ponder scenes) are All Rights Reserved (AGENTS.md,
"Create's art"); the `[[jar]]` layer gives players the art from their own jar. Files the port derives or changes
differ from the jar's and pass. Create's data (`data/`: recipes, loot tables, tags) is MIT, like its code, and isn't
checked. Files are compared by content, wherever they sit in either archive, so a copy under another path is found
too. It prints each copy (and how many in all) and exits 1 if there is any.
"""
import hashlib
import sys
from pathlib import Path
from zipfile import ZipFile

# Files this small are generic (`{}`, an empty lang file) and say nothing about where they came from.
MIN_SIZE = 16


def package_files(path: Path) -> dict[str, bytes]:
    """{path inside the package: bytes} of every file under assets/, from a .hmod (zip) or a staged folder."""
    if path.is_dir():
        return {p.relative_to(path).as_posix(): p.read_bytes()
                for p in (path / "assets").rglob("*") if p.is_file()}
    with ZipFile(path) as z:
        return {n: z.read(n) for n in z.namelist() if n.startswith("assets/") and not n.endswith("/")}


def jar_assets(jar: Path) -> dict[str, str]:
    """{sha256: one path} of every file under assets/ in Create's jar."""
    with ZipFile(jar) as z:
        return {hashlib.sha256(z.read(n)).hexdigest(): n
                for n in z.namelist() if n.startswith("assets/") and not n.endswith("/")}


def copies(package: dict[str, bytes], jar: dict[str, str]) -> list[tuple[str, str]]:
    """[(path in the package, path in the jar)] for each package file whose bytes are a jar asset's."""
    found = []
    for name, data in sorted(package.items()):
        if len(data) < MIN_SIZE:
            continue
        origin = jar.get(hashlib.sha256(data).hexdigest())
        if origin is not None:
            found.append((name, origin))
    return found


def main() -> int:
    if len(sys.argv) != 3:
        sys.exit("usage: python tools/check_provenance.py <create_rs.hmod or package folder> <create jar>")
    package, jar = Path(sys.argv[1]), Path(sys.argv[2])
    files = package_files(package)
    found = copies(files, jar_assets(jar))
    for name, origin in found[:50]:
        print(f"{name} is a copy of the jar's {origin}")
    if len(found) > 50:
        print(f"... and {len(found) - 50} more")
    if found:
        print(f"{len(found)} of the package's {len(files)} asset files are Create's own: the package must not carry them")
        return 1
    print(f"none of the package's {len(files)} asset files is a copy of Create's")
    return 0


if __name__ == "__main__":
    sys.exit(main())
