"""SuperDownloader Argus-signed Douyin video extractor plugin.

Douyin's edge gateway (ArgusSecurityPlugin) rejects unsigned requests to
``/aweme/v1/web/aweme/detail/`` with HTTP 403 before evaluating cookies.
This trusted local plugin ensures required session cookies and signs the
detail query with ``uifid``, ``timestamp``, and ``x-secsdk-web-signature``
until upstream yt-dlp ships the same fix.
"""

import hashlib
import json
import time
import urllib.parse
import uuid

from yt_dlp.extractor.tiktok import DouyinIE
from yt_dlp.utils import ExtractorError, traverse_obj


DOUYIN_WEBPAGE_HOST = "https://www.douyin.com/"
DOUYIN_AID = 6383
DOUYIN_SEC_SALT = "A96D855A08C0A9707F8BEF0D9A527E4E"
_UIFID_COOKIE_NAMES = (
    "uifid",
    "uifid_temp",
    "uifidtemp",
    "UIFID",
    "UIFID_TEMP",
    "UIFIDTEMP",
)


def _register_ttwid(ie, video_id=None):
    ie._request_webpage(
        f"{DOUYIN_WEBPAGE_HOST}ttwid/register",
        video_id,
        note="Registering Douyin ttwid cookie",
        errnote="Failed to register Douyin ttwid cookie",
        fatal=False,
        data=json.dumps({
            "aid": DOUYIN_AID,
            "service": "www.douyin.com",
        }).encode(),
        headers={"content-type": "application/json"},
    )
    cookie = ie._get_cookies(DOUYIN_WEBPAGE_HOST).get("ttwid")
    return cookie.value if cookie else None


def ensure_douyin_cookies(ie, video_id=None):
    cookies = ie._get_cookies(DOUYIN_WEBPAGE_HOST)
    if not cookies.get("ttwid"):
        ttwid = _register_ttwid(ie, video_id)
        if not ttwid:
            raise ExtractorError("Unable to generate required Douyin cookies")
        ie._set_cookie(".douyin.com", "ttwid", ttwid)

    if not ie._get_cookies(DOUYIN_WEBPAGE_HOST).get("passport_csrf_token"):
        ie._set_cookie(".douyin.com", "passport_csrf_token", uuid.uuid4().hex)


def get_douyin_uifid(ie, video_id=None):
    uifid = traverse_obj(
        ie._get_cookies(DOUYIN_WEBPAGE_HOST),
        (_UIFID_COOKIE_NAMES, "value"),
        get_all=False,
    )
    if uifid:
        return uifid

    urlh = ie._request_webpage(
        DOUYIN_WEBPAGE_HOST,
        video_id,
        note="Fetching Douyin session token",
        errnote="Failed to fetch Douyin session token",
        fatal=False,
    )
    if urlh is not None:
        return urlh.headers.get("x-tt-trace-host")
    return None


def sign_douyin_query(ie, query, video_id=None):
    uifid = get_douyin_uifid(ie, video_id)
    if not uifid:
        return dict(query)

    timestamp = str(int(time.time()))
    signed_query = {**query, "uifid": uifid, "timestamp": timestamp}
    encoded_query = urllib.parse.urlencode(signed_query)
    signature = hashlib.md5(
        f"{uifid}_{timestamp}_{DOUYIN_SEC_SALT}_{encoded_query}".encode()
    ).hexdigest()
    return {**signed_query, "x-secsdk-web-signature": signature}


class SuperDownloaderDouyinIE(DouyinIE, plugin_name="superdownloader"):
    def _real_extract(self, url):
        if hasattr(DouyinIE, "_sign_query"):
            return super()._real_extract(url)

        video_id = self._match_id(url)
        ensure_douyin_cookies(self, video_id)
        query = sign_douyin_query(
            self,
            {"aweme_id": video_id, "aid": DOUYIN_AID},
            video_id=video_id,
        )
        aweme_detail = traverse_obj(
            self._download_json(
                "https://www.douyin.com/aweme/v1/web/aweme/detail/",
                video_id,
                "Downloading web detail JSON",
                "Failed to download web detail JSON",
                query=query,
                headers={"Referer": DOUYIN_WEBPAGE_HOST},
                fatal=False,
            ),
            ("aweme_detail", {dict}),
        )
        if not aweme_detail:
            raise ExtractorError(
                "Fresh cookies (not necessarily logged in) are needed",
                expected=not self._get_cookies(DOUYIN_WEBPAGE_HOST).get("s_v_web_id"),
            )

        return {
            **self._parse_aweme_video_app(aweme_detail),
            "http_headers": {"Referer": DOUYIN_WEBPAGE_HOST},
        }
