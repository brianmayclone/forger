"""Offline checks for the desktop soundtrack staging step."""
import hashlib
import io
import os
from pathlib import Path
import secrets
import subprocess
import tempfile
import unittest
from unittest.mock import patch
import zipfile

import fetch_music
import fetch_voices


class MusicPackage(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        root = Path(scratch.name)
        (root / "tools").mkdir()
        for module in (fetch_music, fetch_voices):
            self.enterContext(patch.object(module, "ROOT", root))
        self.enterContext(patch.dict(os.environ, FORGER_MUSIC="", FORGER_MUSIC_KEY=""))
        self.fetch = self.enterContext(patch("urllib.request.urlopen"))
        self.source = root / "source"
        self.source.mkdir()
        self.target = root / "data/music"
        self.outer = root / "tools/music.bin.sha256"
        self.inner = root / "tools/music.sha256"
        self.recordings = {"menu.ogg": b"test data", "LICENSE.txt": b"example"}
        self.inner.write_text("".join(
            f"{hashlib.sha256(data).hexdigest()}  {name}\n"
            for name, data in self.recordings.items()
        ))
        for name, data in self.recordings.items():
            (self.source / name).write_bytes(data)

    def test_local_then_no_key(self):
        os.environ["FORGER_MUSIC"] = str(self.source)
        fetch_music.main()
        self.assertEqual((self.target / "menu.ogg").read_bytes(), b"test data")
        os.environ["FORGER_MUSIC"] = ""
        fetch_music.main()
        self.assertFalse(self.target.exists())
        self.fetch.assert_not_called()

    def test_encrypted_and_both_checksums(self):
        os.environ["FORGER_MUSIC_KEY"] = secrets.token_hex(32)
        memory = io.BytesIO()
        with zipfile.ZipFile(memory, "w") as archive:
            for name, data in self.recordings.items():
                archive.writestr(name, data)
            archive.writestr("extra", b"do not stage")
        payload = subprocess.check_output(
            [os.environ.get("OPENSSL", "openssl"), "enc", "-aes-256-cbc", "-pbkdf2",
             "-iter", "200000", "-salt", "-pass", "env:FORGER_MUSIC_KEY"],
            input=memory.getvalue(),
        )
        self.outer.write_text(hashlib.sha256(payload).hexdigest())
        self.fetch.side_effect = [io.BytesIO(blob) for blob in (payload + b"x", payload, payload)]
        with self.assertRaisesRegex(SystemExit, "music.bin"):
            fetch_music.main()
        self.assertFalse(self.target.exists())
        fetch_music.main()
        self.assertEqual({f.name: f.read_bytes() for f in self.target.iterdir()}, self.recordings)
        self.inner.write_text("0" * 64 + self.inner.read_text()[64:])
        with self.assertRaisesRegex(SystemExit, "menu.ogg"):
            fetch_music.main()
        self.assertEqual((self.target / "menu.ogg").read_bytes(), b"test data")


if __name__ == "__main__":
    unittest.main()
