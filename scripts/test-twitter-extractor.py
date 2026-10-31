"""Replay X access responses through the real yt-dlp extractor, without network."""

import importlib.util
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True

from yt_dlp import YoutubeDL
from yt_dlp.extractor.twitter import TwitterIE
from yt_dlp.utils import ExtractorError


PLUGIN = (Path(__file__).resolve().parents[1]
          / "src-tauri/yt-dlp-plugins/superdownloader/yt_dlp_plugins/extractor/superdownloader_twitter.py")
Extractor = TwitterIE
if PLUGIN.is_file():
    spec = importlib.util.spec_from_file_location("superdownloader_twitter", PLUGIN)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    Extractor = module.SuperDownloaderTwitterIE

URL = "https://x.com/SBK10453131/status/2115308720179851414"


class TwitterAccessTests(unittest.TestCase):
    def setUp(self):
        self.downloader = YoutubeDL({"quiet": True, "no_warnings": True})
        self.addCleanup(self.downloader.close)
        self.extractor = Extractor(self.downloader)

    def error_for(self, result):
        with patch.object(self.extractor, "_call_graphql_api", return_value={
            "tweetResult": {"result": result},
        }):
            with self.assertRaises(ExtractorError) as caught:
                self.extractor._real_extract(URL)
        return caught.exception

    def test_anonymous_bare_tombstone_offers_login_instead_of_no_video(self):
        error = self.error_for({"__typename": "TweetTombstone"})
        self.assertIn("--cookies", error.orig_msg)
        self.assertNotIn("No video", error.orig_msg)

    def test_authenticated_bare_tombstone_reports_unavailable(self):
        self.extractor._set_cookie(".x.com", "auth_token", "fixture")
        error = self.error_for({"__typename": "TweetTombstone"})
        self.assertIn("unavailable", error.orig_msg.lower())
        self.assertNotIn("--cookies", error.orig_msg)
        self.assertNotIn("No video", error.orig_msg)

    def test_explicit_deletion_reason_is_preserved(self):
        error = self.error_for({
            "__typename": "TweetTombstone",
            "tombstone": {"text": {"text": "This Post was deleted. Learn more"}},
        })
        self.assertIn("This Post was deleted", error.orig_msg)
        self.assertNotIn("--cookies", error.orig_msg)

    def test_normal_tweet_without_video_keeps_original_error(self):
        error = self.error_for({"__typename": "Tweet", "legacy": {"full_text": "Just text"}})
        self.assertIn("No video could be found", error.orig_msg)

    def test_normal_video_metadata_is_preserved(self):
        info = self.extractor._graphql_to_legacy({"tweetResult": {"result": {
            "__typename": "Tweet", "legacy": {"full_text": "Video", "id_str": "123"},
        }}}, "123")
        self.assertEqual(info["full_text"], "Video")


if __name__ == "__main__":
    unittest.main()
