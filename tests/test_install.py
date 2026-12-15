"""Unit tests for the installer, independent of Holonix."""
import importlib.util
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec=importlib.util.spec_from_file_location("facility_install",Path(__file__).resolve().parents[1]/"integration/install.py")
install=importlib.util.module_from_spec(spec)
spec.loader.exec_module(install)


class InstallTests(unittest.TestCase):
    def test_success(self):
        with tempfile.TemporaryDirectory() as root:
            p=Path(root)/"mod.rs"; p.write_bytes(b"before")
            q=Path(root)/"new"/"fixture.rs"
            install.apply_writes({p:b"after",q:b"fixture"})
            self.assertEqual(p.read_bytes(),b"after")
            self.assertEqual(q.read_bytes(),b"fixture")

    def test_rollback_on_second_write_failure(self):
        with tempfile.TemporaryDirectory() as root:
            p=Path(root)/"mod.rs"; p.write_bytes(b"before")
            q=Path(root)/"new"/"fixture.rs"
            actual=install.replace_file
            def failing(target,data,mode):
                if target==q:
                    raise OSError("injected failure")
                return actual(target,data,mode)
            with patch.object(install,"replace_file",side_effect=failing):
                with self.assertRaisesRegex(OSError,"injected failure"):
                    install.apply_writes({p:b"after",q:b"fixture"})
            self.assertEqual(p.read_bytes(),b"before")
            self.assertFalse(q.exists())
            self.assertFalse(q.parent.exists())

    def test_wrong_library_pin_refused(self):
        with tempfile.TemporaryDirectory() as root:
            app=Path(root); sub=app/"smart_agreement_library"
            sub.mkdir(); (sub/".git").touch()
            with patch.object(install,"git",side_effect=[install.PIN,"wrong"]):
                with self.assertRaisesRegex(ValueError,"expected smart_agreement_library"):
                    install.verify_checkout(app)

    def test_dirty_checkout_refused(self):
        with tempfile.TemporaryDirectory() as root:
            app=Path(root); sub=app/"smart_agreement_library"
            sub.mkdir(); (sub/".git").touch()
            with patch.object(install,"git",side_effect=[install.PIN,install.LIBRARY_PIN," M file"]):
                with self.assertRaisesRegex(ValueError,"must be clean"):
                    install.verify_checkout(app)
