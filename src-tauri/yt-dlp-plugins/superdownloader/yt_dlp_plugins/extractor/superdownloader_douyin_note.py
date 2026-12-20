"""SuperDownloader support for image-only Douyin notes.

Douyin's built-in yt-dlp extractor handles videos but does not currently
claim ``/note/`` pages. This extractor reuses yt-dlp's cookie jar and request
stack, then exposes every note image as an ordinary image playlist entry.
"""

from yt_dlp.extractor.common import InfoExtractor
from yt_dlp.utils import ExtractorError, determine_ext, int_or_none, url_or_none
from yt_dlp_plugins.extractor.superdownloader_douyin import (
    DOUYIN_AID,
    ensure_douyin_cookies,
    sign_douyin_query,
)


class SuperDownloaderDouyinNoteIE(InfoExtractor):
    IE_NAME = "douyin:note"
    _VALID_URL = r"https?://(?:www\.)?douyin\.com/note/(?P<id>[0-9]+)"

    def _real_extract(self, url):
        note_id = self._match_id(url)
        webpage_url = f"https://www.douyin.com/note/{note_id}"
        ensure_douyin_cookies(self, note_id)
        query = sign_douyin_query(
            self,
            {
                "aweme_id": note_id,
                "aid": DOUYIN_AID,
                "device_platform": "webapp",
            },
            video_id=note_id,
        )
        response = self._download_json(
            "https://www.douyin.com/aweme/v1/web/aweme/detail/",
            note_id,
            query=query,
            headers={"Referer": webpage_url},
        )

        status_code = int_or_none(response.get("status_code"))
        if status_code not in (None, 0):
            raise ExtractorError(
                f"Douyin returned status {status_code} for this note",
                expected=True,
            )

        detail = response.get("aweme_detail") or {}
        author = detail.get("author") or {}
        description = detail.get("desc") or ""
        title = description or f"Douyin note {note_id}"
        images = (
            detail.get("images")
            or detail.get("image_post_info", {}).get("images")
            or []
        )
        entries = []

        for index, image in enumerate(images, 1):
            image_url = next(
                (
                    candidate
                    for candidate in map(url_or_none, image.get("url_list") or [])
                    if candidate
                ),
                None,
            )
            if not image_url:
                continue

            entries.append({
                "id": f"{note_id}_{index}",
                "title": title,
                "description": description or None,
                "uploader": author.get("nickname"),
                "uploader_id": str(author.get("uid")) if author.get("uid") else None,
                "webpage_url": webpage_url,
                "thumbnail": image_url,
                "media_type": "image",
                "playlist_index": index,
                "formats": [{
                    "url": image_url,
                    "format_id": "image",
                    "ext": determine_ext(image_url, "webp"),
                    "width": int_or_none(image.get("width")),
                    "height": int_or_none(image.get("height")),
                    "vcodec": "none",
                    "acodec": "none",
                    "format_note": "image",
                    "http_headers": {"Referer": "https://www.douyin.com/"},
                }],
            })

        if not entries:
            raise ExtractorError(
                "No downloadable images were found in this Douyin note",
                expected=True,
            )

        return self.playlist_result(
            entries,
            playlist_id=note_id,
            playlist_title=title,
            playlist_description=description or None,
        )
