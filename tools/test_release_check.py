"""Checks tools/release_check.py: `python -m unittest tools/test_release_check.py` from the repository root."""

import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

import release_check

ROOT = Path(__file__).resolve().parent.parent


class ReleaseCheck(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root)
        (self.root / "mod").mkdir()
        shutil.copy(ROOT / "mod" / "horizon-mod.toml", self.root / "mod")
        for name in ("install.ps1", "install.sh"):
            shutil.copy(ROOT / name, self.root / name)
        # The tag the installers default to now, so the tree as it is passes once the notes exist.
        self.tag = release_check.DEFAULTS["install.sh"][0].search((ROOT / "install.sh").read_text(encoding="utf-8")).group(1)

    def write_notes(self, tag, text="Notes.\n"):
        path = release_check.notes_path(self.root, tag)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def test_the_installers_agree_with_the_pin(self):
        self.write_notes(self.tag)
        self.assertEqual(release_check.problems(self.root, self.tag), [])

    def test_missing_or_empty_notes_are_refused(self):
        self.assertTrue(any("release notes" in p for p in release_check.problems(self.root, self.tag)))
        self.write_notes(self.tag, "  \n")
        self.assertTrue(any("release notes" in p for p in release_check.problems(self.root, self.tag)))

    def test_a_tag_the_installers_do_not_default_to_is_refused(self):
        self.write_notes("v9.9.9")
        found = release_check.problems(self.root, "v9.9.9")
        self.assertEqual(sorted(p.split(":")[0] for p in found), ["install.ps1", "install.sh"])

    def test_an_installer_on_another_nightly_is_refused(self):
        self.write_notes(self.tag)
        path = self.root / "install.sh"
        text = path.read_text(encoding="utf-8")
        path.write_text(text.replace('HORIZON="nightly-2026-12-06-11cd443"', 'HORIZON="nightly-2026-11-22-f1bb66f"'),
                        encoding="utf-8")
        found = release_check.problems(self.root, self.tag)
        self.assertEqual(len(found), 1)
        self.assertIn("install.sh: installs nightly-2026-11-22-f1bb66f", found[0])

    def test_tag_shapes(self):
        for good in ("v0.1.0", "v0.1.0-beta4", "v1.2.3-rc.1"):
            self.assertRegex(good, release_check.TAG)
        for bad in ("0.1.0", "v0.1", "v0.1.0-", "release-1", "v0.1.0 beta"):
            self.assertNotRegex(bad, release_check.TAG)


if __name__ == "__main__":
    unittest.main()
