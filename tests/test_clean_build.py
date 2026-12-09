"""GOV-004 build cache cleanup against a fake target directory (cargo itself is never run)."""
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
import clean_build  # noqa: E402


def write(path: Path, size: int) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(b"\0" * size)


class CleanBuildTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.target = Path(self.tmp.name) / "target"
        write(self.target / "debug/incremental/app-1/a.bin", 300)
        write(self.target / "release/incremental/app-2/b.bin", 200)
        write(self.target / "debug/deps/libx.rlib", 100)
        self.cleaned = []

    def tearDown(self):
        self.tmp.cleanup()

    def fake_clean(self, target):
        self.cleaned.append(target)

    def test_removes_incremental_and_keeps_deps_below_threshold(self):
        result = clean_build.clean(self.target, 1000, run_cargo_clean=self.fake_clean)
        self.assertEqual(result["before"], 600)
        self.assertEqual(result["after"], 100)
        self.assertFalse((self.target / "debug/incremental").exists())
        self.assertFalse((self.target / "release/incremental").exists())
        self.assertTrue((self.target / "debug/deps/libx.rlib").exists())
        self.assertEqual(self.cleaned, [])

    def test_runs_cargo_clean_above_threshold(self):
        result = clean_build.clean(self.target, 50, run_cargo_clean=self.fake_clean)
        self.assertEqual(self.cleaned, [self.target])
        self.assertEqual(result["actions"][-1], "cargo clean")

    def test_full_always_runs_cargo_clean(self):
        clean_build.clean(self.target, 10 ** 12, full=True, run_cargo_clean=self.fake_clean)
        self.assertEqual(self.cleaned, [self.target])

    def test_dry_run_changes_nothing(self):
        result = clean_build.clean(self.target, 50, dry_run=True, run_cargo_clean=self.fake_clean)
        self.assertEqual(result["after"], 0)
        self.assertIn("cargo clean", result["actions"])
        self.assertTrue((self.target / "debug/incremental/app-1/a.bin").exists())
        self.assertEqual(self.cleaned, [])

    def test_hard_links_counted_once(self):
        (self.target / "debug/deps/link.rlib").hardlink_to(self.target / "debug/deps/libx.rlib")
        self.assertEqual(clean_build.tree_size(self.target / "debug/deps"), 100)

    def test_missing_target_is_a_no_op(self):
        result = clean_build.clean(Path(self.tmp.name) / "none", 0, run_cargo_clean=self.fake_clean)
        self.assertEqual(result, {"before": 0, "after": 0, "actions": []})
        self.assertEqual(self.cleaned, [])


if __name__ == "__main__":
    unittest.main()
