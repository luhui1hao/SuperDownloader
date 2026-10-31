use std::ffi::OsStr;
use std::fs;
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

fn bundled_ytdlp_path() -> PathBuf {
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
                    return candidate;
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
    let macos_candidates = std::iter::once(sidecars.join(macos_sidecar_target_name("yt-dlp")));
    #[cfg(not(target_os = "macos"))]
    let macos_candidates = std::iter::empty();

    for candidate in candidates.into_iter().chain(macos_candidates) {
        if candidate.is_file() {
            return candidate;
        }
    }

    macos_package_manager_binary("yt-dlp").unwrap_or_else(|| PathBuf::from("yt-dlp"))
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

pub(crate) fn stage_file(source: &Path, target: &Path) -> Result<PathBuf, String> {
    let parent = target
        .parent()
        .ok_or_else(|| "Managed yt-dlp path has no parent directory".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Failed to create managed binary directory: {error}"))?;

    let extension = target.extension().and_then(OsStr::to_str).unwrap_or("tmp");
    let stem = target
        .file_stem()
        .and_then(OsStr::to_str)
        .unwrap_or("yt-dlp");
    let staged = parent.join(format!(
        ".{stem}.{}.update.{extension}",
        uuid::Uuid::new_v4()
    ));
    fs::copy(source, &staged)
        .map_err(|error| format!("Failed to stage managed yt-dlp: {error}"))?;
    fs::File::open(&staged)
        .and_then(|file| file.sync_all())
        .map_err(|error| format!("Failed to flush staged yt-dlp: {error}"))?;
    Ok(staged)
}

pub(crate) fn activate_staged_file(staged: &Path, target: &Path) -> Result<(), String> {
    crate::atomic_file::replace(staged, target)
        .map_err(|error| format!("Failed to activate managed yt-dlp: {error}"))
}

fn install_bundled_ytdlp(bundled: &Path, managed: &Path) -> Result<(), String> {
    let bundled_version = ytdlp_version(bundled)
        .ok_or_else(|| "Bundled yt-dlp failed its version check".to_string())?;
    let staged = stage_file(bundled, managed)?;
    let staged_version = ytdlp_version(&staged);
    if staged_version.as_deref() != Some(bundled_version.as_str()) {
        let _ = fs::remove_file(&staged);
        return Err("Staged yt-dlp failed its version check".to_string());
    }
    let result = activate_staged_file(&staged, managed);
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result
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
    if cfg!(test) || !bundled.is_file() {
        return bundled;
    }

    let managed = managed_ytdlp_path();
    let managed_available = ytdlp_version(&managed).is_some();
    let should_install = match (ytdlp_version(&bundled), ytdlp_version(&managed)) {
        (Some(bundled_version), Some(managed_version)) => {
            bundled_is_newer(&bundled_version, &managed_version)
        }
        (Some(_), None) => true,
        _ => false,
    };

    let install_succeeded = if should_install {
        match install_bundled_ytdlp(&bundled, &managed) {
            Ok(()) => true,
            Err(error) => {
                eprintln!("Failed to activate bundled yt-dlp; using it directly: {error}");
                false
            }
        }
    } else {
        false
    };

    select_ytdlp_path(
        &bundled,
        &managed,
        should_install,
        install_succeeded,
        managed_available,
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
}
