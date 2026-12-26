//! Screenshots taken while a port runs (`SessionShots` + `SessionRecorder.Capture` in C#).

use std::path::{Path, PathBuf};
use vl_core::settings::Settings;

/// A very short interval must not fill the disk in a long session.
pub const SESSION_MAX: usize = 60;
/// Wide enough to see the frame, small enough to keep and to share.
const KEPT_WIDTH: u32 = 960;

/// A usable interval: 15 seconds to two hours, rounded to a hundredth of a minute.
pub fn interval_minutes(settings: &Settings) -> f64 {
    let minutes = settings.float("sessionShotMinutes", 12.0);
    if minutes.is_finite() && minutes > 0.0 {
        ((minutes * 100.0).round() / 100.0).clamp(0.25, 120.0)
    } else {
        12.0
    }
}

/// Where a report's screenshots live: beside the report itself.
pub fn folder(local_root: &Path, port_id: &str) -> PathBuf {
    local_root.join("sessions").join(port_id.trim())
}

/// The file behind one of a report's screenshot names. Only a plain file name is accepted, so an
/// edited report can never point the launcher, or a share, at some other file.
pub fn path(local_root: &Path, port_id: &str, name: &str) -> Option<PathBuf> {
    let name = name.trim();
    let plain = !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', ':']);
    plain
        .then(|| folder(local_root, port_id).join(name))
        .filter(|path| path.is_file())
}

/// Captures the running game into `target` as a share-sized PNG.
pub(crate) fn capture(pid: u32, target: &Path) -> bool {
    if let Some(parent) = target.parent()
        && std::fs::create_dir_all(parent).is_err()
    {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        vl_platform::desktop::capture_game_window(pid)
            .and_then(|frame| image::RgbImage::from_raw(frame.width, frame.height, frame.rgb))
            .is_some_and(|full| save_small(full, target))
    }
    #[cfg(not(target_os = "windows"))]
    {
        // Wayland has no per-window capture without a prompt, so this is the whole screen.
        let _ = pid;
        if !vl_platform::desktop::capture_screen_to(target) {
            return false;
        }
        if let Ok(full) = image::open(target) {
            save_small(full.into_rgb8(), target);
        }
        true
    }
}

fn save_small(full: image::RgbImage, target: &Path) -> bool {
    let (width, height) = full.dimensions();
    let small = if width > KEPT_WIDTH {
        let scaled = (u64::from(height) * u64::from(KEPT_WIDTH) / u64::from(width)).max(1) as u32;
        image::imageops::thumbnail(&full, KEPT_WIDTH, scaled)
    } else {
        full
    };
    small
        .save_with_format(target, image::ImageFormat::Png)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_is_clamped_and_falls_back() {
        let minutes = |raw: &str| {
            interval_minutes(
                &Settings::parse(&format!("{{\"sessionShotMinutes\":{raw}}}")).unwrap(),
            )
        };
        assert_eq!(minutes("0.1"), 0.25);
        assert_eq!(minutes("7"), 7.0);
        assert_eq!(minutes("999"), 120.0);
        assert_eq!(minutes("-1"), 12.0);
        assert_eq!(interval_minutes(&Settings::empty()), 12.0);
    }

    #[test]
    fn only_plain_names_inside_the_port_folder_resolve() {
        let root = std::env::temp_dir().join(format!("vl-shots-{}", std::process::id()));
        let dir = folder(&root, "vodka");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a-1.png"), b"x").unwrap();
        std::fs::write(root.join("secret.png"), b"x").unwrap();
        assert_eq!(path(&root, "vodka", "a-1.png"), Some(dir.join("a-1.png")));
        assert_eq!(path(&root, "vodka", "../../secret.png"), None);
        assert_eq!(path(&root, "vodka", "missing.png"), None);
        let absolute = root.join("secret.png");
        assert_eq!(path(&root, "vodka", &absolute.to_string_lossy()), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn kept_screenshots_are_at_most_960_wide() {
        let target = std::env::temp_dir().join(format!("vl-shot-{}.png", std::process::id()));
        assert!(save_small(image::RgbImage::new(1920, 1080), &target));
        assert_eq!(image::image_dimensions(&target).unwrap(), (960, 540));
        let _ = std::fs::remove_file(&target);
    }
}
