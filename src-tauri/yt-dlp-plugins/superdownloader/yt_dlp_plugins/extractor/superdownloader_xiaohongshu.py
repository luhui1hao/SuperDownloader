"""SuperDownloader support for image and carousel XiaoHongShu notes.

yt-dlp's built-in XiaoHongShu extractor parses ``window.__INITIAL_STATE__`` and
exposes video streams, but returns an empty ``formats`` list for image notes.
This trusted local plugin keeps video extraction untouched and turns image
notes (single image or multi-image carousels) into ordinary downloadable image
entries while preserving query parameters such as ``xsec_token``.
"""

import re
from urllib.parse import urlsplit, urlunsplit

from yt_dlp.extractor.xiaohongshu import XiaoHongShuIE
from yt_dlp.utils import ExtractorError, determine_ext, int_or_none, traverse_obj, url_or_none

_IMAGE_EXTS = {"jpg", "jpeg", "png", "webp", "gif", "avif"}
_XHS_TRANSFORM_EXT_RE = re.compile(r"![^/?#]*_(jpeg|jpg|png|webp|gif|avif)(?:_|\b)", re.IGNORECASE)


def _normalize_image_url(value):
    candidate = url_or_none(value)
    if not candidate:
        return None
    parsed = urlsplit(candidate)
    if parsed.scheme == "http" and (
        parsed.hostname == "xhscdn.com"
        or (parsed.hostname or "").endswith(".xhscdn.com")
    ):
        return urlunsplit(("https", parsed.netloc, parsed.path, parsed.query, parsed.fragment))
    return candidate


def _pick_image_url(image):
    if not isinstance(image, dict):
        return None

    candidates = [image.get("urlDefault")]
    for scene in ("WB_DFT", "WB_PRV"):
        for info in image.get("infoList") or []:
            if isinstance(info, dict) and info.get("imageScene") == scene:
                candidates.append(info.get("url"))
    candidates.append(image.get("url"))
    candidates.append(image.get("urlPre"))
    for info in image.get("infoList") or []:
        if isinstance(info, dict):
            candidates.append(info.get("url"))

    for raw in candidates:
        normalized = _normalize_image_url(raw)
        if normalized:
            return normalized
    return None


def _detect_image_ext(image_url):
    ext = determine_ext(image_url, default_ext="")
    if ext.lower() in _IMAGE_EXTS:
        return "jpg" if ext.lower() == "jpeg" else ext.lower()
    match = _XHS_TRANSFORM_EXT_RE.search(image_url)
    if match:
        matched = match.group(1).lower()
        return "jpg" if matched == "jpeg" else matched
    return "jpg"


def _find_note_info(initial_state, display_id):
    note_info = traverse_obj(initial_state, ("note", "noteDetailMap", display_id, "note"))
    if isinstance(note_info, dict) and note_info:
        return note_info

    note_map = traverse_obj(initial_state, ("note", "noteDetailMap"))
    if isinstance(note_map, dict):
        for entry in note_map.values():
            candidate = entry.get("note") if isinstance(entry, dict) else None
            if isinstance(candidate, dict) and candidate:
                return candidate

    mobile_note = traverse_obj(initial_state, ("noteData", "data", "noteData"))
    if isinstance(mobile_note, dict) and mobile_note:
        return mobile_note

    return None


class SuperDownloaderXiaoHongShuIE(XiaoHongShuIE, plugin_name="superdownloader"):
    _VALID_URL = (
        r"https?://(?:www\.)?xiaohongshu\.com/"
        r"(?:explore|discovery/item|user/profile/[\da-f]+)/(?P<id>[\da-f]+)"
    )

    def _real_extract(self, url):
        captured_state = []
        original_search_json = self._search_json

        def capturing_search_json(*args, **kwargs):
            result = original_search_json(*args, **kwargs)
            captured_state.append(result)
            return result

        self._search_json = capturing_search_json
        try:
            info = super()._real_extract(url)
        finally:
            self._search_json = original_search_json

        initial_state = captured_state[-1] if captured_state else None
        display_id = info.get("id") or self._match_id(url)
        note_info = _find_note_info(initial_state, display_id) or {}
        user = note_info.get("user") if isinstance(note_info.get("user"), dict) else {}
        uploader = user.get("nickname") or user.get("nickName") or info.get("uploader")
        uploader_id = user.get("userId") or info.get("uploader_id")

        if info.get("formats"):
            if uploader and not info.get("uploader"):
                info["uploader"] = uploader
            if uploader_id and not info.get("uploader_id"):
                info["uploader_id"] = uploader_id
            return info

        title = (
            info.get("title")
            or note_info.get("title")
            or (note_info.get("desc") or "").splitlines()[0].strip()
            if (info.get("title") or note_info.get("title") or (note_info.get("desc") or "").strip())
            else f"XiaoHongShu note {display_id}"
        )
        description = info.get("description") or note_info.get("desc") or None
        tags = info.get("tags") or None

        image_list = note_info.get("imageList") or []
        entries = []
        seen_urls = set()

        for image in image_list:
            image_url = _pick_image_url(image)
            if not image_url or image_url in seen_urls:
                continue
            seen_urls.add(image_url)

            index = len(entries) + 1
            entries.append({
                "id": display_id if len(image_list) == 1 else f"{display_id}_{index}",
                "title": title,
                "description": description,
                "uploader": uploader,
                "uploader_id": uploader_id,
                "tags": tags,
                "webpage_url": url,
                "thumbnail": image_url,
                "media_type": "image",
                "playlist_index": index,
                "formats": [{
                    "url": image_url,
                    "format_id": "image",
                    "ext": _detect_image_ext(image_url),
                    "width": int_or_none(image.get("width")),
                    "height": int_or_none(image.get("height")),
                    "vcodec": "none",
                    "acodec": "none",
                    "format_note": "image",
                    "http_headers": {"Referer": "https://www.xiaohongshu.com/"},
                }],
            })

        if not entries:
            if not note_info:
                self.raise_login_required(
                    "无法读取小红书笔记内容，可能需要登录或链接中的 xsec_token 已失效",
                    method="cookies",
                )
            raise ExtractorError(
                "No downloadable images or video formats were found in this XiaoHongShu note",
                expected=True,
            )

        if len(entries) == 1:
            single = entries[0]
            single.pop("playlist_index", None)
            return single

        return self.playlist_result(
            entries,
            playlist_id=display_id,
            playlist_title=title,
            playlist_description=description,
        )
