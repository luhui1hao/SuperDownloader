"""Replay X responses through the real yt-dlp extractor, without network."""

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


def make_photo(media_id, url, width=1280, height=3808):
    return {
        "id_str": media_id,
        "type": "photo",
        "media_url_https": url,
        "original_info": {"width": width, "height": height},
        "sizes": {"large": {"w": 688, "h": 2048}},
    }


def make_video(media_id="9001"):
    return {
        "id_str": media_id,
        "type": "video",
        "media_url_https": "https://pbs.twimg.com/ext_tw_video_thumb/9001/pu/img/thumb.jpg",
        "video_info": {
            "duration_millis": 5000,
            "variants": [{
                "bitrate": 832000,
                "content_type": "video/mp4",
                "url": "https://video.twimg.com/ext_tw_video/9001/pu/vid/720x1280/clip.mp4",
            }],
        },
    }


def make_tweet_result(full_text, media=None, urls=None, quoted_media=None, uploader="Glitter Gal", screen_name="GlitterPixely"):
    legacy = {
        "id_str": "2126336692827070811",
        "full_text": full_text,
        "entities": {"urls": urls or []},
    }
    if media is not None:
        legacy["extended_entities"] = {"media": media}
    result = {
        "__typename": "Tweet",
        "core": {
            "user_results": {
                "result": {
                    "__typename": "User",
                    "legacy": {
                        "name": uploader,
                        "screen_name": screen_name,
                        "id_str": "1847507019227365376",
                    },
                }
            }
        },
        "legacy": legacy,
    }
    if quoted_media is not None:
        result["quoted_status_result"] = {
            "result": {
                "__typename": "Tweet",
                "legacy": {
                    "id_str": "2126000000000000000",
                    "full_text": "Quoted post",
                    "extended_entities": {"media": quoted_media},
                },
            }
        }
    return result


class TwitterAccessTests(unittest.TestCase):
    def setUp(self):
        self.downloader = YoutubeDL({"quiet": True, "no_warnings": True})
        self.addCleanup(self.downloader.close)
        self.extractor = Extractor(self.downloader)

    def extract_for(self, result, url=URL, ydl_opts=None):
        extractor = self.extractor
        if ydl_opts is not None:
            downloader = YoutubeDL({"quiet": True, "no_warnings": True, **ydl_opts})
            self.addCleanup(downloader.close)
            extractor = Extractor(downloader)
        with patch.object(extractor, "_call_graphql_api", return_value={
            "tweetResult": {"result": result},
        }):
            return extractor._real_extract(url)

    def error_for(self, result, url=URL):
        with patch.object(self.extractor, "_call_graphql_api", return_value={
            "tweetResult": {"result": result},
        }):
            with self.assertRaises(ExtractorError) as caught:
                self.extractor._real_extract(url)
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

    def test_single_photo_tweet_extracts_original_resolution_image(self):
        tweet_url = "https://x.com/GlitterPixely/status/2126336692827070811"
        result = self.extract_for(
            make_tweet_result(
                "Single render https://t.co/abc",
                media=[make_photo("101", "https://pbs.twimg.com/media/SingleImg.jpg", 2048, 1536)],
            ),
            url=tweet_url,
        )
        self.assertNotEqual(result.get("_type"), "playlist")
        self.assertEqual(result["id"], "101")
        self.assertEqual(result["display_id"], "2126336692827070811")
        self.assertEqual(result["media_type"], "image")
        self.assertEqual(result["title"], "Glitter Gal - Single render")
        self.assertNotIn("playlist_index", result)
        self.assertEqual(len(result["formats"]), 1)
        fmt = result["formats"][0]
        self.assertEqual(fmt["format_id"], "image")
        self.assertEqual(fmt["format_note"], "image")
        self.assertEqual(fmt["url"], "https://pbs.twimg.com/media/SingleImg.jpg?name=orig")
        self.assertEqual(fmt["ext"], "jpg")
        self.assertEqual(fmt["width"], 2048)
        self.assertEqual(fmt["height"], 1536)

    def test_multi_photo_tweet_extracts_image_playlist(self):
        tweet_url = "https://x.com/GlitterPixely/status/2126336692827070811?a=7UGrwHEi_nSnRsvNbFQ&s=20"
        photos = [
            make_photo(f"20{i}", f"https://pbs.twimg.com/media/Photo{i}.jpg")
            for i in range(1, 10)
        ]
        result = self.extract_for(
            make_tweet_result(
                "Back to these ✨\n\nRaw Midjourney output. https://t.co/wgkeRdUPKA",
                media=photos,
            ),
            url=tweet_url,
        )
        self.assertEqual(result["_type"], "playlist")
        self.assertEqual(result["id"], "2126336692827070811")
        self.assertEqual(result["title"], "Glitter Gal - Back to these ✨  Raw Midjourney output.")
        entries = list(result["entries"])
        self.assertEqual(len(entries), 9)
        for idx, entry in enumerate(entries, 1):
            self.assertEqual(entry["id"], f"20{idx}")
            self.assertEqual(entry["playlist_index"], idx)
            self.assertEqual(entry["media_type"], "image")
            self.assertEqual(entry["webpage_url"], tweet_url)
            self.assertEqual(entry["title"], result["title"])
            self.assertEqual(entry["formats"][0]["url"], f"https://pbs.twimg.com/media/Photo{idx}.jpg?name=orig")

    def test_photo_tweet_with_query_format_and_no_caption_text(self):
        tweet_url = "https://x.com/GlitterPixely/status/2126336692827070811"
        result = self.extract_for(
            make_tweet_result(
                "https://t.co/onlypic",
                media=[make_photo("301", "https://pbs.twimg.com/media/OnlyPic?format=png&name=small")],
            ),
            url=tweet_url,
        )
        self.assertEqual(result["title"], "Glitter Gal - 2126336692827070811")
        self.assertEqual(result["formats"][0]["ext"], "png")
        self.assertIn("name=orig", result["formats"][0]["url"])

    def test_photo_tweet_with_external_link_prefers_native_photos(self):
        tweet_url = "https://x.com/GlitterPixely/status/2126336692827070811"
        result = self.extract_for(
            make_tweet_result(
                "Guide at https://t.co/blog https://t.co/pic",
                media=[make_photo("401", "https://pbs.twimg.com/media/Guide.jpg")],
                urls=[{"expanded_url": "https://example.com/blog"}],
            ),
            url=tweet_url,
        )
        self.assertEqual(result["media_type"], "image")
        self.assertEqual(result["formats"][0]["url"], "https://pbs.twimg.com/media/Guide.jpg?name=orig")

    def test_quote_tweet_without_outer_media_extracts_quoted_photos(self):
        tweet_url = "https://x.com/GlitterPixely/status/2126336692827070811"
        result = self.extract_for(
            make_tweet_result(
                "Look at these!",
                quoted_media=[
                    make_photo("501", "https://pbs.twimg.com/media/Quoted1.jpg"),
                    make_photo("502", "https://pbs.twimg.com/media/Quoted2.jpg"),
                ],
            ),
            url=tweet_url,
        )
        self.assertEqual(result["_type"], "playlist")
        self.assertEqual(len(list(result["entries"])), 2)

    def test_mixed_media_tweet_keeps_video_for_status_url_and_extracts_photo_for_photo_url(self):
        mixed = make_tweet_result(
            "Video and photo https://t.co/mixed",
            media=[make_video("9001"), make_photo("602", "https://pbs.twimg.com/media/MixedPhoto.jpg")],
        )
        video_result = self.extract_for(
            mixed,
            url="https://x.com/GlitterPixely/status/2126336692827070811",
        )
        self.assertEqual(video_result["id"], "9001")
        self.assertNotEqual(video_result.get("media_type"), "image")

        for ydl_opts in ({}, {"noplaylist": True}):
            photo_result = self.extract_for(
                mixed,
                url="https://x.com/GlitterPixely/status/2126336692827070811/photo/2",
                ydl_opts=ydl_opts,
            )
            self.assertEqual(photo_result["id"], "602")
            self.assertEqual(photo_result["media_type"], "image")
            self.assertEqual(
                photo_result["formats"][0]["url"],
                "https://pbs.twimg.com/media/MixedPhoto.jpg?name=orig",
            )


if __name__ == "__main__":
    unittest.main()
