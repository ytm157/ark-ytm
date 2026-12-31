"""Run with python -m unittest discover -s tools/ark_ytm -p test_build_cache.py."""
import os
from pathlib import Path
import sys
import tempfile
import unittest

from build_cache import plan, trim


class CacheTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.target = Path(temp.name).resolve()
        self.debug = self.target / "debug"
        self.debug.mkdir()
        self.packages = {"arke-app"}

    def session(self, order, crate="arke_app", suffix="finished"):
        folder = self.debug / "incremental" / f"{crate}-{order:013d}"
        data = folder / f"s-id-{suffix}" / "dep-graph.bin"
        data.parent.mkdir(parents=True)
        data.write_bytes(b"x" * 32)
        for item in (data, data.parent, folder):
            os.utime(item, (order + 1000000000,) * 2)
        return folder

    def test_budget_retains_recent_variants_and_skips_unrelated_data(self):
        self.session(0, "other")
        self.session(1, suffix="working")
        sessions = [self.session(i) for i in range(2, 7)]
        self.assertEqual(list(plan(self.debug, self.packages, 160)), [])
        self.assertEqual(list(plan(self.debug, self.packages, 128)), sessions[:1])
        self.assertEqual(list(plan(self.debug, self.packages, 0)), sessions[:2])

    def test_build_targets_are_kept_separately(self):
        for i, kind in enumerate(["lib", "test-lib", "lib"]):
            folder = self.debug / "build" / "arke-app" / f"{i:016x}"
            marker = folder / "fingerprint" / f"{kind}-arke_app.json"
            marker.parent.mkdir(parents=True)
            marker.write_bytes(b"{}")
            for item in (marker, marker.parent, folder):
                os.utime(item, (i + 1000000000,) * 2)
        self.assertEqual(list(plan(self.debug, self.packages, 0)), [folder.parent / ("0" * 16)])

    @unittest.skipUnless(sys.platform == "win32", "Cargo's Windows build locks")
    def test_concurrent_build_and_unrelated_files_are_safe(self):
        import msvcrt
        sessions = [self.session(i) for i in range(4)]
        other = self.session(5, "other")
        data = self.debug / "data" / "settings.json"
        data.parent.mkdir()
        data.write_bytes(b"{}")
        lock = self.debug / ".cargo-build-lock"
        (self.debug / ".cargo-artifact-lock").touch()
        with lock.open("w+b") as handle:
            msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
            trim(self.target, self.packages, 0)
            self.assertTrue(sessions[0].exists())
        trim(self.target, self.packages, 0)
        self.assertFalse(sessions[0].exists())
        self.assertTrue(all(s.exists() for s in sessions[1:]))
        self.assertTrue(other.exists())
        self.assertEqual(data.read_bytes(), b"{}")
