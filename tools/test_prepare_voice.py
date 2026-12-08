import hashlib
import importlib.util
from pathlib import Path
import tempfile
import unittest

spec = importlib.util.spec_from_file_location("voice_setup", Path(__file__).with_name("prepare_voice.py"))
setup = importlib.util.module_from_spec(spec)
spec.loader.exec_module(setup)

class VoiceSetup(unittest.TestCase):
    def test_hash_and_cap(self):
        import io
        data = b"abc"
        self.assertEqual(setup.digest_copy(io.BytesIO(data), None, 3), hashlib.sha256(data).hexdigest())
        with self.assertRaises(ValueError):
            setup.digest_copy(io.BytesIO(data), None, 2)
        with self.assertRaises(ValueError):
            setup.digest_copy(io.BytesIO(b""), None, 2)

    def test_install_and_failure_preserve_existing(self):
        original = setup.FILES
        setup.FILES = {name: (16, hashlib.sha256(data).hexdigest()) for name, data in (("model", b"weights"), ("voices/voice", b"voice"))}
        try:
            with tempfile.TemporaryDirectory() as temp:
                root = Path(temp)
                src, target = root / "source", root / "target"
                (src / "voices").mkdir(parents=True)
                (src / "model").write_bytes(b"weights")
                (src / "voices/voice").write_bytes(b"bad")
                with self.assertRaises(ValueError):
                    setup.install(target, src, False)
                self.assertFalse((target / "model").exists())
                (src / "voices/voice").write_bytes(b"voice")
                setup.install(target, src, False)
                self.assertEqual((target / "model").read_bytes(), b"weights")
                self.assertEqual((target / "voices/voice").read_bytes(), b"voice")
                (src / "model").write_bytes(b"wrong")
                setup.install(target, src, False)
                self.assertEqual((target / "model").read_bytes(), b"weights")
        finally:
            setup.FILES = original

if __name__ == "__main__":
    unittest.main()
