"""Retry transient Windows file-lock errors during yt-dlp file operations.

On Windows, antivirus real-time protection (Windows Defender), Search Indexer,
or Explorer thumbnail handlers frequently hold a brief read lock on newly
written media files right after ffmpeg finishes writing ``*.temp.mkv`` or
merging streams. yt-dlp postprocessors call ``os.replace`` / ``os.rename`` /
``os.remove`` without retries, which surfaces as ``[WinError 32]`` and aborts
an otherwise completed download.

This trusted local plugin wraps those ``os`` filesystem primitives on Windows
to retry transient sharing/lock violations with short bounded backoff.
"""

import functools
import os
import time

_TRANSIENT_WINERRORS = frozenset({
    5,   # ERROR_ACCESS_DENIED (often transient during pending delete / AV lock)
    32,  # ERROR_SHARING_VIOLATION (another process is using the file)
    33,  # ERROR_LOCK_VIOLATION (byte-range lock held by another process)
})
_DEFAULT_RETRY_DELAYS = (0.1, 0.2, 0.3, 0.5, 0.5, 0.75, 1.0, 1.5)


def wrap_windows_fs_op(func, delays=_DEFAULT_RETRY_DELAYS):
    if getattr(func, "_superdownloader_win_fs_wrapped", False):
        return func

    @functools.wraps(func)
    def wrapped(*args, **kwargs):
        for delay in delays:
            try:
                return func(*args, **kwargs)
            except OSError as exc:
                if getattr(exc, "winerror", None) not in _TRANSIENT_WINERRORS:
                    raise
                time.sleep(delay)
        return func(*args, **kwargs)

    wrapped._superdownloader_win_fs_wrapped = True
    return wrapped


def install_windows_fs_retries():
    if os.name != "nt":
        return
    for name in ("replace", "rename", "remove", "unlink"):
        original = getattr(os, name, None)
        if callable(original):
            setattr(os, name, wrap_windows_fs_op(original))


install_windows_fs_retries()
