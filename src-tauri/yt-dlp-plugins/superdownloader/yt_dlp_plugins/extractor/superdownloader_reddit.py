"""Resolve Reddit app share links with yt-dlp's configured session."""

from yt_dlp.extractor.common import InfoExtractor
from yt_dlp.extractor.reddit import RedditIE
from yt_dlp.networking.exceptions import HTTPError
from yt_dlp.utils import ExtractorError


class SuperDownloaderRedditShareIE(InfoExtractor):
    IE_NAME = "reddit:share"
    _VALID_URL = (
        r"https?://(?:(?:www|old|new)\.)?reddit\.com/"
        r"(?:r|user)/[^/?#]+/s/(?P<id>[A-Za-z0-9]+)/*(?:[?#]|$)"
    )

    def _real_extract(self, url):
        share_id = self._match_id(url)
        try:
            response = self._request_webpage(url, share_id, "Resolving Reddit share link")
        except ExtractorError as error:
            if isinstance(error.cause, HTTPError) and error.cause.status == 403:
                self.raise_login_required(
                    "Reddit blocked access to the share link; retry with a Reddit browser login",
                    method="cookies",
                )
            raise

        with response:
            post_url = response.url
        if not RedditIE.suitable(post_url):
            raise ExtractorError(
                "This Reddit share link did not resolve to a post", expected=True
            )
        return self.url_result(post_url, RedditIE)
