//! Prefer an installed Simplified Chinese UI family for the localized build.

use std::sync::OnceLock;

static UI: OnceLock<String> = OnceLock::new();
static MONO: OnceLock<String> = OnceLock::new();

pub fn init(names: &[String]) {
    let has = |needle: &str| names.iter().any(|name| name.eq_ignore_ascii_case(needle));
    // GPUI resolves a missing family through a fallback stack built at weight NORMAL, so on
    // Linux (no Segoe UI) every heavier weight silently renders regular. Pick a real installed
    // family here so weight selection stays inside the font family.
    #[cfg(target_os = "linux")]
    let ui = [
        "Noto Sans CJK SC",
        "Source Han Sans SC",
        "Segoe UI",
        "Liberation Sans",
        "DejaVu Sans",
        "Noto Sans",
        "Ubuntu",
        "Cantarell",
        "IBM Plex Sans",
        "Fira Sans",
        "Source Sans 3",
        "Source Sans Pro",
        "Open Sans",
        "Roboto",
        "Droid Sans",
        "FreeSans",
    ]
    .into_iter()
    .find(|family| has(family))
    .unwrap_or(".SystemUIFont");
    #[cfg(not(target_os = "linux"))]
    let ui = if let Some(family) = [
        "Microsoft YaHei UI",
        "微软雅黑 UI",
        "Microsoft YaHei",
        "微软雅黑",
        "Noto Sans CJK SC",
        "Source Han Sans SC",
        "DengXian",
        "SimHei",
    ]
    .into_iter()
    .find(|family| has(family))
    {
        family
    } else if has("Segoe UI Variable Text") {
        "Segoe UI Variable Text"
    } else if has("Segoe UI Variable") {
        "Segoe UI Variable"
    } else if has("Segoe UI") {
        "Segoe UI"
    } else {
        ".SystemUIFont"
    };
    let _ = UI.set(ui.to_owned());

    let mono = if has("Sarasa Mono SC") {
        "Sarasa Mono SC"
    } else if has("Cascadia Mono") {
        "Cascadia Mono"
    } else if has("Consolas") {
        "Consolas"
    } else if has("DejaVu Sans Mono") {
        "DejaVu Sans Mono"
    } else if has("Liberation Mono") {
        "Liberation Mono"
    } else {
        "monospace"
    };
    let _ = MONO.set(mono.to_owned());
}

pub fn ui() -> &'static str {
    UI.get().map(String::as_str).unwrap_or("Segoe UI")
}

pub fn mono() -> &'static str {
    MONO.get().map(String::as_str).unwrap_or("Cascadia Mono")
}
