//! Best-effort HidHide integration: while remaps are active, hide physical gamepads from other
//! applications so games only see the virtual (remapped) pad.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub fn cli_path() -> Option<PathBuf> {
    let program_files = std::env::var_os("ProgramFiles")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
    find_cli(&program_files)
}

/// Newer versions put their programs into a folder for the kind of processor.
fn find_cli(program_files: &Path) -> Option<PathBuf> {
    [
        "Nefarius Software Solutions",
        "Nefarius Software Solutions e.U.",
    ]
    .into_iter()
    .flat_map(|company| {
        let folder = program_files.join(company).join("HidHide");
        ["x64", "", "ARM64"].map(|kind| folder.join(kind).join("HidHideCLI.exe"))
    })
    .find(|path| path.is_file())
}

pub fn installed() -> bool {
    // Hiding is driven through HidHideCLI, so the driver alone is not enough to be useful.
    cli_path().is_some()
}

/// Device instance paths reported by `HidHideCLI --dev-gaming` for present gaming devices.
pub fn parse_gaming_devices(output: &str) -> Vec<String> {
    let start = match output.find('[') {
        Some(index) => index,
        None => return Vec::new(),
    };
    let end = match output.rfind(']') {
        Some(index) if index > start => index,
        _ => return Vec::new(),
    };
    let Ok(list) = serde_json::from_str::<serde_json::Value>(&output[start..=end]) else {
        return Vec::new();
    };
    let Some(items) = list.as_array() else {
        return Vec::new();
    };
    let mut paths = Vec::new();
    for item in items {
        if item.get("present").and_then(|v| v.as_bool()) != Some(true) {
            continue;
        }
        let description = item
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if description.contains("ViceLauncher") || description.contains("ViGEm") {
            continue;
        }
        for key in ["deviceInstancePath", "xusbDeviceInstancePath"] {
            if let Some(path) = item.get(key).and_then(|v| v.as_str()) {
                let path = path.trim();
                if !path.is_empty() && !paths.iter().any(|existing| existing == path) {
                    paths.push(path.to_owned());
                }
            }
        }
    }
    paths
}

fn run(cli: &PathBuf, args: &[String]) -> Result<String, String> {
    let output = vl_platform::command(cli)
        .args(args)
        .output()
        .map_err(|error| format!("could not run HidHideCLI: {error}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        Err(format!(
            "HidHideCLI exited with {}: {}",
            output.status,
            text.trim().lines().next().unwrap_or("")
        ))
    }
}

pub struct HidHide {
    active: bool,
    note: String,
    /// Device entries this process added so they can be removed again.
    added_devices: Vec<String>,
    /// The cloak was off before this process turned it on.
    cloaked: bool,
    last_attempt: Option<Instant>,
    /// What to undo, kept on disk so a crash never leaves a controller hidden.
    record: PathBuf,
}

/// Paths in `HidHideCLI --dev-list`, printed as `--dev-hide "path"` lines.
fn already_hidden(output: &str, path: &str) -> bool {
    output
        .lines()
        .filter_map(|line| line.split('"').nth(1))
        .any(|hidden| hidden.eq_ignore_ascii_case(path))
}

impl HidHide {
    pub fn new(local_root: &Path) -> Self {
        let record = local_root.join("cache").join("hidhide.json");
        let mut hidhide = Self {
            active: false,
            note: String::new(),
            added_devices: Vec::new(),
            cloaked: false,
            last_attempt: None,
            record,
        };
        hidhide.undo_after_crash();
        hidhide
    }

    fn undo_after_crash(&mut self) {
        let Some(saved) = std::fs::read_to_string(&self.record)
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        else {
            return;
        };
        self.added_devices = saved["devices"]
            .as_array()
            .map(|list| {
                list.iter()
                    .filter_map(|path| path.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        self.cloaked = saved["cloaked"].as_bool().unwrap_or(false);
        self.active = true;
        self.show_physical();
    }

    fn save_record(&self) {
        if let Some(dir) = self.record.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let body = serde_json::json!({ "devices": self.added_devices, "cloaked": self.cloaked });
        let _ = std::fs::write(&self.record, body.to_string());
    }

    /// Hides controllers that joined since the first pass.
    pub fn relist(&mut self) {
        self.active = false;
        self.last_attempt = None;
        let _ = self.hide_physical();
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Hides every present gaming device from other apps and enables the cloak.
    pub fn hide_physical(&mut self) -> String {
        if self.active {
            return String::new();
        }
        if self
            .last_attempt
            .is_some_and(|last| last.elapsed() < Duration::from_secs(3))
        {
            return self.note.clone();
        }
        self.last_attempt = Some(Instant::now());
        let Some(cli) = cli_path() else {
            self.note = "HidHide is not installed. Games still see the physical pad, so remapped buttons are not replaced. Install HidHide from the driver card.".to_owned();
            return self.note.clone();
        };
        let run_all = |this: &mut Self| -> Result<(), String> {
            if let Ok(exe) = std::env::current_exe() {
                run(&cli, &["--app-reg".to_owned(), exe.display().to_string()])?;
            }
            let listing = run(&cli, &["--dev-gaming".to_owned()])?;
            // Only what this process changes is undone later.
            let hidden = run(&cli, &["--dev-list".to_owned()]).unwrap_or_default();
            for path in parse_gaming_devices(&listing) {
                if already_hidden(&hidden, &path) {
                    continue;
                }
                this.added_devices.push(path.clone());
                this.save_record();
                run(&cli, &["--dev-hide".to_owned(), path])?;
            }
            let state = run(&cli, &["--cloak-state".to_owned()]).unwrap_or_default();
            if !state.contains("--cloak-on") {
                this.cloaked = true;
                this.save_record();
                run(&cli, &["--cloak-on".to_owned()])?;
            }
            Ok(())
        };
        match run_all(self) {
            Ok(()) => {
                self.active = true;
                self.note.clear();
            }
            Err(error) => {
                // Undo whatever part succeeded so physical controllers are never left hidden
                // without a replacement virtual pad.
                self.active = true;
                self.show_physical();
                self.note = format!(
                    "HidHide could not hide the physical controller ({error}). Games may see both the physical and remapped buttons."
                );
            }
        }
        self.note.clone()
    }

    /// Makes hidden devices visible to other apps again and removes the entries we added.
    pub fn show_physical(&mut self) {
        let was_active = self.active;
        self.active = false;
        self.note.clear();
        if !was_active {
            return;
        }
        if let Some(cli) = cli_path() {
            for path in self.added_devices.drain(..) {
                let _ = run(&cli, &["--dev-unhide".to_owned(), path]);
            }
            if self.cloaked {
                let _ = run(&cli, &["--cloak-off".to_owned()]);
            }
        }
        self.cloaked = false;
        self.added_devices.clear();
        let _ = std::fs::remove_file(&self.record);
    }

    pub fn note(&self) -> String {
        self.note.clone()
    }
}

impl Drop for HidHide {
    fn drop(&mut self) {
        // Never leave physical controllers hidden after ViceLauncher closes.
        self.show_physical();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_program_is_found_in_old_and_new_places() {
        let root = std::env::temp_dir().join(format!("vl-hidhide-{}", std::process::id()));
        let folder = root.join("Nefarius Software Solutions").join("HidHide");
        std::fs::create_dir_all(folder.join("x64")).unwrap();
        assert_eq!(find_cli(&root), None);
        let old = folder.join("HidHideCLI.exe");
        std::fs::write(&old, "").unwrap();
        assert!(find_cli(&root).unwrap().is_file());
        let new = folder.join("x64").join("HidHideCLI.exe");
        std::fs::write(&new, "").unwrap();
        assert_eq!(find_cli(&root), Some(new));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn devices_the_user_hid_are_recognised() {
        let list = "--dev-hide \"HID\\VID_054C&PID_0CE6\\1\"\r\n";
        assert!(already_hidden(list, r"hid\vid_054c&pid_0ce6\1"));
        assert!(!already_hidden(list, r"HID\VID_054C&PID_0CE6\2"));
    }

    #[test]
    fn gaming_device_listing_is_parsed_and_filtered() {
        let sample = r#"[
            { "present" : true, "gamingDevice" : true, "description" : "DualSense Wireless Controller", "deviceInstancePath" : "HID\\VID_054C&PID_0CE6\\1", "xusbDeviceInstancePath" : "" },
            { "present" : true, "gamingDevice" : true, "description" : "Xbox Controller", "deviceInstancePath" : "HID\\VID_045E&PID_0B13\\2", "xusbDeviceInstancePath" : "USB\\VID_045E&PID_0B13\\3" },
            { "present" : false, "gamingDevice" : true, "description" : "Absent", "deviceInstancePath" : "HID\\ABSENT\\4" },
            { "present" : true, "gamingDevice" : true, "description" : "ViceLauncher Virtual Pad", "deviceInstancePath" : "HID\\VIRTUAL\\5" }
        ]"#;
        let paths = parse_gaming_devices(sample);
        assert_eq!(
            paths,
            vec![
                r"HID\VID_054C&PID_0CE6\1".to_owned(),
                r"HID\VID_045E&PID_0B13\2".to_owned(),
                r"USB\VID_045E&PID_0B13\3".to_owned()
            ]
        );
        assert!(parse_gaming_devices("not json").is_empty());
    }
}
