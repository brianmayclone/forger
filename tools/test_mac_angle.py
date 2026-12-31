"""Packaging checks with simulated Mach-O metadata on any host."""
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import mac_angle


class Bundling(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.inside = root / "Contents"
        self.binary = self.inside / "MacOS" / "forger"
        self.binary.parent.mkdir(parents=True)
        self.binary.write_bytes(b"Metal scene: ")
        (self.inside / "Resources").mkdir()
        self.libs = root / "angle"
        self.libs.mkdir()
        for name in (*mac_angle.LIBRARIES, "LICENSE", "THIRD_PARTY_NOTICES"):
            (self.libs / name).write_text(name)
        env = patch.dict(os.environ, FORGER_ANGLE=str(self.libs))
        env.start()
        self.addCleanup(env.stop)

    def install(self):
        mac_angle.install("aarch64-apple-darwin", self.inside)

    def test_binary_and_setting_must_match(self):
        self.binary.write_bytes(b"regular build")
        with self.assertRaises(ValueError):
            self.install()
        del os.environ["FORGER_ANGLE"]
        self.install()
        self.binary.write_bytes(b"Metal scene: ")
        with self.assertRaises(ValueError):
            self.install()

    def test_missing_notices(self):
        (self.libs / "THIRD_PARTY_NOTICES").unlink()
        with self.assertRaises(ValueError):
            self.install()

    @patch("subprocess.check_output", return_value="\t/tmp/libOther.dylib (compatibility version 1)\n")
    @patch("subprocess.run")
    def test_unbundled_dependency(self, run, info):
        with self.assertRaises(ValueError):
            self.install()

    @patch("subprocess.check_output", return_value="\t@rpath/libGLESv2.dylib (compatibility version 1)\n")
    @patch("subprocess.run")
    def test_bundle(self, run, info):
        self.install()
        commands = [call.args[0] for call in run.call_args_list]
        self.assertEqual(sum(cmd[0] == "codesign" for cmd in commands), 2)
        self.assertTrue(any("@loader_path/libGLESv2.dylib" in cmd for cmd in commands))
        self.assertTrue((self.inside / "Resources/ANGLE/LICENSE").exists())


if __name__ == "__main__":
    unittest.main()
