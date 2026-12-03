"""SuperDownloader support for X / Twitter photo posts and unavailable-post hints.

yt-dlp's built-in Twitter extractor handles videos and GIFs, but ignores photo
attachments and raises "No video could be found in this tweet" on image-only
posts (as well as bare anonymous TweetTombstone responses). This trusted local
plugin preserves video extraction, improves tombstone error messages, and turns
photo tweets (single image or multi-image galleries) into ordinary downloadable
image entries at original resolution.
"""

import re
from urllib.parse import parse_qs, urlsplit

from yt_dlp.extractor.twitter import TwitterIE
from yt_dlp.utils import (
    ExtractorError,
    determine_ext,
    format_field,
    int_or_none,
    str_or_none,
    traverse_obj,
    truncate_string,
    unified_timestamp,
    update_url_query,
    url_or_none,
)

_IMAGE_EXTS = {"jpg", "jpeg", "png", "webp", "gif", "avif"}
_PHOTO_URL_RE = re.compile(r"/photo/(?P<index>\d+)(?:[/?#]|$)")


def _detect_photo_ext(media_url):
    query = parse_qs(urlsplit(media_url).query)
    fmt = (query.get("format") or [None])[0]
    if isinstance(fmt, str) and fmt.lower() in _IMAGE_EXTS:
        return "jpg" if fmt.lower() == "jpeg" else fmt.lower()
    ext = determine_ext(media_url, default_ext="jpg").lower()
    if ext == "jpeg":
        return "jpg"
    return ext if ext in _IMAGE_EXTS else "jpg"


def _collect_status_media(status):
    if not isinstance(status, dict):
        return []
    media = traverse_obj(status, ("extended_entities", "media", ..., {dict}))
    if media:
        return media
    return traverse_obj(status, ("entities", "media", ..., {dict}))


def _collect_status_photos(status, include_quoted=True):
    own_photos = [item for item in _collect_status_media(status) if item.get("type") == "photo"]
    if own_photos:
        return own_photos
    if include_quoted and isinstance(status, dict):
        quoted = status.get("quoted_status")
        return [item for item in _collect_status_media(quoted) if item.get("type") == "photo"]
    return []


def _build_base_info(status, twid):
    raw_text = traverse_obj(
        status, (("full_text", "text"), {lambda x: x.replace("\n", " ")}), get_all=False
    ) or ""
    cleaned = re.sub(r"(?:^|\s+)https?://t\.co/\S+", "", raw_text)
    cleaned = re.sub(r"\s+(https?://[^ ]+)", "", cleaned).strip()
    title = truncate_string(cleaned, left=72) if cleaned else ""
    user = status.get("user") or {}
    uploader = user.get("name")
    if uploader:
        title = f"{uploader} - {title}" if title else f"{uploader} - {twid}"
    elif not title:
        title = twid
    uploader_id = user.get("screen_name")

    return {
        "id": twid,
        "title": title,
        "description": raw_text,
        "uploader": uploader,
        "timestamp": unified_timestamp(status.get("created_at")),
        "channel_id": str_or_none(status.get("user_id_str")) or str_or_none(user.get("id_str")),
        "uploader_id": uploader_id,
        "uploader_url": format_field(uploader_id, None, "https://twitter.com/%s"),
        "view_count": int_or_none(status.get("view_count")),
        "like_count": int_or_none(status.get("favorite_count")),
        "repost_count": int_or_none(status.get("retweet_count")),
        "comment_count": int_or_none(status.get("reply_count")),
        "age_limit": 18 if status.get("possibly_sensitive") else 0,
        "tags": traverse_obj(status, ("entities", "hashtags", ..., "text")),
    }


def _extract_photo_entry(media, info, twid, url, index):
    raw_url = url_or_none(media.get("media_url_https") or media.get("media_url"))
    if not raw_url:
        return None

    image_url = update_url_query(raw_url, {"name": "orig"})
    original_info = media.get("original_info") if isinstance(media.get("original_info"), dict) else {}
    large_size = traverse_obj(media, ("sizes", "large", {dict})) or {}
    width = int_or_none(original_info.get("width") or large_size.get("w"))
    height = int_or_none(original_info.get("height") or large_size.get("h"))
    media_id = traverse_obj(media, "id_str", "id", expected_type=str_or_none)

    return {
        **info,
        "id": media_id or f"{twid}_{index}",
        "display_id": twid,
        "webpage_url": url,
        "thumbnail": image_url,
        "media_type": "image",
        "playlist_index": index,
        "formats": [{
            "url": image_url,
            "format_id": "image",
            "ext": _detect_photo_ext(raw_url),
            "width": width,
            "height": height,
            "vcodec": "none",
            "acodec": "none",
            "format_note": "image",
        }],
    }


class SuperDownloaderTwitterIE(TwitterIE, plugin_name="superdownloader"):
    def _graphql_to_legacy(self, data, twid):
        result = ((data or {}).get("tweetResult") or {}).get("result") or {}
        if result.get("__typename") == "TweetTombstone" and not result.get("tombstone"):
            # X sometimes returns only the typename to anonymous clients. There
            # is no media metadata here; it is not evidence of a text-only post.
            if not self.is_logged_in:
                self.raise_login_required(
                    "X returned an unavailable post response; retry with a browser login",
                    method="cookies",
                )
            raise ExtractorError(
                "This X post is unavailable to the signed-in account; "
                "check that it can be viewed in the browser",
                expected=True,
            )
        return super()._graphql_to_legacy(data, twid)

    def _build_photo_result(self, url, status, photos):
        twid = self._match_valid_url(url).group("id")
        info = _build_base_info(status, twid)
        entries = []
        seen_urls = set()

        for media in photos:
            entry = _extract_photo_entry(media, info, twid, url, len(entries) + 1)
            if not entry:
                continue
            image_url = entry["formats"][0]["url"]
            if image_url in seen_urls:
                continue
            seen_urls.add(image_url)
            entries.append(entry)

        if not entries:
            return None

        if len(entries) == 1:
            single = entries[0]
            single.pop("playlist_index", None)
            return single

        return self.playlist_result(entries, **info)

    def _extract_selected_photo(self, url, status, selected_index):
        if not status or not selected_index:
            return None
        try:
            zero_based = int(selected_index) - 1
        except (TypeError, ValueError):
            return None
        if zero_based < 0:
            return None

        all_media = _collect_status_media(status) or _collect_status_media(status.get("quoted_status"))
        if zero_based >= len(all_media):
            return None
        desired = all_media[zero_based]
        if desired.get("type") != "photo":
            return None

        twid = self._match_valid_url(url).group("id")
        info = _build_base_info(status, twid)
        entry = _extract_photo_entry(desired, info, twid, url, zero_based + 1)
        if entry:
            entry.pop("playlist_index", None)
        return entry

    def _real_extract(self, url):
        captured_statuses = []
        original_extract_status = self._extract_status

        def capturing_extract_status(twid):
            status = original_extract_status(twid)
            captured_statuses.append(status)
            return status

        self._extract_status = capturing_extract_status
        try:
            result = super()._real_extract(url)
        except ExtractorError as error:
            status = captured_statuses[-1] if captured_statuses else None
            if status:
                message = error.orig_msg or ""
                if "is not a video" in message:
                    selected_index = self._match_valid_url(url).group("index")
                    selected = self._extract_selected_photo(url, status, selected_index)
                    if selected is not None:
                        return selected
                elif "No video could be found" in message:
                    photos = _collect_status_photos(status, include_quoted=True)
                    photo_result = self._build_photo_result(url, status, photos)
                    if photo_result is not None:
                        return photo_result
            raise
        finally:
            self._extract_status = original_extract_status

        status = captured_statuses[-1] if captured_statuses else None
        if not status:
            return result

        # If a photo-only tweet also contains a text URL, TwitterIE falls back to
        # returning a generic url_result instead of the tweet's native photos.
        if (
            isinstance(result, dict)
            and result.get("_type") == "url"
            and not result.get("ie_key")
        ):
            own_photos = _collect_status_photos(status, include_quoted=False)
            photo_result = self._build_photo_result(url, status, own_photos)
            if photo_result is not None:
                return photo_result

        # For mixed video+photo tweets where the URL explicitly points at /photo/<index>,
        # return that photo instead of silently picking the tweet's video.
        photo_match = _PHOTO_URL_RE.search(urlsplit(url).path)
        if photo_match:
            selected = self._extract_selected_photo(url, status, photo_match.group("index"))
            if selected is not None:
                return selected

        return result
