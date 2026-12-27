//! Dependency check + one-click setup (Git, Rust, VC++ runtime, DXC).
//!
//! Checks mirror the Windows client's `Toolchain.cs` / `VcRuntime.cs`. Installs run only on
//! Windows; on Linux they return the distro command to run instead.

use crate::progress::Reporter;
#[cfg(any(target_os = "windows", test))]
use serde_json::Value;
#[cfg(target_os = "windows")]
use std::fs;
use std::path::PathBuf;
#[cfg(target_os = "windows")]
use std::process::Command;
use std::process::Stdio;

#[derive(Clone, Debug, Default)]
pub struct DepItem {
    pub id: String,
    pub name: String,
    pub ok: bool,
    pub detail: String,
    pub installable: bool,
}

const IDS: [&str; 5] = ["git", "rust", "vcredist", "dxc", NV_HEAP];

/// A driver setting that LARP ports crash or refuse to start without on NVIDIA cards.
pub const NV_HEAP: &str = "nvheap";
/// The command line flag that changes it, for the copy of the launcher Windows gives
/// administrator rights.
pub const NV_HEAP_FLAG: &str = "--nvidia-heap";
/// The driver goes by file name, so one setting covers every port with that program. The second
/// one is what larp-more-better runs on AMD Zen 5 processors.
const NV_HEAP_EXES: [&str; 6] = [
    "larp.exe",
    "larp-znver5.exe",
    "kestrel-next.exe",
    "coroq-engine.exe",
    "tequila.exe",
    "victory-suspect.exe",
];

/// How much LARP's own guide asks for: 1024 MB on cards with up to 10 GB, else 2048 MB.
fn nv_heap_mb(vram_gb: i32) -> u32 {
    if (1..=10).contains(&vram_gb) {
        1024
    } else {
        2048
    }
}

fn nv_heap_needed() -> u32 {
    let vram = crate::score::gpu_adapters()
        .into_iter()
        .find(|(name, _)| name.to_ascii_uppercase().contains("NVIDIA"))
        .map_or(0, |(_, vram)| vram);
    nv_heap_mb(vram)
}

/// Runs in the copy of the launcher with administrator rights.
pub fn raise_nv_heap() -> Result<String, String> {
    let mb = nv_heap_needed();
    vl_platform::nvidia::raise_shader_heap(&NV_HEAP_EXES, mb)?;
    Ok(format!("NVIDIA 着色器堆已设为 {mb} MB。"))
}

fn dep_name(id: &str) -> &'static str {
    match id {
        "git" => "Git",
        "rust" => "Rust",
        "vcredist" => "Visual C++ 运行库",
        "dxc" => "DirectX Shader Compiler",
        NV_HEAP => "NVIDIA 着色器堆",
        _ => "依赖组件",
    }
}

fn item(id: &str, ok: bool, detail: impl Into<String>, installable: bool) -> DepItem {
    DepItem {
        id: id.to_owned(),
        name: dep_name(id).to_owned(),
        ok,
        detail: detail.into(),
        installable,
    }
}

fn installable_for(id: &str, winget: bool) -> bool {
    if !cfg!(target_os = "windows") {
        return false;
    }
    match id {
        "git" => winget,
        // Rust falls back to rustup-init.exe; vcredist and dxc download directly.
        "rust" | "vcredist" | "dxc" | NV_HEAP => true,
        _ => false,
    }
}

/// True when this PC can install `id` automatically.
pub fn can_install(id: &str) -> bool {
    let id = id.trim().to_ascii_lowercase();
    if !IDS.contains(&id.as_str()) {
        return false;
    }
    match id.as_str() {
        "git" if cfg!(target_os = "windows") => has_winget(),
        "rust" | "vcredist" | "dxc" | NV_HEAP if cfg!(target_os = "windows") => true,
        _ => false,
    }
}

/// Checks what a source build or a run may need. The NVIDIA setting is listed only on a PC with
/// an NVIDIA card.
pub fn check() -> Vec<DepItem> {
    let winget = cfg!(target_os = "windows") && has_winget();
    let mut items = vec![
        check_git(winget),
        check_rust(winget),
        check_vcredist(winget),
        check_dxc(winget),
    ];
    items.extend(check_nv_heap());
    items
}

fn check_nv_heap() -> Option<DepItem> {
    let lowest = NV_HEAP_EXES
        .iter()
        .filter_map(|exe| vl_platform::nvidia::shader_heap_mb(exe))
        .min()?;
    let needed = nv_heap_needed();
    let ok = lowest >= needed;
    let detail = if ok {
        format!("已为 LARP 系列移植版分配 {lowest} MB")
    } else {
        format!(
            "LARP 系列移植版需要 {needed} MB，但驱动程序仅分配了 {lowest} MB，运行时可能崩溃。{}",
            if vl_platform::is_administrator() {
                "Windows 会请求一次授权。"
            } else {
                "当前 Windows 账号没有管理员权限，修改该设置需要管理员密码。"
            }
        )
    };
    Some(item(NV_HEAP, ok, detail, installable_for(NV_HEAP, false)))
}

/// Starts this launcher once more with administrator rights, only to change the setting.
#[cfg(any(target_os = "windows", test))]
fn nv_heap_script(launcher: &std::path::Path) -> String {
    format!(
        "$ErrorActionPreference = 'Stop'; Start-Process -FilePath '{}' -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList '{NV_HEAP_FLAG}'",
        launcher.display().to_string().replace('\'', "''")
    )
}

#[cfg(target_os = "windows")]
fn install_nv_heap(progress: &Reporter) -> Result<String, String> {
    let launcher = std::env::current_exe().map_err(|error| error.to_string())?;
    progress.progress(None, "正在等待 Windows 管理员授权…");
    let mut command = vl_platform::command("powershell");
    command.args(["-NoProfile", "-NonInteractive", "-Command"]);
    command.arg(nv_heap_script(&launcher));
    let ran = run_streaming(command, progress);
    // The driver has the last word, whatever the program answered.
    match check_nv_heap() {
        Some(heap) if heap.ok => Ok(format!("NVIDIA 着色器堆已设置。{}。", heap.detail)),
        _ => Err(format!(
            "NVIDIA 着色器堆未更改，LARP 系列移植版可能崩溃。{}{}",
            if vl_platform::is_administrator() {
                "请在“设置 → 运行环境”中点击“修复”，并在 Windows 提示时允许操作。"
            } else {
                "更改此设置需要 Windows 管理员密码。"
            },
            ran.err()
                .map(|error| format!(" {error}"))
                .unwrap_or_default()
        )),
    }
}

/// Run `program args` without a console window; `Some(stdout)` on exit code 0.
fn probe_all(program: &str, args: &[&str]) -> Option<String> {
    let mut command = vl_platform::command(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let output = command.output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn probe(program: &str, args: &[&str]) -> Option<String> {
    let text = probe_all(program, args)?;
    let first = text.lines().next().unwrap_or("").trim();
    (!first.is_empty()).then(|| first.to_owned())
}

fn has_winget() -> bool {
    static FOUND: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *FOUND.get_or_init(|| probe("winget", &["--version"]).is_some())
}

// ------------------------------------------------------------------------------------ checks

fn check_git(winget: bool) -> DepItem {
    match find_git_version() {
        Some(version) => item("git", true, version, installable_for("git", winget)),
        None => item(
            "git",
            false,
            missing_detail("git", "在 PATH 中未找到。"),
            installable_for("git", winget),
        ),
    }
}

fn find_git_version() -> Option<String> {
    if let Some(line) = probe("git", &["--version"]) {
        return Some(line);
    }
    #[cfg(target_os = "windows")]
    for candidate in git_candidates() {
        if candidate.is_file()
            && let Some(line) = probe(&candidate.to_string_lossy(), &["--version"])
        {
            return Some(line);
        }
    }
    None
}

#[cfg(target_os = "windows")]
fn git_candidates() -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    for key in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(root) = std::env::var_os(key) {
            roots.push(PathBuf::from(root));
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let local = PathBuf::from(local);
        roots.push(local.join("Programs"));
        roots.push(local.join("Microsoft").join("WinGet").join("Links"));
    }
    let mut out = Vec::new();
    for root in roots {
        out.push(root.join("Git").join("cmd").join("git.exe"));
        out.push(root.join("Git").join("bin").join("git.exe"));
        out.push(root.join("git.exe"));
    }
    out
}

fn check_rust(winget: bool) -> DepItem {
    let installable = installable_for("rust", winget);
    if let Some(line) = probe("cargo", &["--version"]).or_else(|| probe("rustc", &["--version"])) {
        return item("rust", true, line, installable);
    }
    #[cfg(target_os = "windows")]
    if let Some(home) = std::env::var_os("USERPROFILE") {
        let bin = PathBuf::from(home).join(".cargo").join("bin");
        for exe in ["cargo.exe", "rustc.exe"] {
            let path = bin.join(exe);
            if path.is_file()
                && let Some(line) = probe(&path.to_string_lossy(), &["--version"])
            {
                return item("rust", true, line, installable);
            }
        }
    }
    item(
        "rust",
        false,
        missing_detail("rust", "未找到 cargo 或 rustc。"),
        installable,
    )
}

fn check_vcredist(winget: bool) -> DepItem {
    let installable = installable_for("vcredist", winget);
    #[cfg(target_os = "windows")]
    {
        if vc_runtime_installed() {
            item(
                "vcredist",
                true,
                "已安装（vcruntime140.dll、msvcp140.dll）",
                installable,
            )
        } else {
            item(
                "vcredist",
                false,
                "System32 中缺少 vcruntime140.dll 或 msvcp140.dll",
                installable,
            )
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = installable;
        item("vcredist", true, "当前系统无需安装", false)
    }
}

#[cfg(target_os = "windows")]
fn vc_runtime_installed() -> bool {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let system = PathBuf::from(root).join("System32");
    system.join("vcruntime140.dll").is_file() && system.join("msvcp140.dll").is_file()
}

fn check_dxc(winget: bool) -> DepItem {
    match find_dxc() {
        Some(path) => item(
            "dxc",
            true,
            path.display().to_string(),
            installable_for("dxc", winget),
        ),
        None => item(
            "dxc",
            false,
            missing_detail("dxc", "未找到符合版本要求的 dxc。"),
            installable_for("dxc", winget),
        ),
    }
}

/// Whether this compiler knows HLSL 2021 and shader model 6.6, which ports ask for. The one in
/// older Windows SDKs starts fine and then turns every shader down.
fn dxc_is_current(dxc: &std::path::Path) -> bool {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let file = std::env::temp_dir().join(format!(
        "vicelauncher-dxc-{}-{}.hlsl",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    if std::fs::write(&file, "[numthreads(1, 1, 1)] void main() {}\n").is_err() {
        return false;
    }
    let works = vl_platform::command(dxc)
        .args(["-nologo", "-T", "cs_6_6", "-E", "main", "-HV", "2021"])
        .arg(&file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    let _ = std::fs::remove_file(&file);
    works
}

/// Every dxc on this PC, the preferred one first.
#[cfg(target_os = "windows")]
fn dxc_candidates() -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    if let Some(named) = std::env::var_os("DXC") {
        found.push(PathBuf::from(named));
    }
    if let Some(paths) = std::env::var_os("PATH") {
        found.extend(std::env::split_paths(&paths).map(|dir| dir.join("dxc.exe")));
    }
    let mut kits: Vec<PathBuf> = Vec::new();
    for key in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(root) = std::env::var_os(key) {
            let bin = PathBuf::from(root)
                .join("Windows Kits")
                .join("10")
                .join("bin");
            if let Ok(entries) = fs::read_dir(&bin) {
                kits.extend(
                    entries
                        .flatten()
                        .map(|entry| entry.path().join("x64").join("dxc.exe")),
                );
            }
        }
    }
    kits.sort();
    found.extend(kits.into_iter().rev());
    // All three files, so an extraction that was cut short does not count as installed.
    let local = vl_platform::app_local_root().join("tools").join("dxc");
    if ["dxc.exe", "dxcompiler.dll", "dxil.dll"]
        .iter()
        .all(|name| local.join(name).is_file())
    {
        found.push(local.join("dxc.exe"));
    }
    found.retain(|path| path.is_file());
    found
}

#[cfg(not(target_os = "windows"))]
fn dxc_candidates() -> Vec<PathBuf> {
    let named = std::env::var_os("DXC")
        .map(PathBuf::from)
        .filter(|path| path.is_file());
    named.into_iter().chain([PathBuf::from("dxc")]).collect()
}

/// The first shader compiler here that is new enough for the ports.
pub(crate) fn find_dxc() -> Option<PathBuf> {
    dxc_candidates().into_iter().find(|dxc| dxc_is_current(dxc))
}

#[cfg(target_os = "windows")]
fn missing_detail(_id: &str, reason: &str) -> String {
    reason.to_owned()
}

#[cfg(not(target_os = "windows"))]
fn missing_detail(id: &str, reason: &str) -> String {
    format!("{reason} {}", linux_hint(id))
}

#[cfg(not(target_os = "windows"))]
fn linux_hint(id: &str) -> &'static str {
    match id {
        "git" => {
            "请通过系统包管理器安装 Git（sudo apt-get install -y git、sudo dnf install -y git 或 sudo pacman -S --noconfirm git）。"
        }
        "rust" => {
            "请使用 rustup（https://rustup.rs）或发行版提供的 rust/cargo 软件包安装 Rust。"
        }
        "vcredist" => {
            "Visual C++ 运行库仅用于 Windows。Linux 版本使用系统库。"
        }
        "dxc" => {
            "请从 https://github.com/microsoft/DirectXShaderCompiler/releases 或发行版的 dxcompiler 软件包安装 DirectX Shader Compiler。"
        }
        _ => "请通过系统包管理器安装。",
    }
}

// ----------------------------------------------------------------------------------- install

/// One-click install for `id`, streaming the installer output through `progress`.
pub fn install(id: &str, progress: &Reporter) -> Result<String, String> {
    let id = id.trim().to_ascii_lowercase();
    if !IDS.contains(&id.as_str()) {
        return Err(format!("未知的依赖组件：{id}"));
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = progress;
        Err(format!(
            "{} 由 Linux 发行版管理。{}",
            dep_name(&id),
            linux_hint(&id)
        ))
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(current) = check().into_iter().find(|entry| entry.id == id)
            && current.ok
        {
            return Ok(format!(
                "{} 已安装（{}）。",
                current.name, current.detail
            ));
        }
        match id.as_str() {
            "git" => install_git(progress),
            "rust" => install_rust(progress),
            "vcredist" => install_vcredist(progress),
            "dxc" => install_dxc(progress),
            NV_HEAP => install_nv_heap(progress),
            _ => Err(format!("未知的依赖组件：{id}")),
        }
    }
}

#[cfg(any(target_os = "windows", test))]
fn winget_args(package: &str) -> Vec<String> {
    vec![
        "install".to_owned(),
        "--id".to_owned(),
        package.to_owned(),
        "-e".to_owned(),
        "--source".to_owned(),
        "winget".to_owned(),
        "--accept-package-agreements".to_owned(),
        "--accept-source-agreements".to_owned(),
        "--silent".to_owned(),
    ]
}

/// Picks the x64 Windows release zip from the DXC latest-release JSON.
#[cfg(any(target_os = "windows", test))]
fn dxc_asset(root: &Value) -> Option<(String, String, Option<String>)> {
    let items = root.get("assets")?.as_array()?;
    items
        .iter()
        .filter_map(|item| {
            let name = item.get("name")?.as_str()?.trim();
            let url = item.get("browser_download_url")?.as_str()?.trim();
            let lower = name.to_ascii_lowercase();
            if url.is_empty()
                || !lower.ends_with(".zip")
                || !lower.starts_with("dxc_")
                || lower.contains("linux")
                || lower.contains("arm")
                || lower.contains("osx")
                || lower.contains("macos")
            {
                return None;
            }
            let digest = item
                .get("digest")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|digest| !digest.is_empty())
                .map(str::to_owned);
            Some((name.to_owned(), url.to_owned(), digest))
        })
        .max_by(|left, right| left.0.cmp(&right.0))
}

/// Lines of a program's output. One that is not UTF-8 must not end the reading: the program would
/// wait forever for somebody to take the rest.
#[cfg(target_os = "windows")]
fn lossy_lines(source: impl std::io::Read) -> impl Iterator<Item = String> {
    use std::io::BufRead;
    std::io::BufReader::new(source)
        .split(b'\n')
        .map_while(Result::ok)
        .map(|line| String::from_utf8_lossy(&line).trim_end().to_owned())
}

#[cfg(target_os = "windows")]
fn run_streaming(mut command: Command, progress: &Reporter) -> Result<(i32, Vec<String>), String> {
    use std::os::windows::process::CommandExt;

    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(0x0800_0000);
    let program = command.get_program().to_string_lossy().to_string();
    let mut child = command
        .spawn()
        .map_err(|error| format!("无法启动 {program}。{error}"))?;
    let mut handles = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        let reporter = progress.clone();
        handles.push(std::thread::spawn(move || {
            let mut lines = Vec::new();
            for line in lossy_lines(stdout) {
                if !line.trim().is_empty() {
                    reporter.log(line.clone());
                    lines.push(line);
                }
            }
            lines
        }));
    }
    if let Some(stderr) = child.stderr.take() {
        let reporter = progress.clone();
        handles.push(std::thread::spawn(move || {
            let mut lines = Vec::new();
            for line in lossy_lines(stderr) {
                if !line.trim().is_empty() {
                    reporter.log(line.clone());
                    lines.push(line);
                }
            }
            lines
        }));
    }
    let status = child
        .wait()
        .map_err(|error| format!("{program}: {error}"))?;
    let mut lines = Vec::new();
    for handle in handles {
        if let Ok(part) = handle.join() {
            lines.extend(part);
        }
    }
    Ok((status.code().unwrap_or(-1), lines))
}

#[cfg(target_os = "windows")]
fn download_with_progress(
    url: &str,
    dest: &std::path::Path,
    label: &str,
    progress: &Reporter,
) -> Result<(), String> {
    let mut last = -1_i64;
    progress.progress(Some(0.0), format!("正在下载 {label}…"));
    // These addresses always serve the newest installer, so half of an older one is no use.
    let _ = std::fs::remove_file(crate::net::part_path(dest));
    crate::net::download_to_resume(url, dest, None, &mut |done, total| match total
        .filter(|total| *total > 0)
    {
        Some(total) => {
            let whole = ((done as f64 * 100.0 / total as f64).round() as i64).min(100);
            if whole != last {
                last = whole;
                progress.progress(Some(whole as f64), format!("正在下载 {label}，已完成 {whole}%"));
            }
        }
        None => progress.progress(None, format!("正在下载 {label}，已下载 {done} 字节")),
    })
}

#[cfg(target_os = "windows")]
fn winget_install(package: &str, progress: &Reporter) -> Result<(), String> {
    if !has_winget() {
        return Err("这台电脑上无法使用 winget。".to_owned());
    }
    let args = winget_args(package);
    progress.progress(None, format!("正在使用 winget 安装 {package}…"));
    progress.log(format!("winget {}", args.join(" ")));
    let mut command = Command::new("winget");
    command.args(&args);
    let (code, lines) = run_streaming(command, progress)?;
    if code == 0 {
        return Ok(());
    }
    // winget exits non-zero when the package is already there with no upgrade.
    let already = lines.iter().any(|line| {
        let lower = line.to_ascii_lowercase();
        lower.contains("already installed")
            || lower.contains("no newer package versions")
            || lower.contains("no applicable upgrade")
    });
    if already {
        return Ok(());
    }
    Err(format!("使用 winget 安装 {package} 时出错，退出码为 {code}。"))
}

#[cfg(target_os = "windows")]
fn install_git(progress: &Reporter) -> Result<String, String> {
    winget_install("Git.Git", progress)?;
    if let Some(version) = find_git_version() {
        return Ok(format!("已安装 Git（{version}）。"));
    }
    Err(
        "Git 已安装，但当前的启动器还无法通过 PATH 找到它。请重启 ViceLauncher 后重新检查。"
            .to_owned(),
    )
}

#[cfg(target_os = "windows")]
fn install_rust(progress: &Reporter) -> Result<String, String> {
    if has_winget() {
        progress.progress(None, "正在使用 winget 安装 rustup…");
        if let Err(error) = winget_install("Rustlang.Rustup", progress) {
            progress.log(format!("winget 未能安装 Rust。{error}"));
        }
    }
    if check_rust(true).ok {
        ensure_default_toolchain(progress)?;
        return Ok("Rust 已安装。".to_owned());
    }
    progress.progress(None, "正在下载 rustup-init.exe…");
    install_rustup_direct(progress)?;
    if check_rust(true).ok {
        return Ok("Rust 已安装。".to_owned());
    }
    Err("Rust could not be installed automatically. 请从 https://rustup.rs 手动安装，然后重新检查。".to_owned())
}

#[cfg(target_os = "windows")]
fn cargo_bin(name: &str) -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .map(|home| PathBuf::from(home).join(".cargo").join("bin").join(name))
}

#[cfg(target_os = "windows")]
fn ensure_default_toolchain(progress: &Reporter) -> Result<(), String> {
    let rustup = if probe("rustup", &["--version"]).is_some() {
        "rustup".to_owned()
    } else if let Some(path) = cargo_bin("rustup.exe").filter(|path| path.is_file()) {
        path.to_string_lossy().into_owned()
    } else {
        return Ok(());
    };
    let listed = probe_all(&rustup, &["toolchain", "list"]).unwrap_or_default();
    if listed.to_ascii_lowercase().contains("stable") {
        return Ok(());
    }
    progress.log("正在安装 Rust 稳定版工具链…");
    let mut command = Command::new(&rustup);
    command.args(["toolchain", "install", "stable", "--profile", "minimal"]);
    let (code, _) = run_streaming(command, progress)?;
    if code == 0 {
        Ok(())
    } else {
        Err(format!("rustup toolchain install 退出，退出码为 {code}。"))
    }
}

#[cfg(target_os = "windows")]
fn install_rustup_direct(progress: &Reporter) -> Result<(), String> {
    let dir = std::env::temp_dir().join("ViceLauncher-tools");
    fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let exe = dir.join("rustup-init.exe");
    // The static URL is the same binary win.rustup.rs/x86_64 redirects to, and it publishes a
    // sibling .sha256 so the executable can be verified before it runs.
    let url = "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe";
    download_with_progress(url, &exe, "rustup-init.exe", progress)?;
    let published = crate::net::get_text(&format!("{url}.sha256"), None)?;
    let expected = published.split_whitespace().next().unwrap_or("");
    crate::updater::verify_sha256_file(&exe, expected).map_err(|_| {
        "下载的 rustup 与官方公布的 SHA-256 校验值不符，已取消运行。".to_owned()
    })?;
    progress.log("rustup-init.exe 与官方公布的 SHA-256 校验值一致。");
    let mut command = Command::new(&exe);
    command
        .args([
            "-y",
            "--default-toolchain",
            "stable",
            "--profile",
            "minimal",
        ])
        .current_dir(&dir);
    let (code, _) = run_streaming(command, progress)?;
    if code == 0 {
        Ok(())
    } else {
        Err(format!("rustup-init 退出，退出码为 {code}。"))
    }
}

#[cfg(target_os = "windows")]
fn install_vcredist(progress: &Reporter) -> Result<String, String> {
    let dir = std::env::temp_dir().join("ViceLauncher-tools");
    fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let exe = dir.join("vc_redist.x64.exe");
    // shortcut: Microsoft publishes no digest for this redirect and windows-sys has no WinVerifyTrust feature enabled, so the HTTPS delivery is the only integrity check; add an Authenticode check when that feature is available
    download_with_progress(
        "https://aka.ms/vs/17/release/vc_redist.x64.exe",
        &exe,
        "vc_redist.x64.exe",
        progress,
    )?;
    progress.progress(None, "正在启动 Visual C++ 安装程序…");
    let mut command = Command::new(&exe);
    command.args(["/install", "/quiet", "/norestart"]);
    let (code, _) = run_streaming(command, progress)?;
    let _ = fs::remove_file(&exe);
    if code == 3010 {
        return Ok(
            "Visual C++ 运行库已安装。重启 Windows 后移植版才能使用该运行库。"
                .to_owned(),
        );
    }
    if vc_runtime_installed() {
        return Ok("Visual C++ 运行库已安装。".to_owned());
    }
    if code == 0 {
        return Err(
            "Visual C++ 安装程序已结束，但仍未检测到运行库。"
                .to_owned(),
        );
    }
    Err(format!(
        "Visual C++ 安装程序退出，退出码为 {code}。如果 Windows 拒绝了授权请求，请以管理员身份运行 ViceLauncher 后重试。"
    ))
}

#[cfg(target_os = "windows")]
fn install_dxc(progress: &Reporter) -> Result<String, String> {
    progress.progress(None, "正在查找最新版 DirectX Shader Compiler…");
    let root = crate::net::get_json(
        "https://api.github.com/repos/microsoft/DirectXShaderCompiler/releases/latest",
        None,
    )?;
    let (name, url, digest) = dxc_asset(&root).ok_or_else(|| {
        "DirectX Shader Compiler 发布页中没有 Windows x64 的 ZIP 压缩包。".to_owned()
    })?;
    let dir = std::env::temp_dir().join("ViceLauncher-tools");
    fs::create_dir_all(&dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let zip = dir.join(&name);
    download_with_progress(&url, &zip, &name, progress)?;
    if let Some(digest) = digest.as_deref()
        && let Err(error) = crate::updater::verify_digest(&zip, digest)
    {
        let _ = fs::remove_file(&zip);
        return Err(error);
    }
    progress.progress(None, "正在解压 dxc.exe…");
    let folder = vl_platform::app_local_root().join("tools").join("dxc");
    if let Err(error) = extract_dxc(&zip, &folder) {
        let _ = fs::remove_file(&zip);
        return Err(error);
    }
    let _ = fs::remove_file(&zip);
    Ok(format!(
        "DirectX Shader Compiler 已安装到 {}。",
        folder.display()
    ))
}

#[cfg(target_os = "windows")]
fn extract_dxc(zip_path: &std::path::Path, folder: &std::path::Path) -> Result<(), String> {
    let file =
        fs::File::open(zip_path).map_err(|error| format!("{}: {error}", zip_path.display()))?;
    let mut archive = zip::ZipArchive::new(file)
        .map_err(|error| format!("{} 不是有效的 ZIP 文件。{error}", zip_path.display()))?;
    fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let wanted = ["dxc.exe", "dxcompiler.dll", "dxil.dll"];
    let mut found = [false; 3];
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("{}: {error}", zip_path.display()))?;
        let name = entry.name().replace('\\', "/").to_ascii_lowercase();
        let Some(slot) = wanted
            .iter()
            .position(|want| name.ends_with(&format!("/x64/{want}")))
        else {
            continue;
        };
        let target = folder.join(wanted[slot]);
        let mut out =
            fs::File::create(&target).map_err(|error| format!("{}: {error}", target.display()))?;
        std::io::copy(&mut entry, &mut out)
            .map_err(|error| format!("{}: {error}", target.display()))?;
        found[slot] = true;
    }
    match found.iter().position(|ok| !ok) {
        Some(slot) => Err(format!(
            "DirectX Shader Compiler 压缩包缺少 bin/x64/{}。",
            wanted[slot]
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nvidia_script_asks_once_and_keeps_odd_paths_whole() {
        let script = nv_heap_script(std::path::Path::new(r"J:\my ports\Sam's\vicelauncher.exe"));
        assert_eq!(script.matches("-Verb RunAs").count(), 1);
        assert!(script.contains(r"-FilePath 'J:\my ports\Sam''s\vicelauncher.exe' "));
        assert!(script.ends_with("-ArgumentList '--nvidia-heap'"));
    }

    #[test]
    fn small_nvidia_cards_get_the_smaller_heap() {
        assert_eq!(nv_heap_mb(8), 1024);
        assert_eq!(nv_heap_mb(10), 1024);
        assert_eq!(nv_heap_mb(12), 2048);
        assert_eq!(nv_heap_mb(0), 2048, "unknown card");
    }

    #[test]
    fn a_shader_compiler_that_is_found_is_new_enough() {
        assert!(!super::dxc_is_current(std::path::Path::new("no-such-dxc")));
        if let Some(dxc) = super::find_dxc() {
            assert!(super::dxc_is_current(&dxc));
        }
    }

    #[test]
    fn check_lists_the_four_dependencies() {
        let items = check();
        let ids: Vec<&str> = items.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids[..4], ["git", "rust", "vcredist", "dxc"]);
        for entry in &items {
            assert!(!entry.name.is_empty());
            assert!(!entry.detail.is_empty(), "{} has no detail", entry.id);
        }
        assert!(!can_install("nope"));
        assert!(!can_install(""));
    }

    #[test]
    fn winget_arguments_pin_the_package_and_stay_silent() {
        let args = winget_args("Git.Git");
        assert_eq!(args[0], "install");
        assert!(
            args.windows(2)
                .any(|pair| pair[0] == "--id" && pair[1] == "Git.Git")
        );
        assert!(
            args.windows(2)
                .any(|pair| pair[0] == "--source" && pair[1] == "winget")
        );
        for flag in [
            "-e",
            "--accept-package-agreements",
            "--accept-source-agreements",
            "--silent",
        ] {
            assert!(args.iter().any(|arg| arg == flag), "missing {flag}");
        }
    }

    #[test]
    fn dxc_asset_picks_the_windows_x64_zip() {
        let root: Value = serde_json::from_str(
            r#"{"assets":[
                {"name":"dxc_2026_11_26.zip","browser_download_url":"https://x/dxc.zip","digest":"sha256:abc"},
                {"name":"dxc_2026_11_26-linux.tar.gz","browser_download_url":"https://x/linux"},
                {"name":"dxc_2026_11_26_arm64.zip","browser_download_url":"https://x/arm"},
                {"name":"dxc_2026_10_01.zip","browser_download_url":"https://x/old.zip"}
            ]}"#,
        )
        .unwrap();
        let (name, url, digest) = dxc_asset(&root).unwrap();
        assert_eq!(name, "dxc_2026_11_26.zip");
        assert_eq!(url, "https://x/dxc.zip");
        assert_eq!(digest.as_deref(), Some("sha256:abc"));
        assert!(dxc_asset(&serde_json::json!({"assets": []})).is_none());
        assert!(dxc_asset(&serde_json::json!({})).is_none());
    }
}
