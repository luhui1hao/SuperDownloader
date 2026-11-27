"""Replay the reported Reddit share link through yt-dlp without network."""

import io
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True

from yt_dlp import YoutubeDL
from yt_dlp.globals import plugin_dirs
from yt_dlp.networking.common import Response
from yt_dlp.networking.exceptions import HTTPError
from yt_dlp.utils import DownloadError


PLUGINS = Path(__file__).resolve().parents[1] / "src-tauri/yt-dlp-plugins"
SHARE_URL = "https://www.reddit.com/r/BeAmazed/s/hZqJzJnDfF"
POST_PATH = "r/BeAmazed/comments/1y5j1ew"
POST_URL = f"https://www.reddit.com/{POST_PATH}/whitebooted_racket_tail_hummingbird/"
VIDEO_URL = "https://v.redd.it/fixture/DASH_720.mp4"


class RedditShareTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        plugin_dirs.value = [str(PLUGINS)]

    def test_blocked_share_link_offers_cookie_retry(self):
        with YoutubeDL({"quiet": True}) as downloader:
            denied = Response(io.BytesIO(), SHARE_URL, {}, status=403)
            with patch.object(downloader, "urlopen", side_effect=HTTPError(denied)):
                with self.assertRaisesRegex(DownloadError, "Reddit blocked access.*--cookies"):
                    downloader.extract_info(SHARE_URL, download=False)

    def test_cookie_retry_resolves_post_and_downloads_its_media(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            cookies = folder / "reddit-browser-cookies.txt"
            cookies.write_text(
                "# Netscape HTTP Cookie File\n"
                ".reddit.com\tTRUE\t/\tTRUE\t0\treddit_session\tfixture-session\n"
            )
            output = folder / "video.mp4"
            options = {
                "quiet": True,
                "no_warnings": True,
                "noprogress": True,
                "cookiefile": str(cookies),
                "outtmpl": str(output),
                "format": "fallback",
            }
            payload = b"fixture-video"
            post = {"data": {"children": [{"data": {
                "url": "https://v.redd.it/fixture",
                "title": "White-booted racket tail hummingbird",
                "secure_media": {"reddit_video": {"fallback_url": VIDEO_URL, "height": 1280}},
            }}]}}

            with YoutubeDL(options) as downloader:
                def respond(request):
                    url = request.url
                    if url in {SHARE_URL, f"https://www.reddit.com/{POST_PATH}/.json"}:
                        session = downloader.cookiejar.get_cookies_for_url(url)
                        self.assertTrue(any(c.name == "reddit_session" for c in session))
                    if url == SHARE_URL:
                        return Response(io.BytesIO(), POST_URL, {})
                    if url == f"https://www.reddit.com/{POST_PATH}/.json":
                        return Response(io.BytesIO(json.dumps([post]).encode()), url, {})
                    if url == VIDEO_URL:
                        return Response(io.BytesIO(payload), url, {"Content-Length": str(len(payload))})
                    raise HTTPError(Response(io.BytesIO(), url, {}, status=404))

                with patch.object(downloader, "urlopen", side_effect=respond):
                    result = downloader.extract_info(SHARE_URL, download=False)
                    self.assertEqual(result["webpage_url"], POST_URL)
                    downloader.download([result["webpage_url"]])
            self.assertEqual(output.read_bytes(), payload)

    def test_non_post_redirect_is_rejected(self):
        with YoutubeDL({"quiet": True}) as downloader:
            redirected = Response(io.BytesIO(), "https://www.reddit.com/login/", {})
            with patch.object(downloader, "urlopen", return_value=redirected):
                with self.assertRaisesRegex(DownloadError, "did not resolve to a post"):
                    downloader.extract_info(SHARE_URL, download=False)


if __name__ == "__main__":
    unittest.main()
