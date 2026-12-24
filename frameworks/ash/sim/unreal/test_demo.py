"""Scenario test for the deployed plugin copy."""

import tempfile
import unittest
from pathlib import Path

import demo


def write(root: Path, name: str, text: str) -> Path:
    path = root / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    return path


class DeployTest(unittest.TestCase):
    def test_copy_follows_the_source_and_protects_local_work(self):
        with tempfile.TemporaryDirectory() as temporary:
            source = Path(temporary) / "source"
            copy = Path(temporary) / "Plugins" / "AshZenoh"
            neighbor = write(copy.parent, "ImGui/keep.txt", "local")
            write(source, "A.uplugin", "one")
            write(source, "Source/Old/Old.cpp", "old")
            write(source, "Binaries/stale.so", "never copied")

            self.assertEqual(demo.sync(source, copy), (2, 0))
            built = write(copy, "Binaries/built.so", "output")
            library = write(copy, f"{demo.ZENOHC}/lib/Linux/libzenohc.so", "output")
            self.assertEqual(demo.sync(source, copy), (0, 0))

            write(source, "A.uplugin", "two")
            (source / "Source/Old/Old.cpp").unlink()
            self.assertEqual(demo.sync(source, copy), (1, 1))
            self.assertEqual((copy / "A.uplugin").read_text(), "two")
            self.assertFalse((copy / "Source/Old").exists())
            self.assertFalse((copy / "Binaries/stale.so").exists())

            edited = write(copy, "A.uplugin", "edited in the editor")
            added = write(copy, "Content/New.uasset", "new asset")
            with self.assertRaisesRegex(demo.SetupError, r"(?s)A\.uplugin.*New\.uasset"):
                demo.sync(source, copy)
            self.assertEqual(edited.read_text(), "edited in the editor")
            self.assertTrue(added.is_file())
            self.assertEqual(demo.sync(source, copy, force=True), (1, 1))

            for untouched in (neighbor, built, library):
                self.assertTrue(untouched.is_file(), untouched)

    def test_a_link_or_an_unknown_directory_is_not_overwritten(self):
        with tempfile.TemporaryDirectory() as temporary:
            source = Path(temporary) / "source"
            write(source, "A.uplugin", "one")
            link = Path(temporary) / "link"
            link.symlink_to(source)
            with self.assertRaisesRegex(demo.SetupError, "is a link"):
                demo.sync(source, link, force=True)
            manual = Path(temporary) / "manual"
            write(manual, "A.uplugin", "one")
            with self.assertRaisesRegex(demo.SetupError, "not made by this script"):
                demo.sync(source, manual)


if __name__ == "__main__":
    unittest.main()
