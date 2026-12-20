"""Offline regression tests for the Windows transient file-lock retry plugin."""

import os
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True

from yt_dlp import YoutubeDL
from yt_dlp.globals import plugin_dirs


PLUGINS = Path(__file__).resolve().parents[1] / "src-tauri/yt-dlp-plugins"


def make_win_error(winerror, message="file in use"):
    err = PermissionError(13, message)
    err.winerror = winerror
    return err


class WindowsFsRetryPluginTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        plugin_dirs.value = [str(PLUGINS)]
        # Trigger yt-dlp plugin loading just like normal execution.
        with YoutubeDL({"quiet": True, "no_warnings": True}):
            pass

    def test_plugin_module_is_loaded(self):
        self.assertIn(
            "yt_dlp_plugins.extractor.superdownloader_win_fs",
            sys.modules,
        )

    def test_retries_transient_winerror_32_then_succeeds(self):
        module = sys.modules["yt_dlp_plugins.extractor.superdownloader_win_fs"]
        calls = []

        def flaky_replace(src, dst):
            calls.append((src, dst))
            if len(calls) <= 2:
                raise make_win_error(32, "The process cannot access the file")
            return None

        wrapped = module.wrap_windows_fs_op(flaky_replace, delays=(0.01, 0.02, 0.03))
        sleeps = []
        with patch.object(module.time, "sleep", side_effect=sleeps.append):
            wrapped("video.temp.mkv", "video.mkv")

        self.assertEqual(3, len(calls))
        self.assertEqual([0.01, 0.02], sleeps)

    def test_does_not_retry_non_lock_errors(self):
        module = sys.modules["yt_dlp_plugins.extractor.superdownloader_win_fs"]
        calls = []

        def missing_file(src, dst):
            calls.append((src, dst))
            raise FileNotFoundError(2, "No such file")

        wrapped = module.wrap_windows_fs_op(missing_file, delays=(0.01, 0.02))
        with patch.object(module.time, "sleep") as mock_sleep:
            with self.assertRaises(FileNotFoundError):
                wrapped("missing.temp.mkv", "missing.mkv")

        self.assertEqual(1, len(calls))
        mock_sleep.assert_not_called()

    def test_exhausting_retries_reraises_original_error(self):
        module = sys.modules["yt_dlp_plugins.extractor.superdownloader_win_fs"]
        calls = []

        def always_locked(src, dst):
            calls.append((src, dst))
            raise make_win_error(32, "Still locked")

        wrapped = module.wrap_windows_fs_op(always_locked, delays=(0.01, 0.02))
        sleeps = []
        with patch.object(module.time, "sleep", side_effect=sleeps.append):
            with self.assertRaises(PermissionError) as raised:
                wrapped("video.temp.mkv", "video.mkv")

        self.assertEqual(32, getattr(raised.exception, "winerror", None))
        self.assertEqual(3, len(calls))
        self.assertEqual([0.01, 0.02], sleeps)

    def test_windows_os_replace_is_wrapped_when_running_on_nt(self):
        if os.name != "nt":
            self.skipTest("Windows-only assertion")
        self.assertTrue(getattr(os.replace, "_superdownloader_win_fs_wrapped", False))
        self.assertTrue(getattr(os.rename, "_superdownloader_win_fs_wrapped", False))
        self.assertTrue(getattr(os.remove, "_superdownloader_win_fs_wrapped", False))
        self.assertTrue(getattr(os.unlink, "_superdownloader_win_fs_wrapped", False))


if __name__ == "__main__":
    unittest.main()
