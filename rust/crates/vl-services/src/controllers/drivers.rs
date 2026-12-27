//! Virtual-input driver checks and installers for Windows (ViGEmBus + HidHide) and Linux (uinput).

use crate::progress::Reporter;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriverStatus {
    pub id: &'static str,
    pub title: String,
    pub ok: bool,
    pub installable: bool,
    pub detail: String,
    pub action: Option<String>,
    pub note: String,
}

#[cfg(target_os = "windows")]
mod platform {
    use super::DriverStatus;
    use crate::controllers::hidhide;
    use crate::progress::Reporter;
    use std::path::PathBuf;

    fn system_root() -> PathBuf {
        std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
    }

    fn vigem_installed() -> bool {
        system_root()
            .join("System32")
            .join("drivers")
            .join("ViGEmBus.sys")
            .is_file()
    }

    fn vigem_status() -> DriverStatus {
        let ok = vigem_installed();
        DriverStatus {
            id: "vigem",
            title: "ViGEmBus 虚拟手柄".to_owned(),
            ok,
            installable: !ok,
            detail: if ok {
                "已安装。游戏会将映射后的按键和 Switch 2 手柄识别为 Xbox 手柄输入。"
                    .to_owned()
            } else {
                "未安装。安装后游戏才能识别映射后的按键和 Switch 2 手柄。"
                    .to_owned()
            },
            action: (!ok).then(|| "安装 ViGEmBus".to_owned()),
            note: "PS5 和 Xbox 手柄使用 Windows 内置驱动程序。Switch 2 手柄通过低功耗蓝牙连接，使用 switch2controllerpc 的协议。".to_owned(),
        }
    }

    fn hidhide_status() -> DriverStatus {
        let ok = hidhide::installed();
        DriverStatus {
            id: "hidhide",
            title: "HidHide（隐藏实体手柄）".to_owned(),
            ok,
            installable: !ok,
            detail: if ok {
                "已安装。按键映射生效时会对游戏隐藏实体手柄，避免同时发送映射前后的两组按键。"
                    .to_owned()
            } else {
                "未安装。映射生效时游戏仍能检测到实体手柄，导致映射前后的按键同时触发。安装 HidHide 后可避免重复输入。"
                    .to_owned()
            },
            action: (!ok).then(|| "安装 HidHide".to_owned()),
            note: "HidHide 是 Nefarius 提供的已签名筛选驱动程序。安装后可能需要重启。".to_owned(),
        }
    }

    pub fn statuses() -> Vec<DriverStatus> {
        vec![vigem_status(), hidhide_status()]
    }

    pub fn installed(id: &str) -> bool {
        match id {
            "vigem" => vigem_installed(),
            "hidhide" => hidhide::installed(),
            _ => false,
        }
    }

    fn has_winget() -> bool {
        vl_platform::command("winget")
            .arg("--version")
            .output()
            .map(|out| out.status.success())
            .unwrap_or(false)
    }

    fn winget_install(package: &str, progress: &Reporter) -> Result<(), String> {
        progress.progress(None, format!("正在使用 winget 安装 {package}…"));
        let output = vl_platform::command("winget")
            .args([
                "install",
                "--id",
                package,
                "--exact",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements",
                "--disable-interactivity",
            ])
            .output()
            .map_err(|error| format!("无法运行 winget。{error}"))?;
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        for line in text.lines().filter(|line| !line.trim().is_empty()).take(40) {
            progress.log(line.trim());
        }
        if output.status.success() {
            Ok(())
        } else {
            Err(format!("winget 已退出，状态为 {}", output.status))
        }
    }

    fn latest_asset(repo: &str, matches: impl Fn(&str) -> bool) -> Result<String, String> {
        let release = crate::net::get_json(
            &format!("https://api.github.com/repos/{repo}/releases/latest"),
            None,
        )?;
        release
            .get("assets")
            .and_then(|assets| assets.as_array())
            .and_then(|assets| {
                assets.iter().find_map(|asset| {
                    let name = asset.get("name").and_then(|v| v.as_str())?;
                    if !matches(name) {
                        return None;
                    }
                    asset
                        .get("browser_download_url")
                        .and_then(|v| v.as_str())
                        .map(str::to_owned)
                })
            })
            .ok_or_else(|| format!("未在 {repo} 发布页中找到匹配的安装包"))
    }

    fn download(url: &str, file_name: &str, progress: &Reporter) -> Result<PathBuf, String> {
        let target = std::env::temp_dir().join(file_name);
        progress.progress(None, format!("正在下载 {file_name}…"));
        crate::net::download_to(url, &target, None, &mut |done, total| {
            let percent = total
                .filter(|total| *total > 0)
                .map(|total| done as f64 / total as f64 * 100.0);
            progress.progress(percent, format!("正在下载 {file_name}…"));
        })?;
        Ok(target)
    }

    fn run_elevated(script: &str, progress: &Reporter) -> Result<(), String> {
        progress.progress(None, "正在等待 Windows 管理员授权…");
        let status = vl_platform::command("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", script])
            .status()
            .map_err(|error| format!("无法启动安装程序。{error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("安装程序未能完成安装".to_owned())
        }
    }

    fn install_vigem(progress: &Reporter) -> Result<String, String> {
        if vigem_installed() {
            return Ok("ViGEmBus 已安装。".to_owned());
        }
        let mut last_error = String::new();
        if has_winget() {
            match winget_install("ViGEm.ViGEmBus", progress) {
                Ok(()) => {}
                Err(error) => {
                    progress.log(format!("winget 未能安装 ViGEmBus。{error}"));
                    last_error = error;
                }
            }
        } else {
            last_error = "无法使用 winget".to_owned();
        }
        if !vigem_installed() {
            let url = latest_asset("nefarius/ViGEmBus", |name| {
                let lower = name.to_ascii_lowercase();
                lower.starts_with("vigembus_") && lower.ends_with(".exe")
            })?;
            let exe = download(&url, "ViGEmBus_setup.exe", progress)?;
            let script = format!(
                "Start-Process -FilePath \"{}\" -Verb RunAs -Wait",
                exe.display()
            );
            run_elevated(&script, progress).map_err(|error| {
                format!(
                    "{error}（{last_error}）。请从 https://github.com/nefarius/ViGEmBus/releases 手动安装 ViGEmBus，然后重新检查。"
                )
            })?;
        }
        if vigem_installed() {
            Ok("ViGEmBus 已安装。虚拟手柄已就绪。".to_owned())
        } else {
            Err("安装程序已结束，但仍未检测到 ViGEmBus。请重启 Windows，或从 https://github.com/nefarius/ViGEmBus/releases 重新安装。".to_owned())
        }
    }

    fn install_hidhide(progress: &Reporter) -> Result<String, String> {
        if hidhide::installed() {
            return Ok("HidHide 已安装。".to_owned());
        }
        let mut last_error = String::new();
        if has_winget() {
            match winget_install("Nefarius.HidHide", progress) {
                Ok(()) => {}
                Err(error) => {
                    progress.log(format!("winget 未能安装 HidHide。{error}"));
                    last_error = error;
                }
            }
        } else {
            last_error = "无法使用 winget".to_owned();
        }
        if !hidhide::installed() {
            let url = latest_asset("nefarius/HidHide", |name| {
                let lower = name.to_ascii_lowercase();
                lower.starts_with("hidhide_") && lower.ends_with("_x64.exe")
            })?;
            let exe = download(&url, "HidHide_x64.exe", progress)?;
            let script = format!(
                "Start-Process -FilePath \"{}\" -Verb RunAs -Wait",
                exe.display()
            );
            run_elevated(&script, progress).map_err(|error| {
                format!(
                    "{error}（{last_error}）。请从 https://github.com/nefarius/HidHide/releases 手动安装 HidHide，然后重新检查。"
                )
            })?;
        }
        if hidhide::installed() {
            Ok("HidHide 已安装。如有提示，请重启 Windows，之后映射的按键会替代实体按键。".to_owned())
        } else {
            Err("安装程序已结束，但仍未检测到 HidHide。请重启 Windows，或从 https://github.com/nefarius/HidHide/releases 安装。".to_owned())
        }
    }

    pub fn install(id: &str, progress: &Reporter) -> Result<String, String> {
        match id {
            "vigem" => install_vigem(progress),
            "hidhide" => install_hidhide(progress),
            other => Err(format!("未知驱动程序：{other}")),
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::DriverStatus;
    use crate::progress::Reporter;
    use std::fs;
    use std::io::Write as _;
    use std::path::Path;

    pub fn installed(id: &str) -> bool {
        if id != "uinput" {
            return false;
        }
        let path = Path::new("/dev/uinput");
        path.exists()
            && fs::OpenOptions::new()
                .write(true)
                .open(path)
                .map(|mut file| file.flush().is_ok())
                .unwrap_or(false)
    }

    fn module_loaded() -> bool {
        fs::read_to_string("/proc/misc")
            .map(|text| text.lines().any(|line| line.contains("uinput")))
            .unwrap_or(false)
            || Path::new("/sys/module/uinput").exists()
    }

    fn switch2_note() -> String {
        "ViceLauncher 通过低功耗蓝牙直接连接 Switch 2 Pro 手柄。请让手柄进入配对模式。"
            .to_owned()
    }

    pub fn statuses() -> Vec<DriverStatus> {
        let path = Path::new("/dev/uinput");
        let (ok, detail, action) = if installed("uinput") {
            (
                true,
                "uinput 已就绪，可以使用虚拟手柄和键盘输出。".to_owned(),
                None,
            )
        } else if path.exists() {
            (
                false,
                "uinput 已存在，但当前用户无法写入 /dev/uinput。请安装 udev 规则以允许虚拟输入。"
                    .to_owned(),
                Some("修复 uinput 访问权限".to_owned()),
            )
        } else if module_loaded() {
            (
                false,
                "内核模块已加载，但缺少 /dev/uinput。请安装 udev 规则并重新加载 udev。"
                    .to_owned(),
                Some("修复 uinput 访问权限".to_owned()),
            )
        } else {
            (
                false,
                "uinput 内核模块尚未加载。安装时将加载该模块并添加 udev 规则。"
                    .to_owned(),
                Some("启用 uinput".to_owned()),
            )
        };
        vec![DriverStatus {
            id: "uinput",
            title: "uinput 虚拟手柄".to_owned(),
            ok,
            installable: !ok,
            detail,
            action,
            note: switch2_note(),
        }]
    }

    pub fn install(id: &str, progress: &Reporter) -> Result<String, String> {
        if id != "uinput" {
            return Err(format!("未知驱动程序：{id}"));
        }
        super::super::linux::enable_uinput(progress)
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
mod platform {
    use super::DriverStatus;
    use crate::progress::Reporter;

    pub fn statuses() -> Vec<DriverStatus> {
        vec![DriverStatus {
            id: "virtual",
            title: "虚拟手柄".to_owned(),
            ok: false,
            installable: false,
            detail: "仅 Windows 和 Linux 支持虚拟手柄。".to_owned(),
            action: None,
            note: String::new(),
        }]
    }

    pub fn installed(_id: &str) -> bool {
        false
    }

    pub fn install(_id: &str, _progress: &Reporter) -> Result<String, String> {
        Err("仅 Windows 和 Linux 支持虚拟手柄。".to_owned())
    }
}

pub fn statuses() -> Vec<DriverStatus> {
    platform::statuses()
}

pub fn installed(id: &str) -> bool {
    platform::installed(id)
}

pub fn install(id: &str, progress: &Reporter) -> Result<String, String> {
    platform::install(id, progress)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_have_ids_and_actions_only_when_missing() {
        let statuses = statuses();
        assert!(!statuses.is_empty());
        let mut seen = std::collections::HashSet::new();
        for status in statuses {
            assert!(!status.title.is_empty());
            assert!(!status.detail.is_empty());
            assert!(!status.note.is_empty());
            assert!(seen.insert(status.id));
            assert_eq!(status.action.is_some(), !status.ok && status.installable);
        }
    }
}
