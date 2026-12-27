//! Platform-neutral models and rules for ViceLauncher.

pub mod controller;
mod error;
pub mod paths;
pub mod recipe;
pub mod runner;
pub mod settings;
pub mod theme;

pub use error::CoreError;

/// Use a classifier appropriate to the UI count. Unknown terms use the original inflection.
pub fn count_text(count: impl std::fmt::Display, noun: &str) -> String {
    let term = match noun {
        "port update" => "项移植版更新",
        "port" => "个移植版",
        "installed port" => "个已安装的移植版",
        "mod" => "个模组",
        "community mod" => "个社区模组",
        "location" => "个位置",
        "warning" => "条警告",
        "error" => "条错误",
        "report" => "份报告",
        "review" => "条评价",
        "measured session" => "次实测",
        "game file" => "个游戏文件",
        "file" => "个文件",
        "folder" => "个文件夹",
        "controller" => "个手柄",
        "console USB device" => "台主机 USB 设备",
        "protected or unreadable file" => "个受保护或无法读取的文件",
        "other file" => "个其他文件",
        "missing file" => "个缺失的文件",
        "unsafe path" => "条不安全的路径",
        "minute" => "分钟",
        "hour" => "小时",
        "day" => "天",
        _ => {
            let count = count.to_string();
            let plural = if count == "1" { "" } else { "s" };
            return format!("{count} {noun}{plural}");
        }
    };
    format!("{count} {term}")
}
