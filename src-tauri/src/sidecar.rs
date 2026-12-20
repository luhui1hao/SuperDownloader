use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn hidden_command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn macos_package_manager_binary(binary_name: &str) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"]
            .into_iter()
            .map(|directory| Path::new(directory).join(binary_name))
            .find(|candidate| candidate.is_file())
    }

    #[cfg(not(target_os = "macos"))]
    {
        let _ = binary_name;
        None
    }
}

#[cfg(target_os = "macos")]
fn macos_sidecar_target_name(binary_name: &str) -> String {
    let architecture = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x86_64"
    };
    format!("{binary_name}-{architecture}-apple-darwin")
}

fn bundled_ytdlp_path() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
                dir.join(if cfg!(windows) {
                    "yt-dlp.exe"
                } else {
                    "yt-dlp"
                }),
                dir.join("yt-dlp"),
                dir.join("sidecars").join(if cfg!(windows) {
                    "yt-dlp-x86_64-pc-windows-msvc.exe"
                } else {
                    "yt-dlp"
                }),
                dir.join("sidecars").join("yt-dlp"),
            ] {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    let sidecars = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("sidecars");
    let candidates = [
        sidecars.join(if cfg!(windows) {
            "yt-dlp-x86_64-pc-windows-msvc.exe"
        } else {
            "yt-dlp"
        }),
        sidecars.join(if cfg!(windows) {
            "yt-dlp.exe"
        } else {
            "yt-dlp"
        }),
        sidecars.join("yt-dlp"),
    ];
    #[cfg(target_os = "macos")]
    let macos_candidates = [
        sidecars.join(macos_sidecar_target_name("yt-dlp")),
        sidecars.join("yt-dlp-universal-apple-darwin"),
    ];
    #[cfg(not(target_os = "macos"))]
    let macos_candidates: [PathBuf; 0] = [];

    for candidate in candidates.into_iter().chain(macos_candidates) {
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    None
}

fn fallback_ytdlp_path() -> PathBuf {
    macos_package_manager_binary("yt-dlp").unwrap_or_else(|| PathBuf::from("yt-dlp"))
}

fn bytes_look_like_self_updatable_ytdlp(header: &[u8]) -> bool {
    if header.len() >= 2 && &header[..2] == b"MZ" {
        return true;
    }

    if header.len() >= 4 {
        let magic = &header[..4];
        if magic == b"\x7fELF"
            || matches!(
                magic,
                [0xfe, 0xed, 0xfa, 0xce]
                    | [0xce, 0xfa, 0xed, 0xfe]
                    | [0xfe, 0xed, 0xfa, 0xcf]
                    | [0xcf, 0xfa, 0xed, 0xfe]
                    | [0xca, 0xfe, 0xba, 0xbe]
                    | [0xbe, 0xba, 0xfe, 0xca]
                    | [0xca, 0xfe, 0xba, 0xbf]
                    | [0xbf, 0xba, 0xfe, 0xca]
            )
        {
            return true;
        }
    }

    if header.starts_with(b"#!") {
        if let Some(newline) = header.iter().position(|&byte| byte == b'\n') {
            let after_shebang = &header[newline + 1..];
            return after_shebang.starts_with(b"PK\x03\x04")
                || after_shebang.starts_with(b"PK\x05\x06");
        }
    }

    false
}

pub(crate) fn is_self_updatable_ytdlp(path: &Path) -> bool {
    let Ok(mut file) = fs::File::open(path) else {
        return false;
    };
    let mut header = [0u8; 512];
    let Ok(read) = file.read(&mut header) else {
        return false;
    };
    bytes_look_like_self_updatable_ytdlp(&header[..read])
}

pub(crate) fn managed_ytdlp_path() -> PathBuf {
    crate::config::AppConfig::config_path()
        .with_file_name("bin")
        .join(if cfg!(windows) {
            "yt-dlp.exe"
        } else {
            "yt-dlp"
        })
}

pub(crate) fn ytdlp_version(path: &Path) -> Option<String> {
    hidden_command(path)
        .arg("--version")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|version| version.trim().to_string())
}

fn release_version(value: &str) -> Option<(u32, u32, u32)> {
    let mut parts = value.trim().split('.');
    Some((
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ))
}

fn bundled_is_newer(bundled: &str, managed: &str) -> bool {
    match (release_version(bundled), release_version(managed)) {
        (Some(bundled), Some(managed)) => bundled > managed,
        _ => bundled > managed,
    }
}

fn ensure_writable(path: &Path) -> std::io::Result<()> {
    let mut permissions = fs::metadata(path)?.permissions();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = permissions.mode();
        if mode & 0o200 == 0 {
            permissions.set_mode(mode | 0o200);
            fs::set_permissions(path, permissions)?;
        }
    }
    #[cfg(not(unix))]
    {
        if permissions.readonly() {
            permissions.set_readonly(false);
            fs::set_permissions(path, permissions)?;
        }
    }
    Ok(())
}

fn staged_file_parts(target: &Path) -> (&str, &str) {
    let extension = target.extension().and_then(OsStr::to_str).unwrap_or("tmp");
    let stem = target
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or("yt-dlp");
    (stem, extension)
}

pub(crate) fn cleanup_stale_staged_files(target: &Path) {
    let Some(parent) = target.parent() else {
        return;
    };
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    let (stem, extension) = staged_file_parts(target);
    let prefix = format!(".{stem}.");
    let suffix = format!(".update.{extension}");
    let old_suffix = format!(".update.{extension}.old");

    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(OsStr::to_str) else {
            continue;
        };
        if name.starts_with(&prefix)
            && (name.ends_with(&suffix) || name.ends_with(&old_suffix))
            && path.is_file()
        {
            let _ = fs::remove_file(&path);
        }
    }
}

pub(crate) fn stage_file(source: &Path, target: &Path) -> Result<PathBuf, String> {
    let parent = target
        .parent()
        .ok_or_else(|| "Managed yt-dlp path has no parent directory".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Failed to create managed binary directory: {error}"))?;

    let (stem, extension) = staged_file_parts(target);
    let staged = parent.join(format!(
        ".{stem}.{}.update.{extension}",
        uuid::Uuid::new_v4()
    ));
    fs::copy(source, &staged)
        .map_err(|error| format!("Failed to stage managed yt-dlp: {error}"))?;
    let flush_result = (|| -> std::io::Result<()> {
        ensure_writable(&staged)?;
        fs::OpenOptions::new()
            .write(true)
            .open(&staged)?
            .sync_all()
    })();
    if let Err(error) = flush_result {
        let _ = fs::remove_file(&staged);
        return Err(format!("Failed to flush staged yt-dlp: {error}"));
    }
    Ok(staged)
}

pub(crate) fn activate_staged_file(staged: &Path, target: &Path) -> Result<(), String> {
    crate::atomic_file::replace(staged, target)
        .map_err(|error| format!("Failed to activate managed yt-dlp: {error}"))
}

fn install_bundled_ytdlp(
    bundled: &Path,
    bundled_version: &str,
    managed: &Path,
) -> Result<(), String> {
    let staged = stage_file(bundled, managed)?;
    let staged_version = ytdlp_version(&staged);
    if staged_version.as_deref() != Some(bundled_version) {
        let _ = fs::remove_file(&staged);
        return Err("Staged yt-dlp failed its version check".to_string());
    }
    let result = activate_staged_file(&staged, managed);
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result
}

fn should_install_bundled_ytdlp(
    bundled_version: Option<&str>,
    managed_version: Option<&str>,
    managed_self_updatable: bool,
) -> bool {
    match (bundled_version, managed_version) {
        (Some(_), _) if !managed_self_updatable => true,
        (Some(bundled), Some(managed)) => bundled_is_newer(bundled, managed),
        (Some(_), None) => true,
        _ => false,
    }
}

fn select_ytdlp_path(
    bundled: &Path,
    managed: &Path,
    should_install: bool,
    install_succeeded: bool,
    managed_available: bool,
) -> PathBuf {
    if should_install {
        return if install_succeeded {
            managed.to_path_buf()
        } else {
            bundled.to_path_buf()
        };
    }

    if managed_available {
        managed.to_path_buf()
    } else {
        bundled.to_path_buf()
    }
}

pub(crate) fn find_ytdlp() -> PathBuf {
    let bundled = bundled_ytdlp_path();
    if cfg!(test) {
        return bundled.unwrap_or_else(fallback_ytdlp_path);
    }

    let managed = managed_ytdlp_path();
    cleanup_stale_staged_files(&managed);
    let managed_self_updatable = is_self_updatable_ytdlp(&managed);
    let managed_version = if managed_self_updatable {
        ytdlp_version(&managed)
    } else {
        None
    };

    let Some(bundled) = bundled else {
        return if managed_version.is_some() {
            managed
        } else {
            fallback_ytdlp_path()
        };
    };

    if !is_self_updatable_ytdlp(&bundled) {
        return if managed_version.is_some() {
            managed
        } else {
            bundled
        };
    }

    let bundled_version = ytdlp_version(&bundled);
    let should_install = should_install_bundled_ytdlp(
        bundled_version.as_deref(),
        managed_version.as_deref(),
        managed_self_updatable,
    );

    let install_succeeded = if should_install {
        if let Some(version) = bundled_version.as_deref() {
            match install_bundled_ytdlp(&bundled, version, &managed) {
                Ok(()) => true,
                Err(error) => {
                    eprintln!("Failed to activate bundled yt-dlp; using it directly: {error}");
                    false
                }
            }
        } else {
            false
        }
    } else {
        false
    };

    select_ytdlp_path(
        &bundled,
        &managed,
        should_install,
        install_succeeded,
        managed_version.is_some(),
    )
}

pub(crate) fn find_ytdlp_plugin_dir() -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let mut candidates = vec![
                dir.join("yt-dlp-plugins"),
                dir.join("resources").join("yt-dlp-plugins"),
            ];
            if let Some(contents_dir) = dir.parent() {
                candidates.push(contents_dir.join("Resources").join("yt-dlp-plugins"));
            }

            for candidate in candidates {
                if candidate
                    .join("superdownloader")
                    .join("yt_dlp_plugins")
                    .join("extractor")
                    .is_dir()
                {
                    return Some(candidate);
                }
            }
        }
    }

    let development = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("yt-dlp-plugins");
    development
        .join("superdownloader")
        .join("yt_dlp_plugins")
        .join("extractor")
        .is_dir()
        .then_some(development)
}

fn find_binary(binary_name: &str, target_name: &str) -> Option<PathBuf> {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
                dir.join(binary_name),
                dir.join("sidecars").join(binary_name),
                dir.join("sidecars").join(target_name),
            ] {
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    let sidecars = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("sidecars");
    for candidate in [sidecars.join(binary_name), sidecars.join(target_name)] {
        if candidate.is_file() {
            return Some(candidate);
        }
    }

    if let Some(path) = macos_package_manager_binary(binary_name) {
        return Some(path);
    }

    let command_name = binary_name.trim_end_matches(".exe");
    hidden_command(command_name)
        .arg(if command_name == "ffmpeg" {
            "-version"
        } else {
            "--version"
        })
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()
        .filter(|status| status.success())
        .map(|_| PathBuf::from(command_name))
}

pub(crate) fn find_ffmpeg() -> Option<PathBuf> {
    find_binary(
        if cfg!(windows) {
            "ffmpeg.exe"
        } else {
            "ffmpeg"
        },
        "ffmpeg-x86_64-pc-windows-msvc.exe",
    )
}

pub(crate) fn find_deno() -> Option<PathBuf> {
    find_binary(
        if cfg!(windows) { "deno.exe" } else { "deno" },
        "deno-x86_64-pc-windows-msvc.exe",
    )
}

pub(crate) fn find_aria2c() -> Option<PathBuf> {
    find_binary(
        if cfg!(windows) {
            "aria2c.exe"
        } else {
            "aria2c"
        },
        "aria2c-x86_64-pc-windows-msvc.exe",
    )
}

pub(crate) fn find_qbittorrent() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        for variable in ["ProgramFiles", "ProgramW6432", "LOCALAPPDATA"] {
            if let Some(root) = std::env::var_os(variable) {
                let candidate = PathBuf::from(root)
                    .join("qBittorrent")
                    .join("qbittorrent.exe");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }

    find_binary(
        if cfg!(windows) {
            "qbittorrent.exe"
        } else {
            "qbittorrent"
        },
        "qbittorrent.exe",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_release_versions_numerically() {
        assert!(bundled_is_newer("2026.10.01", "2026.9.30"));
        assert!(!bundled_is_newer("2026.07.04", "2026.07.04"));
    }

    #[test]
    fn uses_bundled_ytdlp_when_managed_update_fails() {
        let bundled = PathBuf::from("bundled-yt-dlp.exe");
        let managed = PathBuf::from("managed-yt-dlp.exe");

        assert_eq!(
            select_ytdlp_path(&bundled, &managed, true, false, true),
            bundled
        );
    }

    #[test]
    fn detects_self_updatable_ytdlp_headers() {
        assert!(bytes_look_like_self_updatable_ytdlp(&[
            0xca, 0xfe, 0xba, 0xbe, 0x00, 0x00
        ]));
        assert!(bytes_look_like_self_updatable_ytdlp(&[
            0xcf, 0xfa, 0xed, 0xfe, 0x0c, 0x00
        ]));
        assert!(bytes_look_like_self_updatable_ytdlp(b"MZ\x90\x00"));
        assert!(bytes_look_like_self_updatable_ytdlp(b"\x7fELF\x02\x01"));
        assert!(bytes_look_like_self_updatable_ytdlp(
            b"#!/usr/bin/env python3\nPK\x03\x04\x14\x00"
        ));

        let homebrew_wrapper = b"#!/opt/homebrew/Cellar/yt-dlp/2026.7.4/libexec/bin/python\nimport sys\nfrom yt_dlp import main\n";
        assert!(!bytes_look_like_self_updatable_ytdlp(homebrew_wrapper));
        assert!(!bytes_look_like_self_updatable_ytdlp(
            b"#!/bin/sh\nexec python3 -m yt_dlp \"$@\"\n"
        ));
        assert!(!bytes_look_like_self_updatable_ytdlp(b""));
    }

    #[test]
    fn replaces_non_self_updatable_managed_ytdlp_even_when_version_matches() {
        assert!(should_install_bundled_ytdlp(
            Some("2026.07.04"),
            Some("2026.07.04"),
            false
        ));
        assert!(should_install_bundled_ytdlp(
            Some("2026.07.04"),
            Some("2026.11.23"),
            false
        ));
        assert!(!should_install_bundled_ytdlp(
            Some("2026.07.04"),
            Some("2026.11.23"),
            true
        ));
        assert!(!should_install_bundled_ytdlp(
            Some("2026.07.04"),
            Some("2026.07.04"),
            true
        ));
        assert!(should_install_bundled_ytdlp(
            Some("2026.11.23"),
            Some("2026.07.04"),
            true
        ));
        assert!(should_install_bundled_ytdlp(Some("2026.07.04"), None, false));
    }

    #[test]
    fn atomically_replaces_existing_file() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&directory).unwrap();
        let target = directory.join("target.txt");
        let staged = directory.join("staged.txt");
        fs::write(&target, b"old").unwrap();
        fs::write(&staged, b"new").unwrap();

        activate_staged_file(&staged, &target).unwrap();

        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert!(!staged.exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn stages_and_flushes_file_including_readonly_source() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&directory).unwrap();
        let source = directory.join("yt-dlp.exe");
        let target = directory.join("managed").join("yt-dlp.exe");
        fs::write(&source, b"MZ\x90\x00binary-payload").unwrap();

        let mut source_perms = fs::metadata(&source).unwrap().permissions();
        source_perms.set_readonly(true);
        fs::set_permissions(&source, source_perms).unwrap();

        let staged = stage_file(&source, &target).unwrap();

        assert_eq!(fs::read(&staged).unwrap(), b"MZ\x90\x00binary-payload");
        assert!(!fs::metadata(&staged).unwrap().permissions().readonly());

        let mut reset_perms = fs::metadata(&source).unwrap().permissions();
        reset_perms.set_readonly(false);
        fs::set_permissions(&source, reset_perms).unwrap();
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn cleans_up_stale_staged_files_without_touching_target() {
        let directory =
            std::env::temp_dir().join(format!("super-downloader-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&directory).unwrap();
        let target = directory.join("yt-dlp.exe");
        let stale = directory.join(".yt-dlp.1234.update.exe");
        let stale_old = directory.join(".yt-dlp.5678.update.exe.old");
        let unrelated = directory.join("other.txt");
        fs::write(&target, b"live").unwrap();
        fs::write(&stale, b"stale").unwrap();
        fs::write(&stale_old, b"stale-old").unwrap();
        fs::write(&unrelated, b"keep").unwrap();

        cleanup_stale_staged_files(&target);

        assert!(target.exists());
        assert!(unrelated.exists());
        assert!(!stale.exists());
        assert!(!stale_old.exists());
        fs::remove_dir_all(directory).unwrap();
    }
}
