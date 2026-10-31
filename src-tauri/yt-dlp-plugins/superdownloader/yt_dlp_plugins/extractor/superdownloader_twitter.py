"""Keep unavailable X posts out of yt-dlp's misleading no-video path."""

from yt_dlp.extractor.twitter import TwitterIE
from yt_dlp.utils import ExtractorError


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
