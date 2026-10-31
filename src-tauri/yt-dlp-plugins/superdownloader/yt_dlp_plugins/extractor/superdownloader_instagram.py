"""SuperDownloader support for image-only Instagram posts.

yt-dlp already extracts Instagram's product metadata, cookies, and carousel
structure. Its built-in extractor intentionally exposes only video formats.
This trusted local plugin keeps that behavior for videos and turns image
candidates into ordinary downloadable formats when an item has no video.
"""

from yt_dlp.extractor.instagram import InstagramIE
from yt_dlp.utils import ExtractorError, determine_ext, int_or_none, url_or_none


class SuperDownloaderInstagramIE(InstagramIE, plugin_name="superdownloader"):
    def _extract_product(self, product_info, video_id=None, get_comments=True):
        info = super()._extract_product(product_info, video_id, get_comments)
        # Instagram often supplies only an author-based fallback title. Without
        # the media ID, yt-dlp mistakes another post's existing file for this one.
        for item in (info, *(info.get("entries") or [])):
            channel = item.get("channel")
            media_id = item.get("id")
            title = item.get("title")
            if channel and media_id and title in (
                f"Video by {channel}", f"Post by {channel}",
            ):
                item["title"] = f"{title} [{media_id}]"
        return info

    def _real_extract(self, url):
        try:
            return super()._real_extract(url)
        except ExtractorError as error:
            message = error.orig_msg.lower().replace("\u2019", "'")
            if not self._is_logged_in and any(phrase in message for phrase in (
                "this content isn't available to everyone",
                "it can't be seen by certain audiences",
            )):
                # Instagram's audience ruling omits the usual login hint. Add it
                # so the app can offer its existing browser/cookie retry flow.
                self.raise_login_required(error.orig_msg, method="cookies")
            raise

    def _extract_product_media(self, product_media):
        info = super()._extract_product_media(product_media)
        if info.get("formats"):
            return info

        candidates = (product_media.get("image_versions2") or {}).get("candidates") or []
        formats = []
        seen_urls = set()
        for candidate in candidates:
            image_url = url_or_none(candidate.get("url"))
            if not image_url or image_url in seen_urls:
                continue
            seen_urls.add(image_url)

            width = int_or_none(candidate.get("width"))
            height = int_or_none(candidate.get("height"))
            formats.append({
                "url": image_url,
                "format_id": "image",
                "ext": determine_ext(image_url, "jpg"),
                "width": width,
                "height": height,
                "vcodec": "none",
                "acodec": "none",
                "format_note": "image",
            })

        info["formats"] = max(
            formats,
            key=lambda item: (item.get("width") or 0) * (item.get("height") or 0),
            default=None,
        )
        info["formats"] = [info["formats"]] if info["formats"] else []
        info["media_type"] = "image"
        return info
