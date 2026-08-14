"""SuperDownloader support for image-only Instagram posts.

yt-dlp already extracts Instagram's product metadata, cookies, and carousel
structure. Its built-in extractor intentionally exposes only video formats.
This trusted local plugin keeps that behavior for videos and turns image
candidates into ordinary downloadable formats when an item has no video.
"""

from yt_dlp.extractor.instagram import InstagramIE
from yt_dlp.utils import determine_ext, int_or_none, url_or_none


class SuperDownloaderInstagramIE(InstagramIE, plugin_name="superdownloader"):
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
