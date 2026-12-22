"""Checks tools/check_provenance.py: `python -m unittest tools/test_check_provenance.py` from the repository root."""

import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).parent))

import check_provenance

MODEL = b'{"parent": "block/cube_all", "textures": {"all": "create:block/andesite_casing"}}'
TEXTURE = b"\x89PNG\r\n\x1a\n" + bytes(range(64))


class Provenance(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir)
        self.jar = self.dir / "create.jar"
        with ZipFile(self.jar, "w") as z:
            z.writestr("assets/create/models/block/casing.json", MODEL)
            z.writestr("assets/create/textures/block/casing.png", TEXTURE)
            z.writestr("assets/create/lang/empty.json", b"{}")
            z.writestr("data/create/recipe/casing.json", b'{"type": "minecraft:crafting_shaped", "x": 1}')

    def hmod(self, files):
        path = self.dir / "create_rs.hmod"
        with ZipFile(path, "w") as z:
            for name, data in files.items():
                z.writestr(name, data)
        return path

    def check(self, package):
        return check_provenance.copies(check_provenance.package_files(package),
                                       check_provenance.jar_assets(self.jar))

    def test_a_copy_is_found_under_any_path(self):
        package = self.hmod({"assets/create/models/block/casing.json": MODEL,
                             "assets/create_rs/textures/moved.png": TEXTURE})
        self.assertEqual(self.check(package), [
            ("assets/create/models/block/casing.json", "assets/create/models/block/casing.json"),
            ("assets/create_rs/textures/moved.png", "assets/create/textures/block/casing.png"),
        ])

    def test_derived_files_tiny_files_and_data_pass(self):
        package = self.hmod({"assets/create/models/block/casing.json": MODEL.replace(b"cube_all", b"cube_column"),
                             "assets/create/lang/empty.json": b"{}",
                             "data/create/recipe/casing.json": b'{"type": "minecraft:crafting_shaped", "x": 1}',
                             "src/lib.rs": TEXTURE})
        self.assertEqual(self.check(package), [])

    def test_a_staged_folder_reads_like_the_package(self):
        folder = self.dir / "package"
        (folder / "assets" / "create" / "textures").mkdir(parents=True)
        (folder / "assets" / "create" / "textures" / "casing.png").write_bytes(TEXTURE)
        (folder / "src").mkdir()
        (folder / "src" / "copy.png").write_bytes(TEXTURE)
        self.assertEqual(self.check(folder), [("assets/create/textures/casing.png", "assets/create/textures/block/casing.png")])


if __name__ == "__main__":
    unittest.main()
