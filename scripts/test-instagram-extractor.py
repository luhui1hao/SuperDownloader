"""Offline regression tests; run with the pinned yt-dlp Python package installed."""

import importlib.util
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True

from yt_dlp import YoutubeDL
from yt_dlp.extractor.instagram import _id_to_pk
from yt_dlp.utils import ExtractorError


PLUGIN_PATH = (
    Path(__file__).resolve().parents[1]
    / "src-tauri/yt-dlp-plugins/superdownloader/yt_dlp_plugins/extractor"
    / "superdownloader_instagram.py"
)
spec = importlib.util.spec_from_file_location("superdownloader_instagram", PLUGIN_PATH)
plugin = importlib.util.module_from_spec(spec)
spec.loader.exec_module(plugin)

POST_URL = "https://www.instagram.com/p/DdWYGcgzWjW/"
AUDIENCE_ERROR = (
    "This content isn't available to everyone: "
    "It can't be seen by certain audiences."
)


class InstagramExtractorTests(unittest.TestCase):
    def setUp(self):
        self.downloader = YoutubeDL({"quiet": True, "no_warnings": True})
        self.addCleanup(self.downloader.close)
        self.extractor = plugin.SuperDownloaderInstagramIE(self.downloader)
        self.extractor._can_impersonate = False

    def extract_ruling_error(self, title, description=""):
        # Replay Instagram's accessibility response through the real extractor.
        with patch.object(self.extractor, "_download_json", return_value={
            "status": "ok", "title": title, "description": description,
        }) as download_json:
            with self.assertRaises(ExtractorError) as raised:
                self.extractor._real_extract(POST_URL)
        self.assertIn("/web/get_ruling_for_content/", download_json.call_args.args[0])
        return raised.exception

    def test_anonymous_audience_restriction_offers_cookie_authentication(self):
        error = self.extract_ruling_error(
            "This content isn't available to everyone",
            "It can't be seen by certain audiences.",
        )
        self.assertTrue(error.expected)
        self.assertIn(AUDIENCE_ERROR, error.orig_msg)
        self.assertIn("--cookies-from-browser", error.orig_msg)

    def test_audience_description_alone_offers_cookie_authentication(self):
        error = self.extract_ruling_error("It can't be seen by certain audiences.")
        self.assertIn("--cookies-from-browser", error.orig_msg)

    def test_typographic_apostrophe_offers_cookie_authentication(self):
        error = self.extract_ruling_error("This content isn\u2019t available to everyone")
        self.assertIn("--cookies-from-browser", error.orig_msg)

    def test_unrelated_access_errors_are_preserved(self):
        for title in ("This post was deleted", "This content is not available in your region"):
            with self.subTest(title=title):
                error = self.extract_ruling_error(title)
                self.assertEqual(title, error.orig_msg)

    def test_logged_in_restriction_is_preserved(self):
        self.extractor._set_cookie(".instagram.com", "sessionid", "test-session")
        original_error = ExtractorError(AUDIENCE_ERROR, expected=True)
        with patch.object(self.extractor, "_download_json", side_effect=original_error):
            with self.assertRaises(ExtractorError) as raised:
                self.extractor._real_extract(POST_URL)
        self.assertIs(original_error, raised.exception)

    def test_logged_in_image_still_extracts_the_largest_candidate(self):
        self.extractor._set_cookie(".instagram.com", "sessionid", "test-session")
        product = {
            "pk": "3501125846425499862",
            "image_versions2": {"candidates": [
                {"url": "https://example.com/small.jpg", "width": 320, "height": 320},
                {"url": "https://example.com/original.jpg", "width": 1080, "height": 1080},
            ]},
        }
        with patch.object(self.extractor, "_download_json", return_value={"items": [product]}):
            info = self.extractor._real_extract(POST_URL)
        self.assertEqual("image", info["media_type"])
        self.assertEqual("https://example.com/original.jpg", info["formats"][0]["url"])

    def extract_logged_in_product(self, product, url=POST_URL):
        self.extractor._set_cookie(".instagram.com", "sessionid", "test-session")
        with patch.object(self.extractor, "_download_json", return_value={"items": [product]}):
            return self.extractor._real_extract(url)

    def test_same_author_posts_have_distinct_default_filenames(self):
        template_downloader = YoutubeDL({
            "quiet": True,
            "outtmpl": "%(title)s.%(ext)s",
        })
        self.addCleanup(template_downloader.close)
        filenames = []
        for url in (POST_URL, "https://www.instagram.com/p/DdeHSNizsKc/"):
            post_id = url.rstrip("/").rsplit("/", 1)[-1]
            info = self.extract_logged_in_product({
                "pk": str(_id_to_pk(post_id)),
                "user": {"username": "yingwangigi"},
                "video_versions": [{"url": "https://example.com/video.mp4"}],
            }, url)
            info["ext"] = "mp4"
            filenames.append(template_downloader.prepare_filename(info))
        self.assertNotEqual(*filenames)
        self.assertNotIn("Video by yingwangigi.mp4", filenames)

    def test_explicit_instagram_title_is_preserved(self):
        info = self.extract_logged_in_product({
            "pk": str(_id_to_pk("DdWYGcgzWjW")),
            "title": "My named video",
            "user": {"username": "yingwangigi"},
            "video_versions": [{"url": "https://example.com/video.mp4"}],
        })
        self.assertEqual("My named video", info["title"])

    def test_carousel_fallback_titles_distinguish_posts_and_items(self):
        info = self.extract_logged_in_product({
            "pk": str(_id_to_pk("DdWYGcgzWjW")),
            "user": {"username": "yingwangigi"},
            "carousel_media": [{
                "pk": str(_id_to_pk(item_id)),
                "video_versions": [{"url": "https://example.com/video.mp4"}],
            } for item_id in ("itemOne", "itemTwo")],
        })
        self.assertIn("DdWYGcgzWjW", info["title"])
        titles = [entry["title"] for entry in info["entries"]]
        self.assertEqual(2, len(set(titles)))


if __name__ == "__main__":
    unittest.main()
