//! Checks what an install downloads for viruses before anything of it is unpacked: Microsoft
//! Defender on Windows, ClamAV on Linux when it is there. Neither needs administrator rights.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use vl_core::settings::Settings;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Clean,
    /// Nobody could look at it, and why.
    Unchecked(String),
    /// What the scanner calls it.
    Threat(String),
}

/// How the message about a threat starts, so that the error screen knows it.
pub const STOPPED: &str = "The virus check stopped";

pub fn wanted(settings: &Settings) -> bool {
    settings.boolean("virusCheck", true)
}

/// Looks at one file, or at a folder with everything in it.
pub fn scan(path: &Path) -> Verdict {
    if !path.exists() {
        return Verdict::Threat("the file was taken away by your antivirus program".to_owned());
    }
    let (name, mut command) = match scanner(path) {
        Ok(found) => found,
        Err(why) => return Verdict::Unchecked(why),
    };
    let output = match command.stdin(Stdio::null()).output() {
        Ok(output) => output,
        Err(error) => return Verdict::Unchecked(format!("{name} did not start ({error})")),
    };
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if cfg!(target_os = "windows") {
        read_defender(output.status.code(), &text)
    } else {
        read_clam(output.status.code(), &text)
    }
}

/// Scans a file an install fetched. A file with a threat is deleted and ends the install.
/// `Ok(None)` is clean, `Ok(Some(why))` could not be checked.
pub fn check_download(path: &Path, name: &str) -> Result<Option<String>, String> {
    match scan(path) {
        Verdict::Clean => Ok(None),
        Verdict::Unchecked(why) => Ok(Some(why)),
        Verdict::Threat(threat) => {
            // A folder can hold more than what was fetched, so only a file goes.
            let gone = !path.exists() || std::fs::remove_file(path).is_ok();
            Err(format!(
                "{STOPPED} {name}: {threat}. {} Game ports and mods are sometimes flagged by mistake, so ask its author before you try again.",
                if gone {
                    "The download was deleted and nothing of it was installed."
                } else {
                    "Nothing of it was started, but its files are still in the port's folder."
                }
            ))
        }
    }
}

#[cfg(target_os = "windows")]
fn scanner(path: &Path) -> Result<(&'static str, std::process::Command), String> {
    let exe = defender().ok_or("Microsoft Defender is not on this PC")?;
    let mut command = vl_platform::command(exe);
    // Without this Defender would act on what it finds, which needs administrator rights.
    command
        .args(["-Scan", "-ScanType", "3", "-DisableRemediation", "-File"])
        .arg(path);
    Ok(("Microsoft Defender", command))
}

#[cfg(target_os = "windows")]
fn defender() -> Option<PathBuf> {
    let updated = std::env::var_os("ProgramData").and_then(|root| {
        let platform = PathBuf::from(root).join("Microsoft/Windows Defender/Platform");
        let mut versions: Vec<PathBuf> = std::fs::read_dir(platform)
            .ok()?
            .flatten()
            .map(|entry| entry.path().join("MpCmdRun.exe"))
            .filter(|exe| exe.is_file())
            .collect();
        versions.sort();
        versions.pop()
    });
    updated.or_else(|| {
        let exe =
            PathBuf::from(std::env::var_os("ProgramFiles")?).join("Windows Defender/MpCmdRun.exe");
        exe.is_file().then_some(exe)
    })
}

#[cfg(not(target_os = "windows"))]
fn scanner(path: &Path) -> Result<(&'static str, std::process::Command), String> {
    let exe = std::env::var_os("PATH")
        .into_iter()
        .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<PathBuf>>())
        .map(|dir| dir.join("clamscan"))
        .find(|exe| exe.is_file())
        .ok_or("ClamAV is not installed on this PC")?;
    let mut command = vl_platform::command(exe);
    // Its own limits are far below the size of a port, and it calls what is over them clean.
    command
        .args([
            "--recursive",
            "--infected",
            "--no-summary",
            "--max-filesize=2000M",
            "--max-scansize=2000M",
        ])
        .arg(path);
    Ok(("ClamAV", command))
}

fn read_defender(code: Option<i32>, text: &str) -> Verdict {
    // It also answers 2 when it could not scan at all, for example next to another antivirus.
    if text.contains("hr = 0x") || text.contains("[Failed]") {
        return Verdict::Unchecked("Microsoft Defender is turned off or could not scan".to_owned());
    }
    match code {
        Some(0) if text.contains("was skipped") => {
            Verdict::Unchecked("this folder is on Microsoft Defender's list to skip".to_owned())
        }
        Some(0) => Verdict::Clean,
        Some(2) => {
            let mut names: Vec<&str> = text
                .lines()
                .filter_map(|line| line.trim().strip_prefix("Threat ")?.split_once(':'))
                .map(|(_, name)| name.trim())
                .collect();
            names.dedup();
            Verdict::Threat(if names.is_empty() {
                "Microsoft Defender found a threat".to_owned()
            } else {
                format!("Microsoft Defender found {}", names.join(", "))
            })
        }
        _ => Verdict::Unchecked("Microsoft Defender did not finish".to_owned()),
    }
}

fn read_clam(code: Option<i32>, text: &str) -> Verdict {
    match code {
        Some(0) => Verdict::Clean,
        Some(1) => {
            let names: Vec<&str> = text
                .lines()
                .filter_map(|line| line.trim().strip_suffix(" FOUND")?.rsplit_once(": "))
                .map(|(_, name)| name)
                .collect();
            Verdict::Threat(format!("ClamAV found {}", names.join(", ")))
        }
        _ => Verdict::Unchecked(
            "ClamAV could not scan, often because its virus list was never downloaded".to_owned(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_threat_is_not_reported_as_a_launcher_bug() {
        let missing = std::env::temp_dir().join("vl-virus-test-that-is-not-there.zip");
        let error = check_download(&missing, "a.zip").unwrap_err();
        assert!(!crate::failure::classify_install(&error).offer_issue());
    }

    #[test]
    fn only_a_finished_scan_counts_as_clean() {
        let clean = "Scan starting...\nScan finished.\nScanning C:\\a.zip found no threats.";
        assert_eq!(read_defender(Some(0), clean), Verdict::Clean);
        let skipped = "Scan starting...\nScan finished.\nScanning C:\\a.zip was skipped.";
        assert!(matches!(
            read_defender(Some(0), skipped),
            Verdict::Unchecked(_)
        ));
        let failed = "CmdTool: Failed with hr = 0x800106ba. Check the log";
        assert!(matches!(
            read_defender(Some(2), failed),
            Verdict::Unchecked(_)
        ));
        assert!(matches!(read_defender(None, ""), Verdict::Unchecked(_)));
        let found = "Scanning C:\\a.zip found 1 threats.\nThreat                  : Trojan:Win32/Fake\nResources               : 1 total";
        assert_eq!(
            read_defender(Some(2), found),
            Verdict::Threat("Microsoft Defender found Trojan:Win32/Fake".to_owned())
        );

        assert_eq!(read_clam(Some(0), ""), Verdict::Clean);
        assert_eq!(
            read_clam(Some(1), "/tmp/a.zip: Win.Test.EICAR_HDB-1 FOUND\n"),
            Verdict::Threat("ClamAV found Win.Test.EICAR_HDB-1".to_owned())
        );
        assert!(matches!(read_clam(Some(2), ""), Verdict::Unchecked(_)));
    }
}
