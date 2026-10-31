"""Retry YouTube extraction when a TLS connection closes unexpectedly."""

from yt_dlp.extractor.youtube import YoutubeIE
from yt_dlp.utils import ExtractorError


class SuperDownloaderYoutubeIE(YoutubeIE, plugin_name="superdownloader"):
    def _real_extract(self, url):
        for attempt in range(3):
            try:
                return super()._real_extract(url)
            except ExtractorError as error:
                message = error.orig_msg.lower()
                if attempt == 2 or not any(pattern in message for pattern in (
                    "eof occurred in violation of protocol",
                    "unexpected_eof_while_reading",
                    "ssleoferror",
                )):
                    raise
                self.report_warning(
                    f"YouTube TLS connection closed unexpectedly; retrying ({attempt + 1}/2)"
                )
                # Sleep inside the managed yt-dlp process so the app's normal
                # cancellation also terminates retries during this delay.
                self._sleep(attempt + 1, self._match_id(url))
