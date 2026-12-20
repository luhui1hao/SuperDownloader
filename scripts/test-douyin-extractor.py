"""Offline regression tests for the Douyin video and image-note extractor plugins."""

import hashlib
import io
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import patch
from urllib.parse import parse_qsl, urlencode, urlsplit

sys.dont_write_bytecode = True

from yt_dlp import YoutubeDL
from yt_dlp.globals import plugin_dirs
from yt_dlp.networking.common import Response


PLUGINS = Path(__file__).resolve().parents[1] / "src-tauri/yt-dlp-plugins"
VIDEO_ID = "7718668276104622321"
VIDEO_URL = f"https://www.douyin.com/video/{VIDEO_ID}"
NOTE_ID = "7673155319459126949"
NOTE_URL = f"https://www.douyin.com/note/{NOTE_ID}"
SEC_SALT = "A96D855A08C0A9707F8BEF0D9A527E4E"


def make_video_detail(aweme_id=VIDEO_ID):
    return {
        "status_code": 0,
        "aweme_detail": {
            "aweme_id": aweme_id,
            "desc": "#装一下御姐",
            "create_time": 1765969000,
            "author": {
                "uid": "123456",
                "nickname": "吞吞云.",
                "unique_id": "tuntunyun",
                "sec_uid": "MS4wLjABAAAAexample",
            },
            "video": {
                "duration": 5479,
                "cover": {"url_list": ["https://example.com/cover.jpg"]},
                "bit_rate": [{
                    "gear_name": "normal_1080_0",
                    "bit_rate": 2400000,
                    "is_h265": 0,
                    "play_addr": {
                        "width": 1080,
                        "height": 1920,
                        "data_size": 1600000,
                        "url_list": ["https://v26-web.douyinvod.com/example/video.mp4"],
                    },
                }],
            },
        },
    }


def make_note_detail(note_id=NOTE_ID):
    return {
        "status_code": 0,
        "aweme_detail": {
            "aweme_id": note_id,
            "desc": "Douyin image note",
            "author": {
                "uid": "987654",
                "nickname": "NoteAuthor",
            },
            "images": [
                {
                    "width": 1080,
                    "height": 1440,
                    "url_list": ["https://example.com/note-1.webp"],
                },
                {
                    "width": 1080,
                    "height": 1440,
                    "url_list": ["https://example.com/note-2.webp"],
                },
            ],
        },
    }


def assert_valid_argus_signature(test_case, request_url, expected_uifid):
    parsed = urlsplit(request_url)
    params = parse_qsl(parsed.query, keep_blank_values=True)
    param_map = dict(params)
    test_case.assertEqual(expected_uifid, param_map.get("uifid"))
    test_case.assertTrue(param_map.get("timestamp", "").isdigit())
    test_case.assertEqual("6383", param_map.get("aid"))
    signature = param_map.get("x-secsdk-web-signature")
    test_case.assertTrue(signature, f"Missing x-secsdk-web-signature in {request_url}")

    unsigned_pairs = [(k, v) for k, v in params if k != "x-secsdk-web-signature"]
    encoded_query = urlencode(unsigned_pairs)
    expected_signature = hashlib.md5(
        f"{expected_uifid}_{param_map['timestamp']}_{SEC_SALT}_{encoded_query}".encode()
    ).hexdigest()
    test_case.assertEqual(expected_signature, signature)


class DouyinExtractorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        plugin_dirs.value = [str(PLUGINS)]

    def test_video_extract_signs_detail_request_using_cookie_uifid(self):
        detail_requests = []

        def fake_urlopen(request):
            url = request.url
            if "/aweme/v1/web/aweme/detail/" in url:
                detail_requests.append(url)
                payload = json.dumps(make_video_detail()).encode("utf-8")
                return Response(io.BytesIO(payload), url, {"Content-Type": "application/json"}, status=200)
            raise AssertionError(f"Unexpected network request: {url}")

        with YoutubeDL({"quiet": True, "no_warnings": True}) as ydl:
            ydl.cookiejar.set_cookie(self._make_cookie(".douyin.com", "ttwid", "ttwid-cookie"))
            ydl.cookiejar.set_cookie(self._make_cookie(".douyin.com", "passport_csrf_token", "csrf-cookie"))
            ydl.cookiejar.set_cookie(self._make_cookie(".douyin.com", "UIFID", "uifid-from-cookie"))
            with patch.object(ydl, "urlopen", side_effect=fake_urlopen):
                info = ydl.extract_info(VIDEO_URL, download=False)

        self.assertEqual(1, len(detail_requests))
        assert_valid_argus_signature(self, detail_requests[0], "uifid-from-cookie")
        self.assertEqual(VIDEO_ID, info["id"])
        self.assertEqual("#装一下御姐", info["title"])
        self.assertEqual("https://www.douyin.com/", info["http_headers"]["Referer"])
        self.assertTrue(info.get("formats"))

    def test_video_extract_bootstraps_anonymous_ttwid_and_trace_host_uifid(self):
        seen_urls = []

        with YoutubeDL({"quiet": True, "no_warnings": True}) as ydl:
            def fake_urlopen(request):
                url = request.url
                seen_urls.append(url)
                if url.endswith("/ttwid/register"):
                    ydl.cookiejar.set_cookie(self._make_cookie(".douyin.com", "ttwid", "registered-ttwid"))
                    return Response(
                        io.BytesIO(b"{}"),
                        url,
                        {"Set-Cookie": "ttwid=registered-ttwid; Domain=.douyin.com; Path=/"},
                        status=200,
                    )
                if url == "https://www.douyin.com/":
                    return Response(
                        io.BytesIO(b"<html></html>"),
                        url,
                        {"x-tt-trace-host": "trace-host-uifid"},
                        status=200,
                    )
                if "/aweme/v1/web/aweme/detail/" in url:
                    payload = json.dumps(make_video_detail()).encode("utf-8")
                    return Response(io.BytesIO(payload), url, {"Content-Type": "application/json"}, status=200)
                raise AssertionError(f"Unexpected network request: {url}")

            with patch.object(ydl, "urlopen", side_effect=fake_urlopen):
                info = ydl.extract_info(VIDEO_URL, download=False)

        self.assertTrue(any(u.endswith("/ttwid/register") for u in seen_urls))
        detail_url = next(u for u in seen_urls if "/aweme/v1/web/aweme/detail/" in u)
        assert_valid_argus_signature(self, detail_url, "trace-host-uifid")
        self.assertEqual(VIDEO_ID, info["id"])

    def test_note_extract_signs_detail_request(self):
        detail_requests = []

        def fake_urlopen(request):
            url = request.url
            if "/aweme/v1/web/aweme/detail/" in url:
                detail_requests.append(url)
                payload = json.dumps(make_note_detail()).encode("utf-8")
                return Response(io.BytesIO(payload), url, {"Content-Type": "application/json"}, status=200)
            raise AssertionError(f"Unexpected network request: {url}")

        with YoutubeDL({"quiet": True, "no_warnings": True, "format": "image/bv*+ba/b"}) as ydl:
            ydl.cookiejar.set_cookie(self._make_cookie(".douyin.com", "ttwid", "ttwid-cookie"))
            ydl.cookiejar.set_cookie(self._make_cookie(".douyin.com", "passport_csrf_token", "csrf-cookie"))
            ydl.cookiejar.set_cookie(self._make_cookie(".douyin.com", "UIFID_TEMP", "uifid-temp-cookie"))
            with patch.object(ydl, "urlopen", side_effect=fake_urlopen):
                info = ydl.extract_info(NOTE_URL, download=False)

        self.assertEqual(1, len(detail_requests))
        assert_valid_argus_signature(self, detail_requests[0], "uifid-temp-cookie")
        self.assertEqual("playlist", info["_type"])
        self.assertEqual(2, len(info["entries"]))

    @staticmethod
    def _make_cookie(domain, name, value):
        import http.cookiejar

        return http.cookiejar.Cookie(
            version=0,
            name=name,
            value=value,
            port=None,
            port_specified=False,
            domain=domain,
            domain_specified=True,
            domain_initial_dot=domain.startswith("."),
            path="/",
            path_specified=True,
            secure=True,
            expires=None,
            discard=False,
            comment=None,
            comment_url=None,
            rest={},
        )


if __name__ == "__main__":
    unittest.main()
