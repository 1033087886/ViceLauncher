//! Failure classification, history, sanitized issue reports and diagnostics bundles,
//! ported from the WPF client's FailureClassifier, FailureHistory and ErrorReporter.

use crate::score::Rig;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use vl_core::settings::Settings;

const ISSUE_REPO: &str = "LuckyHead11/ViceLauncher";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    Port,
    Environment,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FailureInfo {
    pub kind: FailureKind,
    /// Stable English classification used by the existing run-report format.
    pub reason: String,
    pub display_reason: String,
    pub explanation: String,
    pub advice: String,
    pub needs_vc_runtime: bool,
}

impl FailureInfo {
    pub fn offer_issue(&self) -> bool {
        self.kind == FailureKind::Unknown
    }
}

fn port(
    reason: impl Into<String>,
    display_reason: impl Into<String>,
    explanation: impl Into<String>,
    advice: impl Into<String>,
) -> FailureInfo {
    FailureInfo {
        kind: FailureKind::Port,
        reason: reason.into(),
        display_reason: display_reason.into(),
        explanation: explanation.into(),
        advice: advice.into(),
        needs_vc_runtime: false,
    }
}

fn env(
    reason: impl Into<String>,
    display_reason: impl Into<String>,
    explanation: impl Into<String>,
    advice: impl Into<String>,
) -> FailureInfo {
    FailureInfo {
        kind: FailureKind::Environment,
        reason: reason.into(),
        display_reason: display_reason.into(),
        explanation: explanation.into(),
        advice: advice.into(),
        needs_vc_runtime: false,
    }
}

/// Removes terminal colour escapes.
pub fn strip(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            while let Some(&next) = chars.peek() {
                chars.next();
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Last few meaningful lines, with terminal colour codes removed.
pub fn tail(output: &str, lines: usize) -> String {
    let cleaned = strip(output);
    let all: Vec<&str> = cleaned
        .split('\n')
        .map(|line| line.trim_end())
        .filter(|line| !line.trim().is_empty())
        .collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

fn status_text(code: u32) -> String {
    if code < 0x100 && code != 0 {
        format!("代码 {code}")
    } else {
        format!("0x{code:08X}")
    }
}

fn contains_ci(text: &str, needle: &str) -> bool {
    text.to_ascii_lowercase()
        .contains(&needle.to_ascii_lowercase())
}

fn find_module_frame(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index].is_ascii_alphanumeric() || matches!(bytes[index], b'.' | b'_' | b'-') {
            let start = index;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric()
                    || matches!(bytes[index], b'.' | b'_' | b'-'))
            {
                index += 1;
            }
            let word = &text[start..index];
            if word.to_ascii_lowercase().ends_with(".dll")
                && text[index..].starts_with("+0x")
                && text[index + 3..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_hexdigit())
            {
                return Some(word.to_owned());
            }
        } else {
            index += 1;
        }
    }
    None
}

fn find_quoted_dump(text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(start) = rest.find('"') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('"') else { break };
        let inner = &after[..end];
        if inner.to_ascii_lowercase().ends_with(".dmp") && !inner.contains(['\r', '\n']) {
            return Some(inner.replace("\\\\", "\\"));
        }
        rest = &after[end + 1..];
    }
    None
}

fn find_crash_log(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let marker = "wer - saving ";
    let mut from = 0;
    while let Some(pos) = lower[from..].find(marker) {
        let start = from + pos + marker.len();
        let rest = &text[start..];
        let end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
        let candidate = &rest[..end];
        if candidate.to_ascii_lowercase().ends_with(".crash.log") {
            return Some(candidate.to_owned());
        }
        from = start + 1;
    }
    None
}

/// Why Linux ended the game (`_signal_info` in the Python client).
#[cfg(unix)]
fn signal_failure(signal: i32) -> FailureInfo {
    match signal {
        11 => port(
            "the game crashed with a segmentation fault (SIGSEGV)",
            "游戏因段错误崩溃（SIGSEGV）",
            "移植版访问了无权访问的内存，Linux 因此终止了游戏。问题出在游戏或显卡驱动的运行过程中。",
            "请查找移植版的新版本，或在“设置”中尝试其他 Proton 版本。",
        ),
        6 => port(
            "the game aborted itself (SIGABRT)",
            "游戏自行中止（SIGABRT）",
            "移植版或其加载的库无法继续运行，调用了 abort()。",
            "请尝试更新移植版。导致中止的具体信息可在移植版日志中查看。",
        ),
        4 => port(
            "the game used a CPU instruction this PC cannot run (SIGILL)",
            "游戏使用了当前 CPU 不支持的指令（SIGILL）",
            "构建此移植版所用的指令集超出了当前处理器的支持范围。",
            "请改用此移植版的其他构建版本。",
        ),
        8 => port(
            "the game divided by zero (SIGFPE)",
            "游戏中出现除零错误（SIGFPE）",
            "移植版内部计算出错。",
            "请尝试更新移植版。",
        ),
        7 => env(
            "the game hit a bus error (SIGBUS)",
            "游戏遇到总线错误（SIGBUS）",
            "游戏读取文件时，内存映射文件丢失或磁盘返回错误。",
            "请检查驱动器和游戏文件夹，并将移植版文件夹放在本地磁盘上。",
        ),
        9 => env(
            "the game was killed (SIGKILL)",
            "游戏被强制终止（SIGKILL）",
            "外部程序强制终止了游戏。最常见的情况是内存和交换空间耗尽，内核触发了内存不足处理机制。",
            "请关闭其他程序、增加交换空间，或选择内存占用更少的移植版配置。可以使用 `journalctl -k | grep -i oom` 查看是否曾耗尽内存。",
        ),
        1 | 2 | 15 => env(
            "the game was stopped from outside",
            "游戏被外部程序终止",
            "游戏进程收到了系统或其他程序发出的退出请求。",
            "请重新启动游戏。如果问题反复出现，请检查哪些程序可能在关闭游戏。",
        ),
        _ => port(
            format!("the game was stopped by signal {signal}"),
            format!("游戏收到信号 {signal} 后终止"),
            "游戏进程因收到信号而退出。",
            "请尝试更新移植版。",
        ),
    }
}

fn unknown_failure(exit_code: i32, text: &str) -> FailureInfo {
    if contains_ci(text, "panicked at") {
        return port(
            "the port panicked",
            "移植版触发了 panic",
            "移植版的代码触发 panic 并停止运行。这是移植版本身的程序错误。",
            "请尝试更新移植版。",
        );
    }
    let code = exit_code as u32;
    if code > 0 && code <= 0xFFFF {
        return port(
            format!("the game stopped itself with code {code}"),
            format!("游戏自行退出，退出代码为 {code}"),
            "游戏进程主动返回了退出代码。移植版常用这种方式处理文件缺失、设置错误或未处理的异常。",
            "请打开移植版目录中的日志，查看第一条错误，并尝试其他构建版本。",
        );
    }
    if code >= 0x8000_0000 {
        return port(
            format!("the game was stopped by Windows (0x{code:08X})"),
            format!("Windows 终止了游戏（0x{code:08X}）"),
            "Windows 因异常状态终止了游戏进程。启动器只负责启动进程并读取输出，问题可能出在移植版或其加载的库中。",
            "请查看移植版日志中的第一条错误，并尝试更新移植版。",
        );
    }
    FailureInfo {
        kind: FailureKind::Unknown,
        reason: format!("exit code {exit_code} (0x{code:08X})"),
        display_reason: format!("退出代码 {exit_code}（0x{code:08X}）"),
        explanation: "启动器无法识别此退出代码，问题可能来自启动器本身。"
            .to_owned(),
        advice: "提交包含下方日志的报告有助于尽快找出原因。".to_owned(),
        needs_vc_runtime: false,
    }
}

/// Reads a process exit code the way the WPF FailureClassifier does.
pub fn classify(exit_code: i32, output: &str) -> FailureInfo {
    let code = exit_code as u32;
    let text = strip(output);
    if contains_ci(&text, "cannot run the translated shaders") {
        return env(
            "this Direct3D 12 cannot run the translated shaders",
            "当前 Direct3D 12 无法运行转换后的着色器",
            "此移植版需要支持描述符堆直接索引的 Shader Model 6.6。Windows 10 自带的 Direct3D 12 不支持此功能。Windows 11 或在程序旁配有 Agility SDK 的 Windows 10 可提供支持。在 Proton 下则取决于其自带的 vkd3d-proton 版本。",
            "Windows 用户请使用 Windows 11，或在移植版 EXE 所在目录保留 D3D12\\D3D12Core.dll。Linux 用户可尝试 Proton Experimental 或更新的 Proton 版本。Whiplash 还要求高端 AMD 显卡和 64 GB 内存，集成显卡达不到要求。",
        );
    }
    if contains_ci(&text, "os error 4551")
        || contains_ci(&text, "Application Control policy has blocked")
    {
        return env(
            "Windows blocked the build scripts the port uses",
            "Windows 阻止了移植版所需的构建脚本",
            "Windows 应用程序控制阻止了 Cargo 为依赖组件生成的辅助程序（An Application Control policy has blocked this file，系统错误 4551）。这通常由智能应用控制或单位、学校的 WDAC 策略引起。",
            "个人电脑可在“Windows 安全中心 → 应用和浏览器控制 → 智能应用控制”中查看拦截信息。受管理的电脑由 IT 部门配置 WDAC 策略。解决后点击“重试安装”。",
        );
    }
    if contains_ci(&text, "Repository unavailable due to DMCA")
        || (contains_ci(&text, "DMCA") && contains_ci(&text, "takedown"))
    {
        return env(
            "GitHub took this port's repository down (DMCA)",
            "GitHub 因 DMCA 请求下架了此移植版仓库",
            "克隆仓库时，GitHub 返回了 403 和下架通知。该仓库已无法访问，重试原地址无法解决问题。",
            "启动器未找到镜像，或“设置 → 更新”中的镜像选项已关闭。可以在“工具”中更改仓库链接，指向可用的副本，或等待移植版更新。",
        );
    }
    if code != 0 && contains_ci(&text, "memory allocation of") && contains_ci(&text, "bytes failed")
    {
        let amount = regex::Regex::new(r"memory allocation of (\d+) bytes failed")
            .ok()
            .and_then(|re| re.captures(&text))
            .and_then(|caps| caps.get(1))
            .and_then(|m| m.as_str().parse::<u64>().ok())
            .map(|bytes| format!("{} MB", bytes / 1024 / 1024))
            .unwrap_or_else(|| "一块内存".to_owned());
        return port(
            "the port ran out of memory",
            "移植版内存不足",
            format!(
                "移植版申请 {amount} 时，Windows 已无可用的内存提交额度，运行时因此中止。此类移植版会映射数十 GB 的游戏内存。显卡与系统共享内存或提交额度所剩无几时，即使很小的申请也可能失败。"
            ),
            "请关闭浏览器、叠加层和其他游戏，将 Windows 分页文件设为系统管理并预留足够空间，再降低游戏分辨率和画质。若电脑只有 16 GB 内存或使用集成显卡，可改用占用内存更少的移植版。",
        );
    }
    if code != 0 && (contains_ci(&text, "panicked at") || contains_ci(&text, "RUST_BACKTRACE=1")) {
        return port(
            "the port panicked and aborted",
            "移植版因 panic 而中止",
            "移植版的 Rust 代码遇到异常值、检查失败或内存分配失败等情况，触发 panic 并中止进程。Windows 将其记录为 0xC0000409（快速失败），因此看起来像安全错误。问题出在移植版内部。",
            "请尝试更新移植版。日志中 RUST_BACKTRACE 提示的上一行会列出 panic 原因，可将其提交给该移植版的维护者。",
        );
    }
    if contains_ci(&text, "of the game's archives are not beside") {
        let mut listed = text.as_str();
        if let Some(colon) = listed.to_ascii_lowercase().find("not beside")
            && let Some(rest) = listed[colon..].find(':')
        {
            listed = listed[colon + rest + 1..]
                .split('\n')
                .next()
                .unwrap_or("")
                .trim();
        }
        let listed = if listed == text { "" } else { listed };
        return port(
            "the port cannot find the game's archives in its folder",
            "移植版在自身目录中找不到游戏资源包",
            format!(
                "移植版启动前会检查游戏主程序旁的资源包，此次因缺少 {} 而停止。安装时，启动器会在移植版目录中创建游戏文件的链接。出现此问题可能是安装时游戏目录就缺少相关文件，或移植版目录已过期。安全软件隔离部分文件时也可能出现这种情况。",
                if listed.is_empty() {
                    "部分资源包"
                } else {
                    listed
                }
            ),
            "请在游戏文件夹中检查这些文件，并查看“Windows 安全中心 → 保护历史记录”中的隔离记录。然后进入“工具 → 检查游戏文件 → 修复安装”重新建立链接。若游戏文件夹中也缺少文件，请从下载的压缩包中重新解压。",
        );
    }
    if code != 0
        && [
            "0x887A0005",
            "0x887A0006",
            "GPU device removed",
            "graphics driver lost the card",
        ]
        .iter()
        .any(|sign| contains_ci(&text, sign))
    {
        let advice = if contains_ci(&text, "larp") && contains_ci(&text, "RADV") {
            "请在移植版选项中开启“Radeon crash fix (Linux)”。如果更新后才出现此问题，请同时关闭“New speed options”。集成显卡可尝试使用 Series S 配置、1280×720 分辨率并降低纹理细节。"
        } else if contains_ci(&text, "larp") {
            "如果更新后才出现此问题，请在移植版选项中关闭“New speed options”。其他情况可尝试降低分辨率和纹理细节，并更新显卡驱动。"
        } else {
            "请降低分辨率和纹理细节，关闭超频并更新显卡驱动。若问题始于移植版更新，请回退到之前的版本。"
        };
        return port(
            "the graphics card stopped responding",
            "显卡停止响应",
            "移植版运行时，驱动程序重置了显卡。可能的原因包括单帧耗时过长、显存耗尽，或移植版向显卡发送了驱动程序无法处理的指令。",
            advice,
        );
    }
    if code != 0 {
        let mut module = find_module_frame(&text).unwrap_or_default();
        let dump = find_quoted_dump(&text);
        let crash_log = find_crash_log(&text);
        if module.to_ascii_lowercase().starts_with("kernel32")
            || module.to_ascii_lowercase().starts_with("ntdll")
            || module.to_ascii_lowercase().starts_with("kernelbase")
            || module.to_ascii_lowercase().starts_with("ucrtbase")
        {
            module.clear();
        }
        if !module.is_empty() || dump.is_some() || crash_log.is_some() {
            let what = if !module.is_empty() {
                format!("移植版在 {module} 内发生故障")
            } else {
                "移植版发生故障，崩溃处理程序已写入报告".to_owned()
            };
            let dump_note = dump
                .as_ref()
                .map(|path| format!("崩溃处理程序已将包含故障线程信息的小型转储文件保存到 {path}。"))
                .unwrap_or_default();
            let log_note = crash_log
                .as_ref()
                .map(|path| format!("崩溃日志已写入 {path}。"))
                .unwrap_or_default();
            let attach = match (dump.is_some(), crash_log.is_some()) {
                (true, true) => {
                    "请在该移植版的问题跟踪页面附上 .dmp 文件和崩溃日志。"
                }
                (true, false) => "请在该移植版的问题跟踪页面附上 .dmp 文件。",
                (false, true) => "请在该移植版的问题跟踪页面附上崩溃日志。",
                (false, false) => "",
            };
            let (reason, display_reason) = if !module.is_empty() {
                (
                    format!("the port crashed inside {module}"),
                    format!("移植版在 {module} 内崩溃"),
                )
            } else if dump.is_some() {
                (
                    "the port crashed and wrote a dump".to_owned(),
                    "移植版崩溃，已生成转储文件".to_owned(),
                )
            } else {
                (
                    "the port crashed and wrote a report".to_owned(),
                    "移植版崩溃，已生成报告".to_owned(),
                )
            };
            return port(
                reason,
                display_reason,
                format!(
                    "{what}，进程随后以 {} 退出。{dump_note}{log_note}日志中的 Backtrace 上传失败来自同一处理程序，发生于崩溃之后。启动器没有参与该模块的执行。",
                    status_text(code)
                ),
                format!(
                    "{attach}请先尝试更新移植版。若显存较小，可降低分辨率和占用显存较多的画质设置。"
                ),
            );
        }
    }
    if code != 0
        && (contains_ci(&text, "BacktraceBreakpad")
            || contains_ci(&text, "Crashpad")
            || contains_ci(&text, "Breakpad")
            || contains_ci(&text, "minidump written"))
    {
        return port(
            "the port crashed inside its own runtime",
            "移植版的运行时发生崩溃",
            "移植版内置的崩溃报告程序（Backtrace/Breakpad）生成了报告，随后 Windows 因异常状态终止进程。崩溃发生在移植版内部。",
            "请在移植版文件夹中查找崩溃报告，尝试更新版本，并将报告提交到该移植版的问题跟踪页面。",
        );
    }
    if code == 0x8000_0003 || code == 0x8000_0004 {
        return port(
            "the game hit a debug break and stopped",
            "游戏触发调试中断并停止运行",
            "移植版内部的断言、保护逻辑或崩溃处理程序触发了调试中断。Windows 将其报告为 0x80000003。",
            "请尝试更新移植版。日志中断前的最后一行会说明出错位置，可将其提交到该移植版的问题跟踪页面。",
        );
    }
    #[cfg(unix)]
    if let Some(signal) = match exit_code {
        -64..=-2 => Some(-exit_code),
        // The shell's own spelling of "ended by signal N".
        129..=192 => Some(exit_code - 128),
        _ => None,
    } {
        return signal_failure(signal);
    }
    match code {
        0xC000_0005 => port(
            "the game crashed with an access violation",
            "游戏因访问冲突崩溃",
            "移植版读写了无权访问的内存。可能的原因包括缺少着色器、渲染路径异常或显存不足。启动器只负责启动进程并读取输出，无法拦截游戏内部的此类错误。",
            "请尝试更新移植版。如果问题再次出现，可改用其他移植版。",
        ),
        0xC000_001D => port(
            "the game used a CPU instruction this PC cannot run",
            "游戏使用了当前 CPU 不支持的指令",
            "构建此移植版所用的指令集超出了当前处理器的支持范围。",
            "请改用此移植版的其他构建版本。启动器无法改变处理器支持的指令集。",
        ),
        0xC000_0094 => port(
            "the game divided by zero",
            "游戏中出现除零错误",
            "移植版内部计算出错，出现了除零操作。",
            "请尝试更新移植版。",
        ),
        0xC000_00FD => port(
            "the game ran out of stack",
            "游戏调用栈溢出",
            "移植版递归调用过深，Windows 因此终止了进程。这是移植版的程序错误。",
            "请尝试更新移植版。",
        ),
        0xC000_0096 => port(
            "the game tried an instruction Windows does not allow here",
            "游戏执行了 Windows 不允许的指令",
            "移植版执行了普通用户进程无权执行的特权指令。",
            "请尝试更新移植版。",
        ),
        0xC000_0602 => port(
            "the game failed fast",
            "游戏触发快速失败",
            "移植版的运行时判定无法继续，要求 Windows 立即终止进程。",
            "请尝试更新移植版。导致中止的具体信息可在移植版日志中查看。",
        ),
        0xC000_0017 => env(
            "the PC ran out of memory",
            "电脑内存不足",
            "Windows 无法再为移植版分配内存。请关闭其他正在运行的程序后重试。",
            "请关闭其他游戏和浏览器，确认分页文件由系统管理，然后重新启动游戏。",
        ),
        0xC000_0139 => env(
            "a DLL the port needs is the wrong version",
            "移植版所需的 DLL 版本不匹配",
            "移植版找到了所需的库，但该库没有导出预期的函数。常见原因是 Visual C++ 运行库版本不匹配，或程序目录内存在旧版 DLL。",
            "请安装 Visual C++ x64 可再发行组件，并清理移植版文件夹中多余的 DLL。",
        ),
        0xC000_0374 => port(
            "the game corrupted its own heap",
            "游戏破坏了自身的堆内存",
            "移植版损坏了自身的内存管理数据，Windows 因此终止了进程。",
            "请尝试更新移植版。此问题发生在移植版内部。",
        ),
        0xC000_0409 => port(
            "the game aborted itself",
            "游戏自行中止",
            "Windows 以快速失败状态终止了移植版，退出代码与 Rust panic 相同。移植版内部出现了无法继续运行的情况。",
            "请尝试更新移植版。导致中止的具体信息可在移植版日志中查看。",
        ),
        3011 => port(
            "Coroq closed so it can start again",
            "Coroq 为重新启动而退出",
            "你在菜单中更改的某个设置需要重启游戏后才能生效。",
            "请再次点击“开始游戏”。",
        ),
        1_313_817_424 => env(
            "this processor is too old for the port",
            "当前处理器不满足移植版要求",
            "Coroq 需要 AVX2 指令集，当前处理器不支持。",
            "请为这台电脑选择其他移植版。",
        ),
        0xC000_041D => port(
            "the game threw an exception in a callback and was stopped",
            "游戏在回调函数中发生异常并停止运行",
            "移植版向 Windows 报告了致命错误。",
            "请尝试更新移植版。",
        ),
        0xC000_007B => port(
            "the game binary has the wrong architecture",
            "游戏程序架构不兼容",
            "此移植版是 32 位程序或使用了与当前系统不兼容的其他架构。",
            "请改用此移植版的其他构建版本。",
        ),
        0xC000_0135 => FailureInfo {
            kind: FailureKind::Environment,
            reason: "a DLL the port needs is missing".to_owned(),
            display_reason: "缺少移植版所需的 DLL".to_owned(),
            explanation: "Windows 找不到移植版依赖的库，通常缺少的是 Microsoft Visual C++ x64 运行库。".to_owned(),
            advice: "请从 aka.ms/vs/17/release/vc_redist.x64.exe 安装 Visual C++ x64 可再发行组件，然后重新启动游戏。".to_owned(),
            needs_vc_runtime: true,
        },
        0xC000_0142 => FailureInfo {
            kind: FailureKind::Environment,
            reason: "a DLL failed to start".to_owned(),
            display_reason: "DLL 初始化失败".to_owned(),
            explanation: "移植版加载的某个库无法初始化。".to_owned(),
            advice: "请安装 Visual C++ x64 可再发行组件。如问题再次出现，请重启电脑。".to_owned(),
            needs_vc_runtime: true,
        },
        0xC000_0006 => env(
            "a file could not be read from disk",
            "无法从磁盘读取文件",
            "游戏读取文件时，Windows 遇到 I/O 错误。",
            "请检查驱动器是否有错误，并验证游戏文件夹。",
        ),
        0xFFFF_FFFF => env(
            "the port stopped with -1",
            "移植版以代码 -1 退出",
            "移植版报告了内部错误。",
            "请打开移植版文件夹中的日志，查看第一条错误信息。",
        ),
        _ if contains_ci(&text, "Xalia") && contains_ci(&text, "Win32 exception ignored") => env(
            "the port stopped, and its log ends in a harmless Wine-Mono warning",
            "移植版已停止，日志末尾的 Wine-Mono 警告可忽略",
            "日志最后几行来自 Wine-Mono 的辅助功能组件 Xalia，提示忽略了 Win32 异常。每当所监视的窗口关闭，Xalia 都会记录此警告。真正的停止原因需要在更早的日志中查找。",
            "请向上查看日志中的第一条错误，或 Xalia 警告前的最后一行。若没有其他异常，请打开日志并重新运行移植版。",
        ),
        _ => unknown_failure(exit_code, &text),
    }
}

/// Classifies an install error the way the WPF installer dialog does.
pub fn classify_install(message: &str) -> FailureInfo {
    let text = strip(message);
    // First, because a threat can have any name.
    if text.contains(crate::virus::STOPPED) {
        return port(
            "the virus check found something in the download",
            "病毒扫描发现下载文件存在风险",
            format!("{}.", text.trim().trim_end_matches('.')),
            "请查看移植版页面上其他用户是否报告了相同问题。文件的实际用途需由作者确认。",
        );
    }
    if contains_ci(&text, "Repository unavailable due to DMCA")
        || (contains_ci(&text, "DMCA") && contains_ci(&text, "takedown"))
    {
        return env(
            "GitHub took this port's repository down (DMCA)",
            "GitHub 因 DMCA 请求下架了此移植版仓库",
            "GitHub answered the clone with a 403 and a takedown notice: the repository no longer exists for anyone. Nothing on this PC is at fault, and retrying the same address cannot work.",
            "启动器未找到镜像，或“设置 → 更新”中的镜像选项已关闭。可以在“工具”中更改仓库链接，指向可用的副本，或等待移植版更新。",
        );
    }
    // Found and first fixed by timorjay in pull request 350.
    if regex::Regex::new(
        r"(?i)\b(?:HTTP(?: Error|/[0-9.]+)?\s+|success:\s*|returned error:\s*)451(?:\s|[:.,)]|$)",
    )
    .is_ok_and(|status| status.is_match(&text))
    {
        return env(
            "the download is blocked for legal reasons (HTTP 451)",
            "出于法律原因，下载受限（HTTP 451）",
            "托管此移植版的网站报告了法律限制，无法从该地址获取文件。重试同一地址无法解决问题。",
            "启动器未找到镜像，或“设置 → 更新”中的镜像选项已关闭。可以在“工具”中更改仓库链接，指向可用的副本，或等待移植版更新。",
        );
    }
    if contains_ci(&text, "rate limit") || text.contains("403") {
        return env(
            "GitHub's hourly limit was reached",
            "已达到 GitHub 每小时请求上限",
            "GitHub 会限制同一连接每小时可发出的请求数。此次安装在写入文件之前已停止。",
            "请等待限额重置后点击“重试安装”，通常需要等候一小时以内。",
        );
    }
    if contains_ci(&text, "SSL")
        || contains_ci(&text, "TLS")
        || contains_ci(&text, "handshake")
        || contains_ci(&text, "certificate")
    {
        return env(
            "the secure connection to GitHub was interrupted",
            "与 GitHub 的安全连接中断",
            "这台电脑与 GitHub 之间的某个环节中断或改写了 TLS 握手，可能涉及检查 HTTPS 的安全软件、企业代理或 VPN。",
            "请检查相关工具中 github.com 的访问权限和 HTTPS 检查设置，确认连接恢复后点击“重试安装”。",
        );
    }
    if contains_ci(&text, "checksum")
        || contains_ci(&text, "SHA-256")
        || contains_ci(&text, "did not match")
    {
        return env(
            "the download did not match its published checksum",
            "下载文件与发布的校验和不符",
            "收到的文件与 GitHub 发布的文件不符，启动器已在解压前将其删除。代理或缓存改写下载内容时可能出现此问题。",
            "请点击“重试安装”。如果连续出现两次，请先检查安全软件或代理是否允许访问 github.com。",
        );
    }
    if contains_ci(&text, "no space")
        || contains_ci(&text, "not enough space")
        || contains_ci(&text, "0x80070070")
        // Windows and Linux in any language.
        || contains_ci(&text, "(os error 112)")
        || contains_ci(&text, "(os error 28)")
        || contains_ci(&text, "disk full")
    {
        return env(
            "the drive ran out of space",
            "驱动器空间不足",
            "从源码构建时，链接前需要约 15 GB 的可用空间。移植版文件夹所在驱动器的可用空间不足。",
            "请清理移植版所在的驱动器，或在“设置”中更改移植版文件夹位置。",
        );
    }
    if contains_ci(&text, "too long")
        || (contains_ci(&text, "path") && contains_ci(&text, "length"))
    {
        return env(
            "a file path is too long for this folder",
            "文件路径过长",
            "移植版文件夹的嵌套层数超出了 Windows 的路径限制。虽然启动器已启用长路径支持，但移植版复制自身目录时仍可能超过限制。",
            "请将移植版文件夹移到更靠近驱动器根目录的位置（例如 D:\\Ports），然后点击“重试安装”。",
        );
    }
    if contains_ci(&text, "corrupt")
        || text.contains("CRC")
        || contains_ci(&text, "unexpected end of archive")
    {
        return env(
            "the downloaded archive was damaged",
            "下载的压缩包损坏",
            "压缩包只能部分解压，安装程序已在写入目标目录前停止。",
            "请点击“重试安装”，启动器会先删除损坏的压缩包。",
        );
    }
    if text.contains("404")
        || contains_ci(&text, "taken down")
        || contains_ci(&text, "no downloadable files")
    {
        return port(
            "the project or its release is gone",
            "项目或其发布版本已被移除",
            "仓库或最新发布的版本已不存在。此类项目时常被移除。",
            "请查找同一项目的其他构建版本，或在 Vice Board 上选择其他移植版。",
        );
    }
    if contains_ci(&text, "network")
        || contains_ci(&text, "timed out")
        || contains_ci(&text, "connection")
        || contains_ci(&text, "sending the request")
        || contains_ci(&text, "underlying connection")
        || contains_ci(&text, "ssl")
        || contains_ci(&text, "name or service")
        || contains_ci(&text, "no such host")
    {
        return env(
            "the download could not reach GitHub",
            "下载时无法连接 GitHub",
            "连接失败或遭到阻止，尚未收到任何文件。",
            "请检查网络、代理或防火墙，然后点击“重试安装”。",
        );
    }
    if contains_ci(&text, "automatically")
        && (contains_ci(&text, "git") || contains_ci(&text, "rust"))
    {
        return env(
            "a build tool could not be installed",
            "无法安装构建工具",
            "启动器在自动安装 Git 或 Rust 时出错。",
            "请先手动安装提示中指定的工具，然后点击“重试安装”。",
        );
    }
    if contains_ci(&text, "denied") || contains_ci(&text, "disk") || contains_ci(&text, "space") {
        return env(
            "a file or folder could not be written",
            "无法写入文件或文件夹",
            "驱动器拒绝写入。可能原因有权限不足、可用空间不足或文件被占用。",
            "请检查磁盘可用空间，确保移植版文件夹可写，然后重试。",
        );
    }
    FailureInfo {
        kind: FailureKind::Unknown,
        reason: "the install failed unexpectedly".to_owned(),
        display_reason: "安装意外失败".to_owned(),
        explanation: "启动器无法识别此错误。提交包含日志的报告有助于尽快查明原因。".to_owned(),
        advice: "已为你预填报告。".to_owned(),
        needs_vc_runtime: false,
    }
}

// ------------------------------------------------------------------------------------ history

/// Remembers recent failures so a repeat one says so instead of looking new.
pub fn history_note(local_root: &Path, exit_code: i32, output: &str) -> Option<String> {
    let cleaned = strip(output);
    let line = cleaned
        .split('\n')
        .rev()
        .map(|line| line.trim())
        .find(|line| !line.is_empty())
        .unwrap_or("");
    let short: String = line.chars().take(80).collect();
    let signature = format!("{exit_code}|{short}");
    let path = local_root.join("failures.json");
    let mut list: Vec<(String, i64)> = fs::read_to_string(&path)
        .ok()
        .and_then(|raw| {
            serde_json::from_str::<serde_json::Value>(raw.trim_start_matches('\u{feff}')).ok()
        })
        .and_then(|value| value.as_array().cloned())
        .map(|items| {
            items
                .into_iter()
                .filter_map(|item| {
                    let signature = item.get("Signature").and_then(|v| v.as_str())?.to_owned();
                    let at = item
                        .get("At")
                        .and_then(|v| v.as_str())
                        .and_then(parse_iso_seconds)
                        .unwrap_or(0);
                    Some((signature, at))
                })
                .collect()
        })
        .unwrap_or_default();
    let now = crate::store::now_unix();
    let previous = list
        .iter()
        .filter(|(sig, _)| *sig == signature)
        .map(|(_, at)| *at)
        .max();
    list.retain(|(_, at)| now - *at <= 7 * 86_400);
    list.push((signature, now));
    let serialized: Vec<serde_json::Value> = list
        .iter()
        .map(|(signature, at)| serde_json::json!({"Signature": signature, "At": iso_utc(*at)}))
        .collect();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(
        &path,
        serde_json::to_string(&serialized).unwrap_or_else(|_| "[]".to_owned()),
    );
    let previous = previous?;
    let minutes = (now - previous) / 60;
    let ago = match minutes {
        ..90 => vl_core::count_text(minutes.max(1), "minute"),
        90..2880 => vl_core::count_text(minutes / 60, "hour"),
        _ => vl_core::count_text(minutes / 1440, "day"),
    };
    Some(format!("{ago}前也出现过相同故障。"))
}

fn parse_iso_seconds(raw: &str) -> Option<i64> {
    let raw = raw.trim();
    if raw.len() < 19 {
        return None;
    }
    let year: i64 = raw.get(0..4)?.parse().ok()?;
    let month: i64 = raw.get(5..7)?.parse().ok()?;
    let day: i64 = raw.get(8..10)?.parse().ok()?;
    let hour: i64 = raw.get(11..13)?.parse().ok()?;
    let minute: i64 = raw.get(14..16)?.parse().ok()?;
    let second: i64 = raw.get(17..19)?.parse().ok()?;
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second)
}

fn iso_utc(seconds: i64) -> String {
    let days = seconds.div_euclid(86_400);
    let rem = seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = year + if month <= 2 { 1 } else { 0 };
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

// ------------------------------------------------------------------------------------ reports

/// Replaces a path in every spelling a log may use: as it is, escaped as in JSON, and with
/// forward slashes.
fn hide_path(text: &str, path: &str, placeholder: &str) -> String {
    let mut out = ci_replace(text, path, placeholder);
    if path.contains('\\') {
        out = ci_replace(&out, &path.replace('\\', "\\\\"), placeholder);
        out = ci_replace(&out, &path.replace('\\', "/"), placeholder);
    }
    out
}

fn ci_replace(text: &str, value: &str, placeholder: &str) -> String {
    if value.trim().is_empty() {
        return text.to_owned();
    }
    // ASCII-only folding keeps byte offsets identical to `text`, so slicing stays on char boundaries.
    let lower = text.to_ascii_lowercase();
    let needle = value.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while let Some(pos) = lower[index..].find(&needle) {
        let start = index + pos;
        out.push_str(&text[index..start]);
        out.push_str(placeholder);
        index = start + value.len();
    }
    out.push_str(&text[index..]);
    out
}

/// Replaces local paths and user names with placeholders before a report leaves this PC.
pub fn sanitize(
    text: &str,
    port_id: Option<&str>,
    settings: &Settings,
    local_root: &Path,
) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut result = text.to_owned();
    if let Some(port_id) = port_id {
        let port_dir = crate::store::port_dir(local_root, settings, port_id);
        result = hide_path(&result, &port_dir.to_string_lossy(), "<port folder>");
    }
    let workspace = crate::ports::workspace_path(local_root, settings);
    result = hide_path(&result, &workspace.to_string_lossy(), "<ports folder>");
    if let Some(game) = settings.game_folder() {
        result = hide_path(&result, game, "<game folder>");
    }
    result = hide_path(
        &result,
        &local_root.to_string_lossy(),
        "%LOCALAPPDATA%\\ViceLauncher",
    );
    if let Ok(profile) = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")) {
        result = hide_path(&result, &profile, "%USERPROFILE%");
    }
    result
}

fn machine_line(rig: &Rig) -> String {
    let os = crate::board::os_name();
    format!(
        "{} · {} ({} GB) · {} · {} GB RAM",
        if os == "windows" { "Windows" } else { "Linux" },
        if rig.gpu_name.trim().is_empty() {
            "Unknown GPU"
        } else {
            rig.gpu_name.trim()
        },
        rig.vram_gb,
        crate::board::cpu_name(),
        rig.ram_gb
    )
}

pub fn issue_title(stage: &str, port_name: &str) -> String {
    format!("{stage}: {port_name}")
}

#[allow(clippy::too_many_arguments)]
pub fn issue_body(
    stage: &str,
    port_id: &str,
    port_name: &str,
    repo: &str,
    error: &str,
    log_tail: &str,
    settings: &Settings,
    rig: &Rig,
    local_root: &Path,
) -> String {
    let mut out = String::new();
    out.push_str("**What happened**\n");
    out.push_str(&format!("{stage} for **{port_name}** (`{repo}`).\n\n"));
    out.push_str("**Error**\n```\n");
    out.push_str(sanitize(error, Some(port_id), settings, local_root).trim());
    out.push_str("\n```\n\n**App**\n");
    out.push_str(&format!("- ViceLauncher {}\n", env!("CARGO_PKG_VERSION")));
    out.push_str(&format!("- {}\n\n", machine_line(rig)));
    if !log_tail.trim().is_empty() {
        out.push_str("**Log (last lines)**\n```\n");
        out.push_str(sanitize(log_tail, Some(port_id), settings, local_root).trim_end());
        out.push_str("\n```\n\n");
    }
    out.push_str("_Paths were replaced with placeholders before this page opened. Remove anything else you do not want public, then submit._\n");
    out
}

fn url_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.as_bytes() {
        match *byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char)
            }
            b' ' => out.push_str("%20"),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

pub fn issue_url(title: &str, body: &str) -> String {
    let trimmed: String = if body.chars().count() > 2200 {
        let mut short: String = body.chars().take(2200).collect();
        short.push_str("\n…(truncated)");
        short
    } else {
        body.to_owned()
    };
    format!(
        "https://github.com/{ISSUE_REPO}/issues/new?title={}&body={}&labels=bug",
        url_encode(title),
        url_encode(&trimmed)
    )
}

pub fn open_issue(title: &str, body: &str) -> Result<(), String> {
    vl_platform::open_url(&issue_url(title, body))
}

#[allow(clippy::too_many_arguments)]
pub fn port_crash_url(
    port_id: &str,
    port_name: &str,
    exit_code: i32,
    log: &str,
    settings: &Settings,
    rig: &Rig,
    local_root: &Path,
) -> String {
    let mut tail = sanitize(&tail(log, 60), Some(port_id), settings, local_root);
    if tail.len() > 3000 {
        let mut start = tail.len() - 3000;
        while !tail.is_char_boundary(start) {
            start += 1;
        }
        tail = tail[start..].to_owned();
        if let Some(newline) = tail.find('\n')
            && newline < 200
        {
            tail = tail[newline + 1..].to_owned();
        }
    }
    let system = sanitize(&machine_line(rig), Some(port_id), settings, local_root);
    let code = format!("{exit_code} (0x{:08X})", exit_code as u32);
    format!(
        "https://github.com/{ISSUE_REPO}/issues/new?template=port-crash.yml&port={}&code={}&log={}&system={}",
        url_encode(port_name),
        url_encode(&code),
        url_encode(&tail),
        url_encode(&system)
    )
}

pub fn search_issues_url(body: &str, title: &str) -> String {
    let mut line = body
        .split('\n')
        .map(|line| line.trim())
        .find(|line| !line.is_empty())
        .unwrap_or(title)
        .to_owned();
    if line.chars().count() > 80 {
        line = line.chars().take(80).collect();
    }
    format!(
        "https://github.com/{ISSUE_REPO}/issues?q={}",
        url_encode(&format!("is:issue {line}"))
    )
}

/// Zips the report, the launcher log and the port's logs into the output folder.
pub fn save_diagnostics(
    local_root: &Path,
    settings: &Settings,
    port_id: &str,
    body: &str,
) -> Option<PathBuf> {
    let output_root = settings
        .string("outputFolder")
        .map(str::trim)
        .filter(|folder| !folder.is_empty())
        .map(crate::store::expand_env)
        .map(PathBuf::from)
        .unwrap_or_else(|| local_root.join("output"));
    let dir = output_root.join("diagnostics");
    fs::create_dir_all(&dir).ok()?;
    let stamp = iso_utc(crate::store::now_unix())
        .replace(['-', ':', 'T', 'Z'], "")
        .chars()
        .collect::<String>();
    let zip_path = dir.join(format!("{port_id}-{}.zip", &stamp[..stamp.len().min(15)]));
    let file = fs::File::create(&zip_path).ok()?;
    let mut writer = zip::ZipWriter::new(file);
    let options =
        zip::write::FileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let add = |writer: &mut zip::ZipWriter<fs::File>, name: &str, text: String| {
        if writer.start_file(name, options).is_ok() {
            let _ = writer.write_all(text.as_bytes());
        }
    };
    add(
        &mut writer,
        "report.txt",
        sanitize(body, Some(port_id), settings, local_root),
    );
    let logs_dir = crate::store::logs_dir(local_root, settings, port_id);
    let mut port_logs: Vec<(std::time::SystemTime, PathBuf)> = fs::read_dir(&logs_dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let modified = entry.metadata().ok()?.modified().ok()?;
            Some((modified, entry.path()))
        })
        .collect();
    port_logs.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    for (_, path) in port_logs.into_iter().take(4) {
        if let Ok(mut file) = fs::File::open(&path) {
            let mut bytes = Vec::new();
            let _ = file.read_to_end(&mut bytes);
            let text = String::from_utf8_lossy(&bytes);
            if let Some(name) = path.file_name().and_then(|name| name.to_str()) {
                add(
                    &mut writer,
                    &format!("port-{name}"),
                    sanitize(&text, Some(port_id), settings, local_root),
                );
            }
        }
    }
    let state = crate::store::port_dir(local_root, settings, port_id).join("state.json");
    if let Ok(text) = fs::read_to_string(state) {
        add(
            &mut writer,
            "state.json",
            sanitize(&text, Some(port_id), settings, local_root),
        );
    }
    writer.finish().ok()?;
    Some(zip_path)
}

/// Collects the last lines for one task out of the launcher's combined log buffer.
pub fn task_log_tail(lines: &[String], task: &str, max_lines: usize) -> String {
    let prefix = format!("[{task}] ");
    let matched: Vec<&str> = lines
        .iter()
        .filter_map(|line| line.strip_prefix(&prefix))
        .collect();
    if matched.is_empty() {
        return String::new();
    }
    let start = matched.len().saturating_sub(max_lines);
    strip(&matched[start..].join("\n"))
}

/// Latest log file in a port's logs folder.
pub fn latest_port_log(local_root: &Path, settings: &Settings, port_id: &str) -> Option<PathBuf> {
    let logs_dir = crate::store::logs_dir(local_root, settings, port_id);
    let mut entries: Vec<(std::time::SystemTime, PathBuf)> = fs::read_dir(&logs_dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_file())
        .filter_map(|entry| {
            let modified = entry.metadata().ok()?.modified().ok()?;
            Some((modified, entry.path()))
        })
        .collect();
    entries.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    entries.into_iter().next().map(|(_, path)| path)
}

/// Reads the newest port log's tail when the in-memory buffer has nothing.
pub fn port_log_fallback_tail(
    local_root: &Path,
    settings: &Settings,
    port_id: &str,
    max_lines: usize,
) -> String {
    let Some(path) = latest_port_log(local_root, settings, port_id) else {
        return String::new();
    };
    let Ok(raw) = fs::read(path) else {
        return String::new();
    };
    tail(&String::from_utf8_lossy(&raw), max_lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifier_matches_known_cases() {
        let info = classify(0xC000_0005u32 as i32, "");
        assert_eq!(info.kind, FailureKind::Port);
        assert!(info.reason.contains("access violation"));
        assert_eq!(info.display_reason, "游戏因访问冲突崩溃");

        let info = classify(-1, "\x1b[31mRepository unavailable due to DMCA\x1b[0m");
        assert_eq!(info.kind, FailureKind::Environment);

        let info = classify(0, "");
        assert_eq!(info.kind, FailureKind::Unknown);
    }

    #[test]
    fn install_classifier_and_issue_url_match() {
        let info = classify_install("rate limit exceeded");
        assert_eq!(info.kind, FailureKind::Environment);
        for blocked in [
            "Response status code does not indicate success: 451 (Unknown).",
            "https://example.org/build.zip: HTTP 451",
        ] {
            let info = classify_install(blocked);
            assert!(info.reason.contains("451"));
            assert!(info.display_reason.contains("451"));
            assert!(!info.offer_issue());
        }
        assert!(classify_install("unexpected reply for build-451.zip").offer_issue());
        let lost = classify(
            5,
            "larp: host GPU failure: host GPU device removed after 2 submissions; device removed: 0x887A0005\nnote: the graphics driver lost the card (RADV, Mesa 26.3.2).",
        );
        assert!(lost.advice.contains("Radeon crash fix (Linux)"));
        let info = classify_install("weird new error");
        assert!(info.offer_issue());
        let body = "**What happened**\nInstall failed";
        let url = issue_url("Install failed: vodka", body);
        assert!(url.starts_with("https://github.com/LuckyHead11/ViceLauncher/issues/new?title="));
        assert!(url.contains("labels=bug"));
    }

    #[test]
    fn paths_are_hidden_however_they_are_spelled() {
        for text in [
            "C:\\Users\\kim\\a",
            "\"C:\\\\Users\\\\kim\\\\a\"",
            "c:/users/kim/a",
        ] {
            assert!(!hide_path(text, "C:\\Users\\kim", "<home>").contains("kim"));
        }
    }

    #[test]
    fn strip_tail_and_sanitize_work() {
        assert_eq!(strip("\x1b[31mred\x1b[0m"), "red");
        assert_eq!(tail("a\n\nb\nc", 2), "b\nc");
        let temp = std::env::temp_dir().join("vl-failure-test");
        let settings = Settings::empty();
        let text = format!("in {}\\port\\app", temp.display());
        let clean = sanitize(&text, Some("port"), &settings, &temp);
        assert!(clean.contains("%LOCALAPPDATA%\\ViceLauncher") || clean.contains("<ports folder>"));
    }
}
