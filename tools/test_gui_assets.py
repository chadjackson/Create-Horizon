"""Checks the GUI sheet import: `python -m unittest tools/test_gui_assets.py` from the repository root."""

import re
import sys
import tempfile
import unittest
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).parent))

import gui_assets

RULES = Path(__file__).resolve().parent.parent / "mod/src/kinetics/src/rules/gui_textures.rs"
SCREENS = RULES.with_name("gui_textures_screens.rs")


class GuiSheets(unittest.TestCase):
    def test_every_sheet_the_rules_name_is_imported(self):
        text = RULES.read_text(encoding="utf-8")
        named = set()
        for extra in RULES.parent.glob("gui_textures*.rs"):
            t = extra.read_text(encoding="utf-8")
            named |= set(re.findall(r'gui\("([a-z0-9_]+)"', t)) | set(re.findall(r'sprite_name\("([a-z0-9_]+)"\)', t))
        self.assertTrue(named, "no sheets found in gui_textures.rs")
        self.assertEqual(named - set(gui_assets.SHEETS), set())
        # The list in the rules (`SHEETS`) is the same set.
        listed = re.search(r"SHEETS: \[&str; \d+\] = \[(.*?)\]", text, re.S).group(1)
        self.assertEqual(set(re.findall(r'"([a-z0-9_]+)"', listed)), set(gui_assets.SHEETS) - set(gui_assets.SCREEN_SHEETS))

    def test_every_sheet_the_screen_rules_name_is_imported(self):
        text = SCREENS.read_text(encoding="utf-8")
        named = set(re.findall(r'gui\("([a-z0-9_]+)"', text))
        self.assertTrue(named, "no sheets found in gui_textures_screens.rs")
        listed = re.search(r"SCREEN_SHEETS: \[&str; \d+\] = \[(.*?)\]", text).group(1)
        self.assertEqual(set(re.findall(r'"([a-z0-9_]+)"', listed)), set(gui_assets.SCREEN_SHEETS))
        self.assertEqual(named, set(gui_assets.SCREEN_SHEETS))
        self.assertEqual(named - set(gui_assets.SHEETS), set())

    def test_the_sheets_are_checked_in_the_jar_and_not_packaged(self):
        raw = BytesIO()
        with ZipFile(raw, "w") as jar:
            for name in gui_assets.SHEETS:
                jar.writestr(f"assets/create/textures/gui/{name}.png", name.encode())
        with ZipFile(BytesIO(raw.getvalue())) as jar, tempfile.TemporaryDirectory() as dest:
            checked = gui_assets.import_gui(jar, Path(dest))
            self.assertEqual(checked, list(gui_assets.SHEETS))
            # Create's art reaches the game through the manifest's `[[jar]]` layer, never the package.
            self.assertEqual(list(Path(dest).rglob("*")), [])

    def test_a_jar_without_a_sheet_is_refused(self):
        raw = BytesIO()
        with ZipFile(raw, "w") as jar:
            for name in gui_assets.SHEETS[1:]:
                jar.writestr(f"assets/create/textures/gui/{name}.png", name.encode())
        with ZipFile(BytesIO(raw.getvalue())) as jar, tempfile.TemporaryDirectory() as dest:
            with self.assertRaises(SystemExit) as refused:
                gui_assets.import_gui(jar, Path(dest))
            self.assertIn(gui_assets.SHEETS[0], str(refused.exception))

if __name__ == "__main__":
    unittest.main()
