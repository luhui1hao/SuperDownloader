"""Offline regression tests for the XiaoHongShu image note extractor plugin."""

import importlib.util
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True

from yt_dlp import YoutubeDL
from yt_dlp.utils import ExtractorError


PLUGIN_PATH = (
    Path(__file__).resolve().parents[1]
    / "src-tauri/yt-dlp-plugins/superdownloader/yt_dlp_plugins/extractor"
    / "superdownloader_xiaohongshu.py"
)
spec = importlib.util.spec_from_file_location("superdownloader_xiaohongshu", PLUGIN_PATH)
plugin = importlib.util.module_from_spec(spec)
spec.loader.exec_module(plugin)

NOTE_ID = "6b0ce4b9000000001802b3ed"
NOTE_URL = (
    f"https://www.xiaohongshu.com/discovery/item/{NOTE_ID}"
    "?source=webshare&xhsshare=pc_web&xsec_token=testToken=&xsec_source=pc_share"
)


class XiaoHongShuExtractorTests(unittest.TestCase):
    def setUp(self):
        self.downloader = YoutubeDL({"quiet": True, "no_warnings": True})
        self.addCleanup(self.downloader.close)
        self.extractor = plugin.SuperDownloaderXiaoHongShuIE(self.downloader)

    def _run_with_state(self, state, url=NOTE_URL):
        with patch.object(self.extractor, "_download_webpage", return_value="<html></html>"), \
             patch.object(self.extractor, "_search_json", return_value=state):
            return self.extractor._real_extract(url)

    def test_extracts_single_image_note_and_preserves_xsec_token(self):
        state = {
            "note": {
                "noteDetailMap": {
                    NOTE_ID: {
                        "note": {
                            "type": "normal",
                            "title": "测试图文标题",
                            "desc": "测试正文内容",
                            "user": {"nickname": "测试作者", "userId": "u123"},
                            "imageList": [
                                {
                                    "width": 1076,
                                    "height": 1432,
                                    "urlPre": "http://sns-webpic-qc.xhscdn.com/prv!nd_prv_wlteh_jpg_3",
                                    "urlDefault": "http://sns-webpic-qc.xhscdn.com/dft!nd_dft_wlteh_jpg_3",
                                }
                            ],
                        }
                    }
                }
            }
        }

        info = self._run_with_state(state)
        self.assertEqual(NOTE_ID, info["id"])
        self.assertEqual("image", info["media_type"])
        self.assertEqual("测试图文标题", info["title"])
        self.assertEqual("测试作者", info["uploader"])
        self.assertEqual(NOTE_URL, info["webpage_url"])
        self.assertEqual(1, len(info["formats"]))
        self.assertEqual(
            "https://sns-webpic-qc.xhscdn.com/dft!nd_dft_wlteh_jpg_3",
            info["formats"][0]["url"],
        )
        self.assertEqual("jpg", info["formats"][0]["ext"])
        self.assertEqual(1076, info["formats"][0]["width"])

    def test_extracts_multi_image_carousel_as_playlist(self):
        state = {
            "note": {
                "noteDetailMap": {
                    NOTE_ID: {
                        "note": {
                            "type": "normal",
                            "title": "多图合集",
                            "desc": "合集描述",
                            "user": {"nickname": "作者A", "userId": "u1"},
                            "imageList": [
                                {
                                    "width": 1080,
                                    "height": 1440,
                                    "urlDefault": "http://sns-webpic-qc.xhscdn.com/1!nd_dft_wlteh_webp_3",
                                },
                                {
                                    "width": 1080,
                                    "height": 1440,
                                    "urlDefault": "http://sns-webpic-qc.xhscdn.com/2!nd_dft_wlteh_png_3",
                                },
                            ],
                        }
                    }
                }
            }
        }

        info = self._run_with_state(state)
        self.assertEqual("playlist", info["_type"])
        self.assertEqual(2, len(info["entries"]))
        self.assertEqual("webp", info["entries"][0]["formats"][0]["ext"])
        self.assertEqual("png", info["entries"][1]["formats"][0]["ext"])
        self.assertEqual(NOTE_URL, info["entries"][0]["webpage_url"])

    def test_supports_profile_note_url_pattern(self):
        profile_url = f"https://www.xiaohongshu.com/user/profile/5d983816000000000101abd4/{NOTE_ID}"
        self.assertTrue(plugin.SuperDownloaderXiaoHongShuIE.suitable(profile_url))

    def test_missing_note_requests_cookies_login(self):
        with self.assertRaises(ExtractorError) as raised:
            self._run_with_state({"note": {"noteDetailMap": {}}})
        self.assertIn("--cookies-from-browser", raised.exception.orig_msg)


if __name__ == "__main__":
    unittest.main()
