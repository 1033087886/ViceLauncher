//! Sorts a port's launch options into the same few groups for every port. Recipes name their own
//! sections, and those names differ from port to port, so the option itself decides first.

use crate::option_menu;
use vl_core::recipe::FlagSpec;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Group {
    Picture,
    Upscaling,
    Speed,
    Controls,
    Game,
    Mods,
    Fixes,
    Advanced,
}

impl Group {
    pub const ALL: [Self; 8] = [
        Self::Picture,
        Self::Upscaling,
        Self::Speed,
        Self::Controls,
        Self::Game,
        Self::Mods,
        Self::Fixes,
        Self::Advanced,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Picture => "画面",
            Self::Upscaling => "超分辨率与帧生成",
            Self::Speed => "性能与内存",
            Self::Controls => "操作",
            Self::Game => "游戏内设置",
            Self::Mods => "模组",
            Self::Fixes => "故障排查",
            Self::Advanced => "高级",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Self::Picture => "分辨率、显示模式、HDR、光线追踪和画面细节。",
            Self::Upscaling => "DLSS、FSR、XeSS、帧生成和输入延迟。",
            Self::Speed => "帧率上限、着色器准备、内存和处理器占用。",
            Self::Controls => "手柄、鼠标、键盘和按键提示。",
            Self::Game => "语言、开场动画、雷达、人群和交通。",
            Self::Mods => "设置此移植版加载模组的方式。",
            Self::Fixes => "安全模式、检查和日志，用于排查运行问题。",
            Self::Advanced => "文件夹和底层开关。建议按照相关指南进行调整。",
        }
    }
}

fn has(text: &str, words: &[&str]) -> bool {
    words.iter().any(|word| text.contains(word))
}

/// The option's own name in lower case with `_` around it, so `_rt_` only finds a whole word.
fn topic(flag: &FlagSpec) -> String {
    let key = flag.key.to_lowercase();
    let key = key
        .trim()
        .trim_start_matches("--set ")
        .replace("{value}", "")
        .replace([' ', '-', '=', '.'], "_");
    format!("_{key}_")
}

pub fn group_of(flag: &FlagSpec) -> Group {
    let key = topic(flag);
    let label = flag.label.trim().to_lowercase();
    let section = flag.section.trim().to_lowercase();
    if has(
        &key,
        &[
            "_dir_",
            "_path_",
            "_dll_",
            "_ini_",
            "_host_name_",
            "_adapter_",
        ],
    ) || has(&label, &["folder", ".ini", "dll"])
    {
        return Group::Advanced;
    }
    if has(&key, &["safe_mode", "safe_strict", "_dred_", "_validate_"])
        || has(
            &label,
            &["safe mode", "crash", "overlay", "counter", "watchdog"],
        )
    {
        return Group::Fixes;
    }
    if has(
        &key,
        &[
            "dlss",
            "_fsr",
            "xess",
            "upscale",
            "framegen",
            "frame_gen",
            "_fg_",
            "_slfg_",
            "_mfg_",
            "reflex",
            "sharpen",
            "streamline",
            "ditto",
            "_sl_",
            "antilag",
            "render_scale",
            "fidelityfx",
            "_cvv_",
        ],
    ) && !key.contains("reserve")
    {
        return Group::Upscaling;
    }
    if has(
        &key,
        &[
            "mouse",
            "stick",
            "dualsense",
            "_ds_",
            "haptic",
            "prompts",
            "_controls_",
            "keyboard",
            "wheel",
            "_walk_",
            "_sens_",
            "_lmb_",
            "map_drag",
            "gamepad",
            "_pads_",
            "_hid_",
            "auto_center",
            "_mnk_",
        ],
    ) {
        return Group::Controls;
    }
    if has(
        &key,
        &[
            "_mods_",
            "trainer",
            "shader_replace",
            "leave_out",
            "agility",
        ],
    ) {
        return Group::Mods;
    }
    if has(
        &key,
        &[
            "language",
            "crowd",
            "traffic",
            "intro",
            "bink",
            "first_person",
            "_hud_",
            "keep_awake",
            "audio",
            "sound",
        ],
    ) {
        return Group::Game;
    }
    if has(
        &key,
        &["frame_rate", "_fps_", "pacing", "_console_", "profile"],
    ) {
        return Group::Speed;
    }
    if has(
        &key,
        &[
            "resolution",
            "_res_",
            "_output_",
            "display",
            "_hdr",
            "exposure",
            "vignette",
            "depth_of_field",
            "heat_haze",
            "_dark_",
            "ultrawide",
            "stretch",
            "tearing",
            "vsync",
            "fullscreen",
            "borderless",
            "_rt_",
            "bvh",
            "shadow",
            "aniso",
            "texture_detail",
            "draw_distance",
            "_lod_",
            "ambient",
            "weather",
            "aspect",
            "native_1440p",
        ],
    ) {
        return Group::Picture;
    }
    match section.as_str() {
        "picture" | "display" | "graphics" => Group::Picture,
        "upscaling" | "frame generation" => Group::Upscaling,
        "performance" | "memory" | "shaders" | "profile" | "console" | "before the game starts" => {
            Group::Speed
        }
        "input" | "controls" => Group::Controls,
        "audio" | "game" => Group::Game,
        "mods" => Group::Mods,
        "diagnostics" => Group::Fixes,
        _ => Group::Advanced,
    }
}

/// The handful most people come for.
pub fn is_common(flag: &FlagSpec) -> bool {
    const LABELS: &[&str] = &[
        "output resolution",
        "output size",
        "resolution override",
        "display mode",
        "fullscreen",
        "vsync",
        "hdr10 output",
        "upscaler",
        "upscaler quality",
        "upscaler scale",
        "dlss mode",
        "dlss upscaling",
        "amd fsr upscaler",
        "fsr quality",
        "render scale",
        "frame generation",
        "dlss frame generation",
        "frame-rate cap",
        "frame rate cap",
        "frame rate",
        "60 fps cap",
        "texture detail",
        "ray tracing",
        "console profile",
        "input mode",
        "button prompts",
        "mouse sensitivity",
        "interface language",
        "skip the intro movie",
        "skip the intro",
        "performance overlay",
    ];
    let label = flag.label.trim().to_lowercase();
    LABELS.contains(&label.as_str()) || label.starts_with("series s profile")
}

/// Every word typed has to turn up somewhere: name, explanation, group, key or a choice.
pub fn matches(flag: &FlagSpec, query: &str) -> bool {
    let mut text = format!(
        "{} {} {} {} {} {} {}",
        option_menu::display_label(flag.label.trim()),
        option_menu::display_description(flag.desc.trim()),
        flag.label,
        flag.desc,
        flag.key,
        flag.section,
        group_of(flag).label()
    )
    .to_lowercase();
    for choice in option_menu::choices_for(flag).unwrap_or_default() {
        text.push(' ');
        text.push_str(&choice.label.to_lowercase());
        text.push(' ');
        text.push_str(&option_menu::display_label(&choice.label).to_lowercase());
    }
    query
        .to_lowercase()
        .split_whitespace()
        .all(|word| text.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flag(key: &str, label: &str, section: &str) -> FlagSpec {
        FlagSpec {
            key: key.to_owned(),
            label: label.to_owned(),
            section: section.to_owned(),
            ..FlagSpec::default()
        }
    }

    #[test]
    fn the_option_decides_before_the_recipes_section() {
        for (key, label, section, group) in [
            (
                "LARP_MOUSE_CAMERA",
                "Direct mouse camera",
                "Upscaling",
                Group::Controls,
            ),
            (
                "LARP_LANGUAGE",
                "Interface language",
                "Performance",
                Group::Game,
            ),
            (
                "LARP_SKIP_INTRO",
                "Skip the intro movie",
                "Picture",
                Group::Game,
            ),
            ("VICTORY_DLSS_MODE", "DLSS mode", "", Group::Upscaling),
            ("--res {value}", "Output size", "Picture", Group::Picture),
            (
                "--fps {value}",
                "Frame rate cap",
                "Frame generation",
                Group::Speed,
            ),
            ("--rt", "Ray tracing", "", Group::Picture),
            ("LARP_DLSS_PATH", "DLSS folder", "Runtimes", Group::Advanced),
            (
                "LARP_PERF_OVERLAY",
                "Performance overlay",
                "Input",
                Group::Fixes,
            ),
            ("LARP_CORES", "CPU placement", "Performance", Group::Speed),
            (
                "VICTORY_RELAY",
                "Relay mode",
                "Play defaults",
                Group::Advanced,
            ),
        ] {
            assert_eq!(group_of(&flag(key, label, section)), group, "{key}");
        }
    }

    #[test]
    fn search_needs_every_word_and_reads_the_choices() {
        let upscaler = flag("LARP_UPSCALER", "Upscaler", "Upscaling");
        assert!(matches(&upscaler, "xess"));
        assert!(matches(&upscaler, "超分辨率 XeSS"));
        assert!(matches(&upscaler, "UPSC intel xess") == matches(&upscaler, "intel"));
        assert!(!matches(&upscaler, "upscaler mouse"));
        assert!(matches(&upscaler, "  "));
    }

    #[test]
    fn shipped_recipes_spread_over_the_groups() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Recipes");
        let text = std::fs::read_to_string(dir.join("cnf.json")).unwrap();
        let recipe: vl_core::recipe::Recipe =
            serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap();
        let common = recipe.flags.iter().filter(|flag| is_common(flag)).count();
        assert!((6..=25).contains(&common), "{common} common options");
        for group in Group::ALL {
            let count = recipe
                .flags
                .iter()
                .filter(|flag| group_of(flag) == group)
                .count();
            assert!(count <= 45, "{} holds {count}", group.label());
        }
    }
}
