"""Replay transient YouTube TLS errors through the real extractor call site."""

import importlib.util
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True

from yt_dlp import YoutubeDL
from yt_dlp.extractor.youtube import YoutubeIE
from yt_dlp.utils import ExtractorError


PLUGIN = (Path(__file__).resolve().parents[1]
          / "src-tauri/yt-dlp-plugins/superdownloader/yt_dlp_plugins/extractor/superdownloader_youtube.py")
Extractor = YoutubeIE
if PLUGIN.is_file():
    spec = importlib.util.spec_from_file_location("superdownloader_youtube", PLUGIN)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    Extractor = module.SuperDownloaderYoutubeIE

URL = "https://www.youtube.com/shorts/bwHzz59JLRc"
TLS_ERROR = (
    "Unable to download API page: EOF occurred in violation of protocol (_ssl.c:1007) "
    "(caused by SSLError('EOF occurred in violation of protocol (_ssl.c:1007)'))"
)
INFO = {"id": "bwHzz59JLRc", "title": "Fixture", "formats": [{"format_id": "18"}]}


class YoutubeTlsTests(unittest.TestCase):
    def setUp(self):
        self.downloader = YoutubeDL({"quiet": True, "no_warnings": True})
        self.addCleanup(self.downloader.close)
        self.extractor = Extractor(self.downloader)
        self.sleep = patch.object(self.extractor, "_sleep").start()
        self.addCleanup(patch.stopall)

    def test_retries_the_recorded_api_eof_and_returns_media(self):
        with patch.object(YoutubeIE, "_real_extract", side_effect=[ExtractorError(TLS_ERROR), INFO]) as extract:
            self.assertEqual(self.extractor._real_extract(URL), INFO)
        self.assertEqual(extract.call_count, 2)
        self.sleep.assert_called_once_with(1, "bwHzz59JLRc")

    def test_persistent_tls_error_stops_after_three_attempts(self):
        original = ExtractorError(TLS_ERROR)
        with patch.object(YoutubeIE, "_real_extract", side_effect=original) as extract:
            with self.assertRaises(ExtractorError) as caught:
                self.extractor._real_extract(URL)
        self.assertIs(caught.exception, original)
        self.assertEqual(extract.call_count, 3)
        self.assertEqual([call.args[0] for call in self.sleep.call_args_list], [1, 2])

    def test_does_not_retry_authentication_drm_certificate_or_unavailable_errors(self):
        for message in (
            "Sign in to confirm your age", "This video is DRM protected",
            "Video unavailable", "HTTP Error 403: Forbidden",
            "CERTIFICATE_VERIFY_FAILED: certificate verify failed",
        ):
            with self.subTest(message=message):
                original = ExtractorError(message, expected=True)
                with patch.object(YoutubeIE, "_real_extract", side_effect=original) as extract:
                    with self.assertRaises(ExtractorError) as caught:
                        self.extractor._real_extract(URL)
                self.assertIs(caught.exception, original)
                extract.assert_called_once_with(URL)
        self.sleep.assert_not_called()

    def test_success_does_not_sleep_or_repeat_extraction(self):
        with patch.object(YoutubeIE, "_real_extract", return_value=INFO) as extract:
            self.assertEqual(self.extractor._real_extract(URL), INFO)
        extract.assert_called_once_with(URL)
        self.sleep.assert_not_called()


if __name__ == "__main__":
    unittest.main()
