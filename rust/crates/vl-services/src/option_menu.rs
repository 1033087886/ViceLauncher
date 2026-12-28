//! Curated launch-option metadata and hardware-aware presets for the port options menu.
//! Researched from the shipped recipes and PortWatch's top ports (Whiskey, SHADDER, VODKA,
//! larp-more-better, PengVIn, Darner, Larpcity/CNF, VIctory lowmem, AMER, LMB, MiniXS).

use crate::score::Rig;
use serde_json::{Map, Value};
use std::borrow::Cow;
use std::collections::BTreeMap;
use vl_core::recipe::{FlagSpec, Recipe};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuChoice {
    pub value: Cow<'static, str>,
    pub label: Cow<'static, str>,
    pub hint: &'static str,
    /// Shown as a recommended pick for this card class (GPU vendor / VRAM).
    pub tag: &'static str,
}

const fn c(
    value: &'static str,
    label: &'static str,
    hint: &'static str,
    tag: &'static str,
) -> MenuChoice {
    MenuChoice {
        value: Cow::Borrowed(value),
        label: Cow::Borrowed(label),
        hint,
        tag,
    }
}

const CONSOLE_MODEL: &[MenuChoice] = &[
    c(
        "series-x",
        "Series X",
        "完整的 10 GB 主机配置，建议使用 16 GB 及以上显卡",
        "16 GB+",
    ),
    c(
        "series-s",
        "Series S",
        "轻量的 8 GB 配置，更适合 8–12 GB 显卡",
        "8–12 GB",
    ),
];

const UNIMPLEMENTED: &[MenuChoice] = &[
    c(
        "trap",
        "Stop safely",
        "遇到不支持的调用时停止，避免静默跳过",
        "",
    ),
    c("zero", "Return zero", "跳过不支持的调用并继续", ""),
];

const RES_VICTORY: &[MenuChoice] = &[
    c("1440", "1440p", "输出和场景均为 2560×1440", "12 GB+"),
    c(
        "1080to1440",
        "1080p → 1440p",
        "游戏将 1080p 场景放大至 1440p，速度更快",
        "8 GB",
    ),
    c("4k", "4K", "原始 3840×2160 输出", "高端"),
];

const DLSS_MODES: &[MenuChoice] = &[
    c("quality", "Quality", "画质最佳，性能略有提升", "12 GB+"),
    c("balanced", "Balanced", "兼顾清晰度与性能", "8 GB"),
    c(
        "performance",
        "Performance",
        "画面稍柔和，帧率更高",
        "6–8 GB",
    ),
    c(
        "ultraperformance",
        "Ultra Performance",
        "最快的 DLSS 预设，画面最柔和",
        "",
    ),
    c("dlaa", "DLAA", "原生分辨率，使用 DLSS 抗锯齿", ""),
    c("off", "Off", "关闭 DLSS 超分辨率", ""),
];

const FRAMEGEN: &[MenuChoice] = &[
    c(
        "2",
        "2×",
        "每渲染一帧生成一帧，适用于 RTX 40 / RDNA 3",
        "RTX 40/50",
    ),
    c("3", "3×", "多帧生成，适用于 RTX 50 系列", "RTX 50"),
    c("4", "4×", "多帧生成，适用于 RTX 50 系列", ""),
    c("5", "5×", "多帧生成，适用于 RTX 50 系列", ""),
    c("6", "6×", "多帧生成，适用于 RTX 50 系列", ""),
];

const FG_TYPE: &[MenuChoice] = &[
    c(
        "auto",
        "Auto",
        "优先使用 DLSS 帧生成，不可用时使用 FSR 3",
        "推荐",
    ),
    c("dlss", "DLSS", "NVIDIA DLSS 帧生成", "NVIDIA"),
    c("fsr", "FSR 3", "AMD FidelityFX 帧生成", "AMD"),
    c("fsr4", "FSR 4", "实验性功能，最高支持 2×", ""),
];

const FPS_CAP: &[MenuChoice] = &[
    c("30", "30 fps", "主机帧率，负载最低", "6 GB"),
    c("60", "60 fps", "流畅稳定", "推荐"),
    c("120", "120 fps", "适合高刷新率显示器", "高端"),
    c("1000", "Uncapped", "不限制帧率，只保持帧间隔均匀", ""),
];

const PRECOMPILE: &[MenuChoice] = &[
    c(
        "smart",
        "Smart",
        "先编译必需的着色器，其余在后台编译",
        "推荐",
    ),
    c(
        "first",
        "Previously used",
        "优先预热之前运行时用过的着色器",
        "",
    ),
    c("all", "All", "启动前全部编译，启动最慢，卡顿最少", ""),
    c("off", "Off", "不预编译", ""),
];

const OUTPUT_SIZES: &[MenuChoice] = &[
    c("monitor", "Monitor native", "使用屏幕的原生分辨率", "推荐"),
    c("1280x720", "720p", "1280×720", "6 GB"),
    c("1920x1080", "1080p", "1920×1080", "6–8 GB"),
    c("2560x1440", "1440p", "2560×1440", "12 GB+"),
    c("3440x1440", "Ultrawide 1440p", "3440×1440 (21:9)", ""),
    c("3840x2160", "4K", "3840×2160", "高端"),
    c("5120x2160", "Super ultrawide", "5120×2160 (21:9)", ""),
];

const PENGVIN_UPSCALER_QUALITY: &[MenuChoice] = &[
    c("native", "Native", "不使用超分辨率", "16 GB+"),
    c("ultra_quality", "Ultra Quality", "非常接近原生分辨率", ""),
    c("quality", "Quality", "适合多数显卡的默认设置", "12 GB+"),
    c("balanced", "Balanced", "兼顾清晰度与速度", "8 GB"),
    c("performance", "Performance", "速度更快，画面更柔和", "6 GB"),
    c(
        "ultra_performance",
        "Ultra Performance",
        "速度最快，画面最柔和",
        "",
    ),
];

const UPSCALER: &[MenuChoice] = &[
    c("dlss", "DLSS", "NVIDIA DLSS，适合 RTX 显卡", "NVIDIA"),
    c("dlss-rr", "DLSS Ray Reconstruction", "DLSS 光线重建", ""),
    c(
        "fsr",
        "FSR",
        "AMD FidelityFX 超分辨率，支持大多数显卡",
        "AMD",
    ),
    c("dittosr", "DittoSR", "DittoSR 超分辨率", ""),
    c("xess", "XeSS", "Intel XeSS，支持 Arc 等显卡", "Intel"),
    c(
        "native",
        "Native / DLAA",
        "原生分辨率，使用 DLSS 抗锯齿",
        "",
    ),
    c("off", "Off", "不使用超分辨率", ""),
];

const FSR_MODES: &[MenuChoice] = &[
    c("auto", "Auto", "检测到 AMD 相关文件时选择质量模式", "推荐"),
    c("native", "Native", "原生分辨率，使用 FSR", ""),
    c("quality", "Quality", "画质最佳", "12 GB+"),
    c("balanced", "Balanced", "兼顾清晰度与速度", "8 GB"),
    c("performance", "Performance", "速度更快，画面更柔和", "6 GB"),
    c(
        "ultraperformance",
        "Ultra Performance",
        "速度最快，画面最柔和",
        "",
    ),
];

const PENGVIN_RT: &[MenuChoice] = &[
    c(
        "off",
        "Off",
        "在 Radeon 显卡上减少 GPU 耗时和显存占用",
        "推荐",
    ),
    c("on", "On", "开启光线追踪", ""),
    c("custom", "Custom", "使用移植版的自定义光追设置", ""),
];

const PENGVIN_UPSCALER: &[MenuChoice] = &[
    c("dlss", "DLSS", "NVIDIA DLSS", "NVIDIA"),
    c(
        "fsr4",
        "FSR 4",
        "适用于 RDNA 2 及以上架构的 AMD FSR 4",
        "AMD RDNA 2+",
    ),
    c("fsr3", "FSR 3.1", "AMD FSR 3.1", "AMD"),
    c("xess", "XeSS", "Intel XeSS", "Intel"),
    c("title", "Game default (TAAU)", "保留内置的 TAAU", ""),
    c("off", "Off", "原生分辨率", ""),
];

const PENGVIN_FRAMEGEN: &[MenuChoice] = &[
    c("off", "Off", "不生成额外帧", ""),
    c("fsr", "FSR", "AMD FidelityFX 帧生成", "AMD"),
    c(
        "lite",
        "DLSS Lite",
        "轻量版 DLSS 帧生成，需要 NVIDIA 游戏文件",
        "RTX 40/50",
    ),
    c(
        "full",
        "DLSS Full",
        "完整版 DLSS 帧生成，需要 NVIDIA 游戏文件",
        "RTX 40/50",
    ),
    c("xefg", "XeSS FG", "Intel XeSS 帧生成", "Intel"),
    c("apex_nr", "APEX NR", "实验性神经渲染", ""),
];

const DISPLAY_MODE: &[MenuChoice] = &[
    c(
        "borderless",
        "Borderless",
        "全屏窗口，方便用 Alt+Tab 切换",
        "推荐",
    ),
    c("fullscreen", "Fullscreen", "独占全屏", ""),
    c("windowed", "Windowed", "窗口模式", ""),
];

const UPSCALER_SCALE_LARP: &[MenuChoice] = &[
    c("native", "Native", "不使用超分辨率", "16 GB+"),
    c("ultra quality", "Ultra Quality", "非常接近原生分辨率", ""),
    c("quality", "Quality", "适合多数显卡的默认设置", "12 GB+"),
    c("balanced", "Balanced", "兼顾清晰度与速度", "8 GB"),
    c("performance", "Performance", "速度更快，画面更柔和", "6 GB"),
    c(
        "ultra performance",
        "Ultra Performance",
        "速度最快，画面最柔和",
        "",
    ),
    c("0.667", "Scale 0.667", "约为原生分辨率的 67%", ""),
    c("0.58", "Scale 0.58", "AMER 针对 8 GB 显卡的建议值", "8 GB"),
    c("0.50", "Scale 0.50", "50%，最适合 6 GB 显卡", "6 GB"),
];

const FRAME_GEN_LARP: &[MenuChoice] = &[
    c("2x", "2×", "每渲染一帧生成一帧", "RTX 40/50"),
    c("3x", "3×", "每渲染一帧生成两帧", ""),
    c("4x", "4×", "生成三帧", ""),
    c("5x", "5×", "生成四帧", ""),
    c("6x", "6×", "生成五帧", ""),
    c("off", "Off", "禁用帧生成", ""),
];

const FRAME_GENERATOR: &[MenuChoice] = &[
    c("dlss", "DLSS", "NVIDIA DLSS 帧生成", "NVIDIA"),
    c("fsr", "FSR", "AMD FidelityFX 帧生成", "AMD"),
    c("mvfg", "MVFG", "多帧生成后端", ""),
    c("ditto", "DittoSR", "DittoSR 帧生成", ""),
];

const REFLEX: &[MenuChoice] = &[
    c(
        "boost",
        "Boost",
        "延迟最低，使显卡保持最高频率",
        "RTX 40/50",
    ),
    c("on", "On", "NVIDIA Reflex 低延迟模式", "NVIDIA"),
    c("off", "Off", "禁用 Reflex", ""),
];

const TEXTURE_DETAIL: &[MenuChoice] = &[
    c("full", "Full", "使用游戏原有精度的流式纹理", "12 GB+"),
    c(
        "1 level down",
        "1 level down",
        "降低纹理精度，适合显存紧张的显卡",
        "8 GB",
    ),
    c(
        "2 levels down",
        "2 levels down",
        "纹理精度最低，内存占用最少",
        "6 GB",
    ),
];

const DLSS_PRESET: &[MenuChoice] = &[
    c("default", "Default", "使用驱动程序的默认预设", ""),
    c("k", "K", "适用于多数 RTX 显卡的推荐预设", "推荐"),
    c("m", "M", "高端显卡预设", "高端"),
    c("j", "J", "较早的预设", ""),
    c("l", "L", "较早的预设", ""),
];

const CORES: &[MenuChoice] = &[
    c(
        "free",
        "Free cores",
        "Intel 混合架构处理器的默认设置",
        "推荐",
    ),
    c("fast", "Fast cores", "优先使用性能核", ""),
    c("title", "Title placement", "保持游戏原有的核心分配", ""),
    c("spread", "Spread", "将线程分散到各个核心", ""),
    c("tiers", "Three tiers", "启用三级核心分配", ""),
];

const THREADS: &[MenuChoice] = &[
    c("low", "Low", "使用较少的编译线程", "6 GB"),
    c("medium", "Medium", "适中的压缩负载", ""),
    c("high", "High", "推荐默认值，使用 75% 的核心", "推荐"),
    c("max", "Max", "使用全部可用线程", "高端"),
];

const PREWARM: &[MenuChoice] = &[
    c("full", "Full", "启动时预热全部着色器和管线", "12 GB+"),
    c(
        "essential",
        "Essential",
        "只预热游戏初期所需的内容，启动更快",
        "8 GB",
    ),
];

const FRAME_PACING: &[MenuChoice] = &[
    c("smooth", "Smooth", "根据最近的帧耗时动态调整", "推荐"),
    c("cap", "Cap", "使用现有帧率上限", ""),
    c("static", "Static", "固定帧间隔", ""),
];

const CONTROLS: &[MenuChoice] = &[
    c("auto", "Auto", "跟随最近使用的设备", "推荐"),
    c("mnk", "Mouse + keyboard", "强制捕获键鼠输入", ""),
    c("pad", "Controller", "仅使用手柄，禁用原始鼠标输入捕获", ""),
];

const PROMPTS: &[MenuChoice] = &[
    c("auto", "Auto", "跟随最近使用的设备", "推荐"),
    c("xbox", "Xbox", "Xbox 按键提示", ""),
    c("playstation", "PlayStation", "PlayStation 按键提示", ""),
    c("keys", "Keyboard", "键盘按键提示", ""),
];

const DARNER_PROMPT: &[MenuChoice] = &[
    c("auto", "Auto", "跟随已连接的手柄", ""),
    c("xbox", "Xbox", "Xbox 按键提示（默认）", "推荐"),
    c("playstation", "PlayStation", "PlayStation 按键提示", ""),
    c("keyboard", "Keyboard", "键盘按键提示", ""),
];

const JAXE_RATES: &[MenuChoice] = &[
    c("0", "Uncapped", "不限制帧率", ""),
    c("30", "30 fps", "游戏设计的原始速度", "推荐"),
    c("60", "60 fps", "流畅稳定", ""),
    c("120", "120 fps", "适合高刷新率显示器", ""),
];

const JAXE_SCALE: &[MenuChoice] = &[
    c("0.6667", "Quality (0.6667)", "最清晰的超分辨率模式", "推荐"),
    c("0.58", "Balanced (0.58)", "兼顾清晰度与速度", "8 GB"),
    c("0.5", "Performance (0.5)", "速度最快，画面最柔和", "6 GB"),
];

const JAXE_FG: &[MenuChoice] = &[c(
    "2x",
    "2×",
    "每两帧游戏画面之间生成一帧，需要 FSR 或 XeSS",
    "",
)];

const KEY_PROMPT: &[MenuChoice] = &[
    c("1", "Keyboard keys", "提示中显示绑定的键盘按键", ""),
    c(
        "0",
        "Controller icons",
        "原始手柄图标（显式传入 0）",
        "推荐",
    ),
];

const TITLE_WATCHDOG: &[MenuChoice] = &[c(
    "0",
    "Disable watchdog",
    "防止 30 秒看门狗在长时间卡顿时退出游戏，但真正卡死时也不会自动退出",
    "",
)];

const LEONIDA_UPSCALE: &[MenuChoice] = &[
    c(
        "dlss",
        "DLSS",
        "NVIDIA DLSS 文件（需运行一次 Get-NVIDIA-DLSS.cmd）",
        "NVIDIA",
    ),
    c("stretch", "Stretch", "保持画面缩放至屏幕大小", "推荐"),
];

const JAXE_UPSCALER: &[MenuChoice] = &[
    c("fsr", "FSR", "AMD FidelityFX 超分辨率", "AMD"),
    c("xess", "XeSS", "Intel XeSS", "Intel"),
    c("off", "Off", "原生分辨率", ""),
];

const JAXE_SERIES: &[MenuChoice] = &[c(
    "s",
    "Series S profile",
    "适合 8–12 GB 显卡的轻量主机配置",
    "8–12 GB",
)];

const JAXE_FRAME_GENERATOR: &[MenuChoice] = &[
    c("fsr", "FSR", "AMD FidelityFX 帧生成", "AMD"),
    c("xess", "XeSS", "Intel XeSS 帧生成", "Intel"),
];

const JAXE_MESH: &[MenuChoice] = &[c(
    "exact",
    "Exact mesh counts",
    "修复 RX 6000 系列在高负载下的驱动崩溃",
    "AMD RX 6000",
)];

const MOUSE_CAMERA: &[MenuChoice] = &[
    c("direct", "Direct", "1:1 原生鼠标视角控制", "推荐"),
    c("stick", "Stick emulation", "用鼠标模拟右摇杆", ""),
];

const PERF_OVERLAY: &[MenuChoice] = &[
    c("off", "Off", "隐藏（游戏中按 F9 切换）", ""),
    c("mini", "Mini", "最小面板", "推荐"),
    c("small", "Small", "小型面板", ""),
    c("1", "Medium", "中型面板", ""),
];

const RT_ULTRA: &[MenuChoice] = &[
    c("off", "Off", "禁用光线追踪", "推荐"),
    c("auto", "Auto", "自动降噪", ""),
    c("crisp", "Crisp", "清晰降噪预设", ""),
    c("max", "Max", "最高质量", ""),
    c("raw", "Raw", "原始降噪预设", ""),
    c("rr", "Ray Reconstruction", "DLSS 光线重建", ""),
];

const RT_EXPERIMENTAL: &[MenuChoice] = &[
    c("off", "Off", "关闭（安全）", "推荐"),
    c("on", "On", "实验性光线追踪", ""),
    c("default", "Default", "移植版默认值", ""),
];

const RT_PROBES: &[MenuChoice] = &[
    c("32", "32 probes", "最佳质量", "12 GB+"),
    c("16", "16 probes", "均衡", ""),
    c("8", "8 probes", "最低内存占用", "8 GB"),
];

const LOD_SCALE: &[MenuChoice] = &[
    c("0.50", "0.50", "近距离绘制", "6 GB"),
    c("0.75", "0.75", "缩短绘制距离", "8 GB"),
    c("1.00", "1.00", "游戏默认值", "12 GB+"),
    c("1.50", "1.50", "扩大绘制距离", ""),
    c("2.00", "2.00", "远距离绘制", ""),
    c("3.00", "3.00", "最大绘制距离", ""),
];

const LANGUAGE: &[MenuChoice] = &[
    c("auto", "Auto", "跟随 Windows", "推荐"),
    c("en", "English", "", ""),
    c("de", "Deutsch", "", ""),
    c("fr", "Français", "", ""),
    c("es", "Español", "", ""),
    c("pl", "Polski", "", ""),
    c("pt-BR", "Português (BR)", "", ""),
    c("tr", "Türkçe", "", ""),
    c("zh-CN", "简体中文", "", ""),
    c("zh-TW", "繁體中文", "", ""),
];

const MOUSE_SENS: &[MenuChoice] = &[
    c("0.5", "0.5×", "视角移动较慢", ""),
    c("0.75", "0.75×", "略慢", ""),
    c("1.0", "1.0×", "默认", "推荐"),
    c("1.25", "1.25×", "略快", ""),
    c("1.5", "1.5×", "快", ""),
    c("2.0", "2.0×", "非常快", ""),
];

const EXPOSURE: &[MenuChoice] = &[
    c("-1.0", "-1.0 EV", "更暗", ""),
    c("-0.5", "-0.5 EV", "稍暗", ""),
    c("0.0", "0.0 EV", "默认", "推荐"),
    c("0.5", "+0.5 EV", "稍亮", ""),
    c("1.0", "+1.0 EV", "更亮", ""),
];

const SKIP_BINK: &[MenuChoice] = &[
    c("1", "One-shot intros", "跳过标志和一次性开场动画", "推荐"),
    c("all", "All movies", "同时跳过循环播放的菜单背景", ""),
];

const FG_BACKEND: &[MenuChoice] = &[
    c("ngx", "NGX", "使用 LARP 自带的 DLSS 路径", "推荐"),
    c(
        "streamline",
        "Streamline",
        "使用可选的 NVIDIA Streamline 路径",
        "",
    ),
];

const SL_BUFFERS: &[MenuChoice] = &[
    c("2", "2 buffers", "最低延迟", "推荐"),
    c("3", "3 buffers", "均衡", ""),
    c("4", "4 buffers", "默认", ""),
    c("6", "6 buffers", "帧间隔更平稳", ""),
    c("8", "8 buffers", "最大缓冲量", ""),
];

const XESS_FG: &[MenuChoice] = &[
    c("off", "Off", "已禁用", "推荐"),
    c("2", "2×", "2× 帧生成", ""),
    c("3", "3×", "3× 帧生成", ""),
    c("4", "4×", "4× 帧生成", ""),
];

const DARK_TITLE: &[MenuChoice] = &[
    c("auto", "Auto", "跟随 Windows 主题", "推荐"),
    c("1", "Dark", "强制使用深色标题栏", ""),
    c("0", "Light", "强制使用浅色标题栏", ""),
];

const DS_TRIGGERS: &[MenuChoice] = &[
    c("auto", "Auto", "自动", "推荐"),
    c("on", "On", "通过 USB 和蓝牙使用自适应扳机", ""),
    c("off", "Off", "已禁用", ""),
];

const DS_HAPTICS: &[MenuChoice] = &[
    c("auto", "Auto", "自动", "推荐"),
    c("on", "On", "将触觉反馈发送到振动执行器", ""),
    c("off", "Off", "已禁用", ""),
];

const LIGHTBAR: &[MenuChoice] = &[
    c("game", "Game controlled", "由游戏控制灯条", "推荐"),
    c("off", "Off", "关闭灯条", ""),
    c("red", "Red", "", ""),
    c("green", "Green", "", ""),
    c("blue", "Blue", "", ""),
    c("cyan", "Cyan", "", ""),
    c("magenta", "Magenta", "", ""),
    c("yellow", "Yellow", "", ""),
    c("white", "White", "", ""),
];

const TRIGGER_RUMBLE: &[MenuChoice] = &[
    c("vibration", "Vibration", "动态 28–80 Hz（默认）", "推荐"),
    c("wall", "Wall", "模拟硬阻力", ""),
];

const MFG_UNLOCKER: &[MenuChoice] = &[
    c(
        "auto",
        "Auto",
        "在 RTX 40 及以上系列启用 3×–6× DLSS 多帧生成，检测到解锁组件时自动加载",
        "RTX 40+",
    ),
    c("1", "On", "启用内置的多帧生成解锁组件", "RTX 30/40"),
    c("0", "Off", "已禁用", ""),
];

const AGILITY: &[MenuChoice] = &[
    c(
        "0",
        "Skip bundled Agility SDK",
        "使用 Windows 自带的 D3D12 运行库",
        "",
    ),
    c(
        "1",
        "Use bundled Agility SDK",
        "默认使用自带的运行库",
        "推荐",
    ),
];

const VICTORY_ON_OFF: &[MenuChoice] =
    &[c("1", "On", "已启用", "推荐"), c("0", "Off", "已禁用", "")];

const VICTORY_LEVELS: &[MenuChoice] = &[
    c("auto", "Auto", "仅适用于显存不超过 8 GB 的显卡", "推荐"),
    c("1", "On", "始终按需加载纹理级别，可节省 2–3 GB 显存", ""),
    c("0", "Off", "完整纹理细节", "12 GB+"),
];

const AMER_GPU: &[MenuChoice] = &[
    c(
        "nort",
        "No-RT runtime",
        "适用于 GTX 16 系列或关闭光追的 RTX 显卡",
        "",
    ),
    c(
        "legacy",
        "Legacy runtime",
        "GTX 10 系列实验性兼容运行库",
        "",
    ),
];

const AMER_VRAM: &[MenuChoice] = &[
    c("8", "8 GB optimizer", "显存预算 6400 MB", "8 GB"),
    c("off", "Optimizer off", "适用于 12 GB 及以上显卡", "12 GB+"),
];

const AMER_CONSOLE: &[MenuChoice] = &[c(
    "series-x",
    "Series X",
    "16 GB 及以上显卡使用 Series X 配置启动",
    "16 GB+",
)];

const STREAM_BUDGET: &[MenuChoice] = &[
    c("1536", "1536 MB", "适合 6 GB 显卡的紧凑预算", "6 GB"),
    c("2048", "2048 MB", "适合 8 GB 显卡的保守预算", "8 GB"),
    c("2560", "2560 MB", "适中的预算", ""),
    c("3072", "3072 MB", "充裕的预算", ""),
    c("4096", "4096 MB", "较大的预算", ""),
];

const CARD_BUDGET: &[MenuChoice] = &[
    c("4096", "4096 MB", "4 GB 显卡预算", ""),
    c("6144", "6144 MB", "6 GB 显卡预算", "6 GB"),
    c("8192", "8192 MB", "8 GB 显卡预算", "8 GB"),
    c("12288", "12288 MB", "12 GB 显卡预算", "12 GB"),
    c("16384", "16384 MB", "16 GB 显卡预算", "16 GB+"),
];

const NUM_8: &[MenuChoice] = &[
    c("4", "4", "", ""),
    c("8", "8", "", "推荐"),
    c("12", "12", "", ""),
    c("25", "25", "", ""),
];
const NUM_CACHE: &[MenuChoice] = &[
    c("0", "Off", "", ""),
    c("64", "64 MB", "", ""),
    c("128", "128 MB", "", ""),
    c("192", "192 MB", "", "推荐"),
    c("256", "256 MB", "", ""),
    c("512", "512 MB", "", ""),
];
const NUM_STAGING: &[MenuChoice] = &[
    c("16", "16 MB", "", ""),
    c("32", "32 MB", "", "推荐"),
    c("64", "64 MB", "", ""),
    c("128", "128 MB", "", ""),
    c("256", "256 MB", "", ""),
];
const NUM_STACK: &[MenuChoice] = &[
    c("0", "2 MiB", "最低", ""),
    c("32", "32 MiB", "", ""),
    c("64", "64 MiB", "", "推荐"),
    c("128", "128 MiB", "", ""),
];
const NUM_REFRESH: &[MenuChoice] = &[
    c("60", "60 Hz", "", ""),
    c("120", "120 Hz", "", "推荐"),
    c("144", "144 Hz", "", ""),
    c("165", "165 Hz", "", ""),
    c("240", "240 Hz", "", ""),
];
const NUM_HDR_NITS: &[MenuChoice] = &[
    c("400", "400 nits", "", ""),
    c("600", "600 nits", "", ""),
    c("1000", "1000 nits", "", "推荐"),
    c("1500", "1500 nits", "", ""),
    c("2000", "2000 nits", "", ""),
];
const NUM_PAPER_WHITE: &[MenuChoice] = &[
    c("80", "80 nits", "", ""),
    c("100", "100 nits", "", ""),
    c("150", "150 nits", "", "推荐"),
    c("200", "200 nits", "", ""),
    c("300", "300 nits", "", ""),
    c("400", "400 nits", "", ""),
];
const NUM_GAIN: &[MenuChoice] = &[
    c("4.0", "4 dB", "", ""),
    c("6.0", "6 dB", "", ""),
    c("8.0", "8 dB", "", "推荐"),
    c("10.0", "10 dB", "", ""),
    c("12.0", "12 dB", "", ""),
];
const CAMERA_SENS: &[MenuChoice] = &[
    c("0.001", "0.0010", "", ""),
    c("0.0015", "0.0015", "默认", "推荐"),
    c("0.002", "0.0020", "", ""),
    c("0.0025", "0.0025", "", ""),
];
const SHARPENING: &[MenuChoice] = &[
    c("off", "Off", "", ""),
    c("0.25", "0.25", "", ""),
    c("0.5", "0.5", "", "推荐"),
    c("0.75", "0.75", "", ""),
    c("1.0", "1.0", "", ""),
];

const LMB_PROFILES: &[MenuChoice] = &[
    c(
        "high-end-pc",
        "High-end PC",
        "适合 24 GB 及以上显卡和高速 CPU",
        "高端",
    ),
    c(
        "series-x",
        "Series X",
        "完整配置，适用于 16 GB 及以上显卡",
        "16 GB+",
    ),
    c("ps5-pro", "PS5 Pro", "PS5 Pro 配置", ""),
    c("series-s", "Series S", "8–12 GB 配置", "8–12 GB"),
    c("low-end", "Low-end", "6 GB 显卡", "6 GB"),
    c("auto", "Auto", "首次启动时由程序根据显存选择", "推荐"),
];
const VODKA_PROFILES: &[MenuChoice] = &[c(
    "s",
    "Series S profile",
    "内存占用更低，更适合 8 GB 或 12 GB 显卡",
    "8–12 GB",
)];
const CNF_PROFILES: &[MenuChoice] = &[c(
    "x",
    "Series X profile",
    "使用完整的 Series X 配置。关闭后保留适用于 8–12 GB 显卡的轻量 Series S 配置",
    "16 GB+",
)];
const SUBRENDER_WORKERS: &[MenuChoice] = &[
    c(
        "auto",
        "Auto",
        "根据 CPU 线程数选择稳妥的工作线程数",
        "推荐",
    ),
    c("5", "5 workers", "适用于 8–12 线程的 CPU", ""),
    c("6", "6 workers", "", ""),
    c("8", "8 workers", "游戏默认值", ""),
    c("4", "4 workers", "最少异步工作线程", ""),
];
const GUARD_HOT: &[MenuChoice] = &[
    c("20", "20 ms", "Wine 下的默认设置，重复写入更流畅", "推荐"),
    c("0", "0 ms", "始终保持受保护页面处于保护状态", ""),
    c("10", "10 ms", "", ""),
    c("40", "40 ms", "", ""),
];
const CPU_VARIANTS: &[MenuChoice] = &[
    c("x86-64-v3", "x86-64-v3", "适合较新 CPU 的程序版本", "推荐"),
    c(
        "znver5",
        "Zen 5",
        "针对 AMD Zen 5 优化的程序版本",
        "Ryzen Zen 5",
    ),
];
const FRAME_RATES: &[MenuChoice] = &[
    c("30", "30 fps", "主机帧率", "6 GB"),
    c("40", "40 fps", "", ""),
    c("60", "60 fps", "流畅稳定", "推荐"),
    c("90", "90 fps", "", ""),
    c("120", "120 fps", "适合高刷新率显示器", "高端"),
    c("144", "144 fps", "", ""),
    c("240", "240 fps", "", ""),
];

const VICTORY_BLOCK_ROOM: &[MenuChoice] = &[
    c("192", "192 MB", "6 GB 显卡的可用空间预算", "6 GB"),
    c("256", "256 MB", "8 GB 显卡的可用空间预算", "8 GB"),
    c("384", "384 MB", "12 GB 及以上显卡的可用空间预算", "12 GB+"),
];
const VICTORY_TRIM_MB: &[MenuChoice] = &[
    c("1200", "1200 MB", "可用内存低于 1.2 GB 时开始回收", "16 GB"),
    c("2400", "2400 MB", "在更高的可用内存阈值下回收", "32 GB+"),
    c("4096", "4096 MB", "提前回收", ""),
];
const VICTORY_WAIT: &[MenuChoice] = &[
    c("0", "0 ms", "从不等待", ""),
    c("8", "8 ms", "均衡", "12 GB+"),
    c(
        "25",
        "25 ms",
        "最长等待 25 毫秒，缓解内存紧张时的卡顿",
        "6–8 GB",
    ),
];
const VICTORY_LOWEST: &[MenuChoice] = &[
    c("0", "High priority", "提高编译线程优先级", "推荐"),
    c("1", "Normal priority", "默认优先级", ""),
];
const MINIXS_FPS: &[MenuChoice] = &[
    c("30", "30 fps", "主机帧率", "6 GB"),
    c("60", "60 fps", "流畅稳定", "推荐"),
    c("90", "90 fps", "", ""),
    c("120", "120 fps", "适合高刷新率显示器", "高端"),
];

/// Curated human-readable choices for a flag key. Keys match the recipe's `key` field.
pub fn catalog_for(key: &str) -> Option<&'static [MenuChoice]> {
    let key = key.trim();
    Some(match key {
        "--console" | "--console {value}" | "--set title.console={value}" | "LARP_CONSOLE" => {
            CONSOLE_MODEL
        }
        "--unimplemented" => UNIMPLEMENTED,
        "--res {value}" => RES_VICTORY,
        "--dlss {value}" => DLSS_MODES,
        "--fsr {value}" => FSR_MODES,
        "--framegen {value}" => FRAMEGEN,
        "--fg-type {value}" => FG_TYPE,
        "--fps {value}" => FPS_CAP,
        "--precompile {value}" => PRECOMPILE,
        "--stream-budget" | "LARP_STREAM_BUDGET" | "AMER_STREAM_BUDGET" => STREAM_BUDGET,
        "--card-budget" => CARD_BUDGET,
        "--set display.output={value}" | "LARP_RESOLUTION" => OUTPUT_SIZES,
        "--set display.upscaler={value}" => PENGVIN_UPSCALER,
        "--set display.upscaler_quality={value}" => PENGVIN_UPSCALER_QUALITY,
        "--set display.frame_generation={value}" => PENGVIN_FRAMEGEN,
        "--set display.ray_tracing={value}" => PENGVIN_RT,
        "--set VICTORY_POOL_SMALL={value}"
        | "--set VICTORY_TRIM={value}"
        | "--set VICTORY_SLOT_EVICT={value}"
        | "--set VICTORY_PREFETCH_COLD={value}"
        | "VICTORY_POOL_SMALL"
        | "VICTORY_TRIM"
        | "VICTORY_SLOT_EVICT"
        | "VICTORY_PREFETCH_COLD" => VICTORY_ON_OFF,
        "--set VICTORY_LEVELS_ON_DEMAND={value}" | "VICTORY_LEVELS_ON_DEMAND" => VICTORY_LEVELS,
        "--set VICTORY_BLOCK_ROOM_MB={value}" | "VICTORY_BLOCK_ROOM_MB" => VICTORY_BLOCK_ROOM,
        "--set VICTORY_TRIM_MB={value}" | "VICTORY_TRIM_MB" => VICTORY_TRIM_MB,
        "--set VICTORY_PIPELINE_WAIT_MS={value}" | "VICTORY_PIPELINE_WAIT_MS" => VICTORY_WAIT,
        "--set VICTORY_PIPELINE_LOWEST={value}" | "VICTORY_PIPELINE_LOWEST" => VICTORY_LOWEST,
        "MINIXS_FPS" => MINIXS_FPS,
        "LMB_PROFILE" => LMB_PROFILES,
        "VODKA_PROFILE" => VODKA_PROFILES,
        "CNF_PROFILE" | "CNF_AMD_PROFILE" => CNF_PROFILES,
        "LARP_SUBRENDER_WORKERS" => SUBRENDER_WORKERS,
        "LARP_GUARD_HOT" => GUARD_HOT,
        "LARP_CPU_VARIANT" => CPU_VARIANTS,
        "LARP_FRAME_RATE" => FRAME_RATES,
        "LARP_DISPLAY_MODE" => DISPLAY_MODE,
        "LARP_DISPLAY_REFRESH" => NUM_REFRESH,
        "LARP_UPSCALER" => UPSCALER,
        "LARP_UPSCALER_SCALE" => UPSCALER_SCALE_LARP,
        "LARP_SHARPENING" => SHARPENING,
        "LARP_FRAME_GENERATION" => FRAME_GEN_LARP,
        "LARP_FRAME_GENERATOR" => FRAME_GENERATOR,
        "LARP_REFLEX" => REFLEX,
        "LARP_TEXTURE_DETAIL" => TEXTURE_DETAIL,
        "LARP_DLSS_PRESET" => DLSS_PRESET,
        "LARP_MFG_UNLOCKER" => MFG_UNLOCKER,
        "LARP_CORES" => CORES,
        "LARP_PRELOAD_THREADS" => THREADS,
        "LARP_PREWARM_TIER" => PREWARM,
        "LARP_FRAME_PACING" => FRAME_PACING,
        "LARP_CONTROLS" | "DARNER_CONTROLS" => CONTROLS,
        "LARP_PROMPTS" => PROMPTS,
        "DARNER_PROMPTS" => DARNER_PROMPT,
        "KEY_PROMPTS" => KEY_PROMPT,
        "LARP_TITLE_WATCHDOG" => TITLE_WATCHDOG,
        "GIMZZY_RESOLUTION" | "JAXE_RESOLUTION" => OUTPUT_SIZES,
        "LEONIDA_UPSCALE" => LEONIDA_UPSCALE,
        "LEONIDA_FRAME_GEN" => FRAMEGEN,
        "JAXE_CONSOLE" => JAXE_SERIES,
        "JAXE_CONTROLS" => CONTROLS,
        "JAXE_DISPLAY_MODE" => DISPLAY_MODE,
        "JAXE_FRAME_GENERATION" => JAXE_FG,
        "JAXE_FRAME_GENERATOR" => JAXE_FRAME_GENERATOR,
        "JAXE_FRAME_RATE" => JAXE_RATES,
        "JAXE_PRELOAD_THREADS" => THREADS,
        "JAXE_UPSCALER" => JAXE_UPSCALER,
        "JAXE_UPSCALER_SCALE" => JAXE_SCALE,
        "JAXE_MESH_COUNTS" => JAXE_MESH,
        "LARP_MOUSE_CAMERA" => MOUSE_CAMERA,
        "LARP_PERF_OVERLAY" => PERF_OVERLAY,
        "LARP_RT_ULTRA" => RT_ULTRA,
        "LARP_RT_EXPERIMENTAL" => RT_EXPERIMENTAL,
        "LARP_RT_Q3_PROBES" => RT_PROBES,
        "LARP_LOD_SCALE_DEFAULT" => LOD_SCALE,
        "LARP_LANGUAGE" => LANGUAGE,
        "LARP_MOUSE_SENS" => MOUSE_SENS,
        "LARP_EXPOSURE" => EXPOSURE,
        "LARP_SKIP_BINK" => SKIP_BINK,
        "LARP_FG_BACKEND" => FG_BACKEND,
        "LARP_SL_BUFFERS" => SL_BUFFERS,
        "LARP_XESS_FG" => XESS_FG,
        "LARP_DARK_TITLE" => DARK_TITLE,
        "LARP_DS_TRIGGERS" => DS_TRIGGERS,
        "LARP_DS_HAPTICS" => DS_HAPTICS,
        "LARP_DS_LIGHTBAR" => LIGHTBAR,
        "LARP_DS_TRIGGER_RUMBLE" => TRIGGER_RUMBLE,
        "LARP_AGILITY" => AGILITY,
        "LARP_HDR_MAX_NITS" => NUM_HDR_NITS,
        "LARP_HDR_PAPER_WHITE" => NUM_PAPER_WHITE,
        "LARP_HAPTICS_GAIN_DB" => NUM_GAIN,
        "LARP_MOUSE_CAMERA_SENS" => CAMERA_SENS,
        "LARP_PIPELINE_WAIT_MS" => NUM_8,
        "LARP_INFLATE_CACHE_MB" => NUM_CACHE,
        "LARP_DSTORAGE_STAGING_MB" => NUM_STAGING,
        "LARP_WORKER_STACK_MB" => NUM_STACK,
        "AMER_GPU_MODE" => AMER_GPU,
        "AMER_VRAM_MODE" => AMER_VRAM,
        "AMER_CONSOLE" => AMER_CONSOLE,
        "LARP_PLATFORM" => CONSOLE_MODEL,
        _ => return None,
    })
}

/// Resolves a flag's current (checked, value) like the launch engine does.
pub fn resolve_state(flag: &FlagSpec, options: &Map<String, Value>) -> (bool, Option<String>) {
    let key = flag.key.trim();
    let text = |value: &Value| -> Option<String> {
        match value {
            Value::Null => None,
            Value::String(s) => Some(s.clone()),
            Value::Bool(b) => Some(if *b { "1" } else { "0" }.to_owned()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        }
    };
    let default_text = text(&flag.default);
    let checked = match options.get(key).and_then(text) {
        Some(stored) => stored == "1",
        None => default_text.as_deref().is_some_and(|value| {
            value == "1"
                || value.eq_ignore_ascii_case("true")
                || (flag.kind.eq_ignore_ascii_case("Env") && !value.trim().is_empty())
        }),
    };
    let stored_value = options.get(&format!("{key}:value")).and_then(text);
    let model_value = text(&flag.value);
    let value = match stored_value {
        Some(stored) => Some(stored),
        None => {
            if model_value
                .as_deref()
                .is_some_and(|value| !value.trim().is_empty())
                && default_text
                    .as_deref()
                    .map(str::trim)
                    .map(str::is_empty)
                    .unwrap_or(true)
            {
                model_value
            } else if default_text
                .as_deref()
                .is_some_and(|value| !value.trim().is_empty())
            {
                default_text
            } else {
                model_value
            }
        }
    };
    let value = if flag.kind.eq_ignore_ascii_case("Switch") {
        None
    } else {
        value
    };
    (checked, value)
}

fn flag_text(flag: &FlagSpec, which: &str) -> String {
    let value = match which {
        "value" => &flag.value,
        "default" => &flag.default,
        "off" => &flag.off_value,
        _ => &Value::Null,
    };
    match value {
        Value::String(s) => s.trim().to_owned(),
        Value::Bool(b) => if *b { "1" } else { "0" }.to_owned(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// True when the option is a simple on/off switch rather than a value picker.
pub fn is_toggle(flag: &FlagSpec) -> bool {
    let kind = flag.kind.trim();
    if kind.eq_ignore_ascii_case("Switch") {
        return true;
    }
    if !kind.eq_ignore_ascii_case("Env") {
        return false;
    }
    if own_choices(flag).is_some() || catalog_for(&flag.key).is_some() {
        return false;
    }
    if !flag_text(flag, "off").is_empty() {
        return true;
    }
    let value = flag_text(flag, "value");
    let default = flag_text(flag, "default");
    if value.is_empty() && default.is_empty() {
        let haystack = format!(
            "{} {} {}",
            flag.key.to_lowercase(),
            flag.label.to_lowercase(),
            flag.desc.to_lowercase()
        );
        let looks_like_path = haystack.contains("dir")
            || haystack.contains("home")
            || haystack.contains("path")
            || haystack.contains("folder");
        return !looks_like_path;
    }
    let on_like = |text: &str| {
        text == "1" || text.eq_ignore_ascii_case("true") || text.eq_ignore_ascii_case("on")
    };
    on_like(&value) || on_like(&default)
}

/// Curated choices for a flag, if any. Switches are rendered as toggles instead.
pub fn choices_for(flag: &FlagSpec) -> Option<Vec<MenuChoice>> {
    own_choices(flag).or_else(|| catalog_for(&flag.key).map(<[_]>::to_vec))
}

/// The choices a recipe names itself, as `value` or `value|Label`. Forks read the same option
/// differently, so these come before the shared lists.
pub(crate) fn own_choices(flag: &FlagSpec) -> Option<Vec<MenuChoice>> {
    let list = flag.extra.get("choices")?.as_array()?;
    Some(
        list.iter()
            .filter_map(Value::as_str)
            .map(|text| {
                let (value, label) = text.split_once('|').unwrap_or((text, text));
                MenuChoice {
                    value: Cow::Owned(value.to_owned()),
                    label: Cow::Owned(label.to_owned()),
                    hint: "",
                    tag: "",
                }
            })
            .collect(),
    )
}

/// A recommended launch-option map plus the headline decisions to show in the UI.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Recommendation {
    pub options: BTreeMap<String, String>,
    pub summary: Vec<(String, String)>,
}

pub(crate) fn vendor(rig: &Rig) -> &'static str {
    let text = format!("{} {}", rig.gpu_vendor, rig.gpu_name)
        .trim()
        .to_ascii_uppercase();
    if text.contains("NVIDIA")
        || text.contains("RTX")
        || text.contains("GTX")
        || text.contains("GEFORCE")
    {
        "NVIDIA"
    } else if text.contains("AMD") || text.contains("RADEON") || text.contains("RX ") {
        "AMD"
    } else if text.contains("INTEL") || text.contains("ARC") {
        "INTEL"
    } else {
        ""
    }
}

pub(crate) fn is_rtx_40_or_50(rig: &Rig) -> bool {
    let text = rig.gpu_name.to_ascii_uppercase();
    text.contains("RTX 40")
        || text.contains("RTX 50")
        || text.contains("RTX 4")
        || text.contains("RTX 5")
}

fn is_rtx_30(rig: &Rig) -> bool {
    let text = rig.gpu_name.to_ascii_uppercase();
    text.contains("RTX 30") || text.contains("RTX 3")
}

fn is_gtx_10(rig: &Rig) -> bool {
    rig.gpu_name.to_ascii_uppercase().contains("GTX 10")
}

fn is_gtx_16(rig: &Rig) -> bool {
    let text = rig.gpu_name.to_ascii_uppercase();
    text.contains("GTX 16") || text.contains("GTX 1650") || text.contains("GTX 1660")
}

/// Picks the best documented options for the detected hardware. Only keys present in the
/// recipe are written, so the same logic works for Whiskey, VODKA, larp-more-better, PengVIn,
/// Darner, Larpcity, VIctory lowmem and AMER.
pub fn recommended_for(recipe: &Recipe, rig: &Rig) -> Recommendation {
    let mut out = Recommendation::default();
    let vendor = vendor(rig);
    let vram = rig.vram_gb.max(0);
    let ram = rig.ram_gb.max(0);
    let low_mem = vram > 0 && vram <= 8;
    let has = |key: &str| recipe.flags.iter().any(|flag| flag.key.trim() == key);
    let flag_of = |key: &str| recipe.flags.iter().find(|flag| flag.key.trim() == key);
    let overall = |value: &str, map: &mut BTreeMap<String, String>, key: &str| {
        map.insert(key.to_owned(), "1".to_owned());
        map.insert(format!("{key}:value"), value.to_owned());
    };
    let flag_on = |map: &mut BTreeMap<String, String>, key: &str, on: bool| {
        map.insert(key.to_owned(), if on { "1" } else { "0" }.to_owned());
    };
    let mut note = |label: &str, choice: &str| {
        out.summary.push((
            display_label(label).to_owned(),
            display_label(choice).to_owned(),
        ));
    };

    // Console profile.
    let series_x = vram >= 16;
    for key in [
        "--console",
        "--console {value}",
        "--set title.console={value}",
    ] {
        if flag_of(key).is_some() {
            let value = if series_x { "series-x" } else { "series-s" };
            overall(value, &mut out.options, key);
            note(
                "Console profile",
                if series_x {
                    "Series X (full)"
                } else {
                    "Series S (lighter)"
                },
            );
        }
    }
    if has("LMB_PROFILE") {
        let value = if vram >= 24 {
            "high-end-pc"
        } else if vram >= 16 {
            "series-x"
        } else if vram <= 6 {
            "low-end"
        } else {
            "series-s"
        };
        overall(value, &mut out.options, "LMB_PROFILE");
        let label = catalog_for("LMB_PROFILE")
            .and_then(|choices| choices.iter().find(|choice| choice.value == value))
            .map_or(value, |choice| &*choice.label);
        note("Hardware profile", label);
    }
    if let Some(flag) = flag_of("LARP_PROFILE") {
        let value = if vram >= 16 { "series-x" } else { "series-s" };
        overall(value, &mut out.options, "LARP_PROFILE");
        let _ = flag;
        note(
            "Hardware profile",
            if vram >= 16 { "Series X" } else { "Series S" },
        );
    }
    if has("VODKA_PROFILE") && vram > 0 && vram <= 12 {
        overall("s", &mut out.options, "VODKA_PROFILE");
        note("Profile", "Series S (safer on 8–12 GB)");
    }
    for key in ["CNF_PROFILE", "CNF_AMD_PROFILE"] {
        if has(key) {
            out.options
                .insert(key.to_owned(), if series_x { "1" } else { "0" }.to_owned());
            note(
                "Profile",
                if series_x {
                    "Series X (16 GB+)"
                } else {
                    "Series S (8–12 GB)"
                },
            );
        }
    }
    if has("MINIXS_SERIES_X") {
        out.options.insert(
            "MINIXS_SERIES_X".to_owned(),
            if series_x { "1" } else { "0" }.to_owned(),
        );
        note("Profile", if series_x { "Series X" } else { "Series S" });
    }
    if has("AMER_CONSOLE") && series_x {
        overall("series-x", &mut out.options, "AMER_CONSOLE");
        note("Profile", "Series X (16 GB+)");
    }

    // Upscaler selection.
    let upscaler_for = |vendor: &str, pengvin: bool| match vendor {
        "NVIDIA" => "dlss",
        "AMD" => {
            if pengvin {
                "fsr4"
            } else {
                "fsr"
            }
        }
        "INTEL" => "xess",
        _ => {
            if pengvin {
                "title"
            } else {
                ""
            }
        }
    };
    if has("LARP_UPSCALER") {
        let value = upscaler_for(vendor, false);
        if !value.is_empty() {
            overall(value, &mut out.options, "LARP_UPSCALER");
            note(
                "Upscaler",
                match value {
                    "dlss" => "DLSS (NVIDIA)",
                    "fsr" => "FSR (AMD)",
                    "xess" => "XeSS (Intel)",
                    _ => value,
                },
            );
        }
    }
    if has("--set display.upscaler={value}") {
        let value = upscaler_for(vendor, true);
        overall(value, &mut out.options, "--set display.upscaler={value}");
        note(
            "Upscaler",
            match value {
                "dlss" => "DLSS (NVIDIA)",
                "fsr4" => "FSR 4 (AMD)",
                "xess" => "XeSS (Intel)",
                _ => "Game default (TAAU)",
            },
        );
    }
    if has("AMER_VRAM_MODE") {
        if (7..12).contains(&vram) {
            overall("8", &mut out.options, "AMER_VRAM_MODE");
            note("VRAM profile", "8 GB optimizer");
        } else if vram >= 12 {
            overall("off", &mut out.options, "AMER_VRAM_MODE");
            note("VRAM profile", "Optimizer off (12 GB+)");
        }
    }
    if has("AMER_GPU_MODE") {
        if is_gtx_10(rig) {
            overall("legacy", &mut out.options, "AMER_GPU_MODE");
            note("GPU runtime", "Legacy GTX 10xx");
        } else if is_gtx_16(rig) {
            overall("nort", &mut out.options, "AMER_GPU_MODE");
            note("GPU runtime", "No-RT (GTX 16xx)");
        }
    }
    if has("LARP_UPSCALER_SCALE") {
        let value = if has("AMER_VRAM_MODE") {
            if vram > 0 && vram <= 6 {
                "0.50"
            } else if vram <= 8 {
                "0.58"
            } else {
                "0.667"
            }
        } else if vram > 0 && vram <= 8 {
            "balanced"
        } else if vram >= 24 {
            "ultra quality"
        } else {
            "quality"
        };
        overall(value, &mut out.options, "LARP_UPSCALER_SCALE");
        note(
            "Upscaler quality",
            match value {
                "balanced" => "Balanced",
                "ultra quality" => "Ultra Quality",
                "0.50" => "Scale 0.50",
                "0.58" => "Scale 0.58",
                "0.667" => "Scale 0.667",
                _ => "Quality",
            },
        );
    }
    if has("--set display.upscaler_quality={value}") {
        let value = if low_mem {
            "balanced"
        } else if vram >= 24 {
            "ultra_quality"
        } else {
            "quality"
        };
        overall(
            value,
            &mut out.options,
            "--set display.upscaler_quality={value}",
        );
        note(
            "Upscaler quality",
            match value {
                "balanced" => "Balanced",
                "ultra_quality" => "Ultra Quality",
                _ => "Quality",
            },
        );
    }
    if has("--dlss {value}") {
        let value = if vendor != "NVIDIA" {
            "off"
        } else if low_mem {
            "balanced"
        } else if vram >= 24 {
            "dlaa"
        } else {
            "quality"
        };
        overall(value, &mut out.options, "--dlss {value}");
        note(
            "DLSS mode",
            match value {
                "off" => "Off (not NVIDIA)",
                "balanced" => "Balanced",
                "dlaa" => "DLAA",
                _ => "Quality",
            },
        );
    }
    // Frame generation: only where the card clearly supports it.
    if has("LARP_FRAME_GENERATION") {
        if vendor == "NVIDIA" && is_rtx_40_or_50(rig) {
            overall("2x", &mut out.options, "LARP_FRAME_GENERATION");
            note("Frame generation", "2× (RTX 40/50)");
        } else if vendor == "AMD" && vram >= 12 && has("LARP_FRAME_GENERATOR") {
            overall("2x", &mut out.options, "LARP_FRAME_GENERATION");
            note("Frame generation", "2× (FSR)");
        }
    }
    if has("--framegen {value}") && vendor == "NVIDIA" && is_rtx_40_or_50(rig) {
        overall("2", &mut out.options, "--framegen {value}");
        note("Frame generation", "2× DLSS");
    }
    if has("--set display.frame_generation={value}") {
        let value = match vendor {
            "NVIDIA" if is_rtx_40_or_50(rig) => "full",
            "AMD" if vram >= 12 => "fsr",
            _ => "off",
        };
        overall(
            value,
            &mut out.options,
            "--set display.frame_generation={value}",
        );
        note(
            "Frame generation",
            match value {
                "full" => "DLSS Full",
                "fsr" => "FSR frame generation",
                _ => "Off",
            },
        );
    }
    if has("LARP_FRAME_GENERATOR") && has("LARP_FRAME_GENERATION") {
        let generator = if vendor == "NVIDIA" { "dlss" } else { "fsr" };
        if out.options.contains_key("LARP_FRAME_GENERATION")
            && out.options.get("LARP_FRAME_GENERATION").map(String::as_str) != Some("off")
        {
            overall(generator, &mut out.options, "LARP_FRAME_GENERATOR");
        }
    }
    if has("LARP_FG_BACKEND") && vendor == "NVIDIA" && is_rtx_40_or_50(rig) {
        overall("ngx", &mut out.options, "LARP_FG_BACKEND");
    }
    if has("LARP_DLSS_PRESET") {
        let value = if vram >= 24 || vendor == "NVIDIA" && is_rtx_40_or_50(rig) && vram >= 16 {
            "m"
        } else {
            "k"
        };
        overall(value, &mut out.options, "LARP_DLSS_PRESET");
    }
    if has("LARP_MFG_UNLOCKER") {
        let value = if vendor == "NVIDIA" && is_rtx_30(rig) {
            "1"
        } else if vendor == "NVIDIA" && is_rtx_40_or_50(rig) {
            "auto"
        } else {
            "0"
        };
        overall(value, &mut out.options, "LARP_MFG_UNLOCKER");
    }
    if has("LARP_REFLEX") && vendor == "NVIDIA" {
        overall(
            if is_rtx_40_or_50(rig) { "boost" } else { "on" },
            &mut out.options,
            "LARP_REFLEX",
        );
    }
    // Resolution and frame rate.
    let resolution = if vram > 0 && vram <= 6 {
        "1280x720"
    } else if low_mem {
        "1920x1080"
    } else {
        "2560x1440"
    };
    for key in ["LARP_RESOLUTION", "--set display.output={value}"] {
        if has(key) {
            overall(resolution, &mut out.options, key);
            note(
                "Resolution",
                match resolution {
                    "1280x720" => "1280×720",
                    "1920x1080" => "1920×1080",
                    _ => "2560×1440",
                },
            );
        }
    }
    for key in ["LARP_FRAME_RATE", "MINIXS_FPS", "--fps {value}"] {
        if has(key) {
            let value = if vram > 0 && vram <= 6 { "30" } else { "60" };
            overall(value, &mut out.options, key);
            note(
                "Frame-rate cap",
                if value == "30" { "30 fps" } else { "60 fps" },
            );
        }
    }
    if has("LARP_DISPLAY_MODE") {
        overall("borderless", &mut out.options, "LARP_DISPLAY_MODE");
        note("Display mode", "Borderless");
    }
    if has("LARP_LOD_SCALE_DEFAULT") {
        let value = if low_mem { "0.75" } else { "1.00" };
        overall(value, &mut out.options, "LARP_LOD_SCALE_DEFAULT");
    }
    if has("LARP_PRELOAD_THREADS") {
        let value = if low_mem { "low" } else { "high" };
        overall(value, &mut out.options, "LARP_PRELOAD_THREADS");
    }
    if has("LARP_PREWARM_TIER") {
        let value = if low_mem { "essential" } else { "full" };
        overall(value, &mut out.options, "LARP_PREWARM_TIER");
    }
    if has("LARP_PIPELINE_WAIT_MS") && !low_mem {
        overall("8", &mut out.options, "LARP_PIPELINE_WAIT_MS");
    }
    if has("LARP_KEEP_GRAPHICS_PIPELINES") {
        flag_on(&mut out.options, "LARP_KEEP_GRAPHICS_PIPELINES", ram >= 64);
    }
    if has("LARP_KEEP_LASTING_PIPELINES") {
        flag_on(&mut out.options, "LARP_KEEP_LASTING_PIPELINES", ram > 32);
    }
    if has("LARP_KEEP_DRAWN_PIPELINES") {
        flag_on(&mut out.options, "LARP_KEEP_DRAWN_PIPELINES", true);
    }
    if has("LARP_TEXTURE_DETAIL") && low_mem {
        overall("1 level down", &mut out.options, "LARP_TEXTURE_DETAIL");
    }
    if has("LARP_RT_Q3_PROBES") && low_mem {
        overall("8", &mut out.options, "LARP_RT_Q3_PROBES");
    }
    if has("LARP_RT_EXPERIMENTAL") {
        overall("off", &mut out.options, "LARP_RT_EXPERIMENTAL");
    }
    if has("LARP_RT_ULTRA") {
        overall("off", &mut out.options, "LARP_RT_ULTRA");
    }
    if has("--set display.ray_tracing={value}") {
        overall("off", &mut out.options, "--set display.ray_tracing={value}");
    }
    if has("--precompile {value}") {
        overall("smart", &mut out.options, "--precompile {value}");
        note("Shader precompile", "Smart");
    }
    if has("--fg-type {value}") {
        overall("auto", &mut out.options, "--fg-type {value}");
    }
    if has("LARP_FRAME_PACING") {
        overall("smooth", &mut out.options, "LARP_FRAME_PACING");
    }
    if has("LARP_SKIP_INTRO") {
        flag_on(&mut out.options, "LARP_SKIP_INTRO", true);
    }
    if has("LARP_SKIP_BINK") {
        overall("1", &mut out.options, "LARP_SKIP_BINK");
    }
    if has("LARP_WEATHER_FIX") {
        flag_on(&mut out.options, "LARP_WEATHER_FIX", true);
    }
    if has("LARP_SUBRENDER_WORKERS") {
        overall("auto", &mut out.options, "LARP_SUBRENDER_WORKERS");
    }
    if has("LARP_NO_ADVISOR") {
        flag_on(&mut out.options, "LARP_NO_ADVISOR", true);
    }
    if has("--set display.fullscreen=true") {
        out.options
            .insert("--set display.fullscreen=true".to_owned(), "0".to_owned());
    }
    if has("--set display.vsync=true") {
        out.options
            .insert("--set display.vsync=true".to_owned(), "0".to_owned());
    }
    if has("LARP_HDR") {
        out.options.insert("LARP_HDR".to_owned(), "0".to_owned());
    }
    if has("AMER_STREAM_BUDGET") && low_mem {
        overall(
            if vram <= 6 { "1536" } else { "2048" },
            &mut out.options,
            "AMER_STREAM_BUDGET",
        );
    }
    // VIctory low-memory knobs.
    if has("--set VICTORY_POOL_SMALL={value}") || has("VICTORY_POOL_SMALL") {
        let key = if has("--set VICTORY_POOL_SMALL={value}") {
            "--set VICTORY_POOL_SMALL={value}"
        } else {
            "VICTORY_POOL_SMALL"
        };
        let on = low_mem;
        overall(if on { "1" } else { "0" }, &mut out.options, key);
        if on {
            note("Memory tuning", "Low-memory preset");
        }
    }
    if low_mem {
        for key in [
            "--set VICTORY_BLOCK_ROOM_MB={value}",
            "VICTORY_BLOCK_ROOM_MB",
        ] {
            if has(key) {
                overall(if vram <= 6 { "192" } else { "256" }, &mut out.options, key);
            }
        }
    }
    for key in ["--set VICTORY_TRIM={value}", "VICTORY_TRIM"] {
        if has(key) {
            overall(if low_mem { "1" } else { "0" }, &mut out.options, key);
        }
    }
    if low_mem {
        for key in ["--set VICTORY_TRIM_MB={value}", "VICTORY_TRIM_MB"] {
            if has(key) {
                overall("1200", &mut out.options, key);
            }
        }
    }
    for key in [
        "--set VICTORY_PIPELINE_WAIT_MS={value}",
        "VICTORY_PIPELINE_WAIT_MS",
    ] {
        if has(key) {
            overall(if low_mem { "25" } else { "8" }, &mut out.options, key);
        }
    }
    if low_mem {
        for key in [
            "--set VICTORY_PIPELINE_LOWEST={value}",
            "VICTORY_PIPELINE_LOWEST",
        ] {
            if has(key) {
                overall("0", &mut out.options, key);
            }
        }
    }
    for key in ["--set VICTORY_SLOT_EVICT={value}", "VICTORY_SLOT_EVICT"] {
        if has(key) {
            overall("0", &mut out.options, key);
        }
    }
    for key in [
        "--set VICTORY_PREFETCH_COLD={value}",
        "VICTORY_PREFETCH_COLD",
    ] {
        if has(key) {
            overall("0", &mut out.options, key);
        }
    }
    for key in [
        "--set VICTORY_LEVELS_ON_DEMAND={value}",
        "VICTORY_LEVELS_ON_DEMAND",
    ] {
        if has(key) {
            overall(if low_mem { "auto" } else { "0" }, &mut out.options, key);
        }
    }
    if has("VICTORY_MNK") {
        flag_on(&mut out.options, "VICTORY_MNK", true);
    }
    if has("VICTORY_KEEP_AWAKE") {
        flag_on(&mut out.options, "VICTORY_KEEP_AWAKE", true);
    }
    // Larpcity / CNF and LARP defaults worth keeping on.
    for key in [
        "LARP_FG_HUDLESS",
        "LARP_FG_PACE_MADE",
        "LARP_FAST_HEAP_TABLES",
        "LARP_OPT_COPY_BATCH",
        "LARP_OPT_VIEW_MIRROR",
        "LARP_OPT_LIST_REUSE",
        "LARP_OPT_RELEASE_HELD",
        "LARP_STREAMLINE_VERIFY",
        "LARP_REFLEX_SLEEP",
    ] {
        if has(key) {
            flag_on(&mut out.options, key, true);
        }
    }
    let _ = &mut note;
    let _ = flag_of;
    // The suggestions above use the common names; drop those this port does not know.
    for flag in &recipe.flags {
        let value_key = format!("{}:value", flag.key.trim());
        if let (Some(own), Some(value)) = (own_choices(flag), out.options.get(&value_key))
            && !own.iter().any(|choice| choice.value == *value)
        {
            out.options.remove(&value_key);
            out.options.remove(flag.key.trim());
        }
    }
    out
}

/// Translate display strings only. Recipe keys, values and matching logic use the originals.
pub fn display_label(text: &str) -> &str {
    match text {
        "1 level down" | "One level down" => "降低一级",
        "16 probes" => "16 个探针",
        "16x anisotropic filtering" => "16× 各向异性过滤",
        "2 buffers" => "双缓冲",
        "2 levels down" | "Two levels down" => "降低两级",
        "3 buffers" => "三重缓冲",
        "32 probes" => "32 个探针",
        "4 buffers" => "4 个缓冲区",
        "4 workers" => "4 个工作线程",
        "5 workers" => "5 个工作线程",
        "6 buffers" => "6 个缓冲区",
        "6 workers" => "6 个工作线程",
        "60 fps cap" => "帧率上限 60 fps",
        "8 GB optimizer" => "8 GB 优化",
        "8 GB or off VRAM optimizer (leave off for 6 GB)" => "8 GB 显存优化（6 GB 请关闭）",
        "8 buffers" => "8 个缓冲区",
        "8 probes" => "8 个探针",
        "8 workers" => "8 个工作线程",
        "A frame's wait for a shader (ms)" => "每帧等待着色器的时间（毫秒）",
        "AIM Vignette" | "Aiming vignette" => "瞄准暗角",
        "AMD FSR upscaler" => "AMD FSR 超分辨率",
        "AMD crash fix" => "AMD 崩溃修复",
        "AMD glass prepass" => "AMD 玻璃预渲染",
        "Aim and speed vignette" => "瞄准和高速移动时的暗角",
        "Aim-down-sights sensitivity" => "开镜瞄准灵敏度",
        "Alias targets" => "别名目标",
        "All" | "Everything" => "全部",
        "All cores" => "全部核心",
        "All movies" => "所有视频",
        "Allow modded builds" => "允许修改过的版本",
        "Allow no ray tracing" => "允许关闭光线追踪",
        "Allow tearing" => "允许画面撕裂",
        "Always" => "始终",
        "Amber" => "琥珀色",
        "Ambient alpha" => "环境光透明度",
        "Ambient estimate" => "环境光估算",
        "Anisotropic filtering" => "各向异性过滤",
        "Answer zero" | "Return zero" => "返回零",
        "As the game asks" => "按游戏要求",
        "Async compute" => "异步计算",
        "Audio DSP gain" => "音频 DSP 增益",
        "Audio Priority" => "音频优先级",
        "Audio convolution" => "音频卷积",
        "Audio reverb" => "音频混响",
        "Auto" | "Automatic" => "自动",
        "BVH Miss" => "BVH 未命中",
        "Background idle sweeps" => "后台空闲扫描",
        "Background work on small cores" => "小核处理后台任务",
        "Balanced" => "均衡",
        "Balanced (0.58)" => "均衡（0.58）",
        "Base" => "基础",
        "Batch GPU copies" => "批量执行 GPU 复制",
        "Batch engine waits" => "引擎批量等待",
        "Batch mixed waits" => "混合批量等待",
        "Batch shader data copies" => "批量复制着色器数据",
        "Batch waits" => "批量等待",
        "Before Fine" => "Before Fine 模式",
        "Black bars in cutscenes" => "过场动画黑边",
        "Blue" => "蓝色",
        "Blur with frame generation" => "帧生成时的模糊效果",
        "Boost" => "增强",
        "Borderless" => "无边框",
        "Borderless fullscreen" => "无边框全屏",
        "Both" => "两者",
        "Bottom centre" => "底部居中",
        "Bottom left" => "左下角",
        "Bottom right" => "右下角",
        "Breakable glass on AMD" => "AMD 可破碎玻璃",
        "Built in, any card" => "内置，适用于所有显卡",
        "Button prompts" => "按键提示",
        "Button prompts follow the controller" => "按键提示跟随手柄",
        "CPU binary variant" => "CPU 程序版本",
        "CPU placement" => "CPU 核心分配",
        "CPU-visible VRAM" => "CPU 可访问的显存",
        "CPU-visible VRAM (NVIDIA)" => "CPU 可访问的显存（NVIDIA）",
        "Cache folder" => "缓存文件夹",
        "Camera turn speed" => "视角转动速度",
        "Cap" | "Frame rate cap" | "Frame-rate cap" => "帧率上限",
        "Capture the mouse" => "捕获鼠标",
        "Car glass on Radeon" => "Radeon 车辆玻璃",
        "Card awake" => "保持显卡唤醒",
        "Card memory limit (MB)" => "显存上限（MB）",
        "Card memory window (MB)" => "显存窗口（MB）",
        "Card steps" => "显卡步数",
        "Centred" => "居中",
        "Cinematic" => "电影风格",
        "Classic" => "经典",
        "Clean up picture views" => "清理画面视图",
        "Clear copied shader data" => "清除已复制的着色器数据",
        "Colour filter correction" => "色彩滤镜校正",
        "Compile threads at high priority" => "高优先级编译线程",
        "Compiler worker stack (MB)" => "编译线程栈大小（MB）",
        "Composed borderless" => "合成式无边框窗口",
        "Console model" => "主机型号",
        "Console profile" => "主机配置",
        "Controller" => "手柄",
        "Controller icons" => "手柄图标",
        "Copy block size (MB)" => "复制块大小（MB）",
        "Crisp" => "清晰",
        "Cross-queue join" => "跨队列合并",
        "Crowd Density" | "Crowd density" => "人群密度",
        "Crowds" => "人群",
        "Custom" => "自定义",
        "Custom, set in F10" => "自定义，在 F10 菜单中设置",
        "Cyan" => "青色",
        "D3D12 debug layer" => "D3D12 调试层",
        "DLSS 5 (experimental)" => "DLSS 5（实验性）",
        "DLSS 5 faces" => "DLSS 5 人脸",
        "DLSS 5 finds faces" => "DLSS 5 人脸检测",
        "DLSS 5 fine detail" => "DLSS 5 精细细节",
        "DLSS 5 light and contrast" => "DLSS 5 光照与对比度",
        "DLSS 5 model" => "DLSS 5 模型",
        "DLSS 5 overall change" => "DLSS 5 整体变化",
        "DLSS 5 passes" => "DLSS 5 处理次数",
        "DLSS 5 size" => "DLSS 5 尺寸",
        "DLSS 5 strength" => "DLSS 5 强度",
        "DLSS 5 style" => "DLSS 5 风格",
        "DLSS Full" => "DLSS 完整版",
        "DLSS INT8 accelerator" => "DLSS INT8 加速器",
        "DLSS INT8 folder" => "DLSS INT8 文件夹",
        "DLSS Keep SR" => "保留 DLSS 超分辨率",
        "DLSS Lite" => "DLSS 轻量版",
        "DLSS Ray Reconstruction" => "DLSS 光线重建",
        "DLSS folder" => "DLSS 文件夹",
        "DLSS frame generation" => "DLSS 帧生成",
        "DLSS mode" => "DLSS 模式",
        "DLSS model" => "DLSS 模型",
        "DLSS preset" => "DLSS 预设",
        "DLSS reactive mask" => "DLSS 响应遮罩",
        "DLSS remake settle (ms)" => "DLSS 重建稳定时间（毫秒）",
        "DLSS upscaling" => "DLSS 超分辨率",
        "DLSS-G without camera" => "无相机数据时启用 DLSS-G",
        "Dark" => "深色",
        "Dark Edges" => "边缘变暗",
        "Dark screen edges" => "屏幕边缘变暗",
        "Dark title bar" => "深色标题栏",
        "Data folder" => "数据文件夹",
        "Default" => "默认",
        "Defaults" => "默认设置",
        "Depth OF Field" | "Depth of field" => "景深",
        "Descriptor journal" => "描述符日志",
        "Detach IME from game window" => "游戏窗口禁用输入法",
        "Deutsch" => "德语",
        "Device-removed data" => "设备移除诊断数据",
        "Device-removed data (DRED)" => "设备移除诊断数据（DRED）",
        "Direct" => "直接控制",
        "Direct mouse camera" => "直接用鼠标控制视角",
        "Direct mouse sensitivity" => "鼠标直接控制灵敏度",
        "DirectStorage cache (GB)" => "DirectStorage 缓存（GB）",
        "DirectStorage staging" => "DirectStorage 暂存区",
        "DirectStorage staging (MB)" => "DirectStorage 暂存区（MB）",
        "DirectStorage workers" => "DirectStorage 工作线程数",
        "Disable tearing support" => "禁用画面撕裂支持",
        "Disable watchdog" => "禁用卡死监测",
        "Display mode" => "显示模式",
        "DittoSR folder" => "DittoSR 文件夹",
        "Do not load mods" => "不加载模组",
        "Dolby Vision" => "杜比视界",
        "Draw distance" => "绘制距离",
        "Draw distance scale" => "绘制距离比例",
        "Dstorage Priority" => "DirectStorage 优先级",
        "DualSense adaptive triggers" => "DualSense 自适应扳机",
        "DualSense haptics" => "DualSense 触觉反馈",
        "DualSense haptics gain (dB)" => "DualSense 触觉反馈增益（dB）",
        "DualSense lightbar" => "DualSense 灯条",
        "DualSense touchpad" => "DualSense 触摸板",
        "DualSense trigger rumble" => "DualSense 扳机振动",
        "Dynamic page residency" => "动态页面驻留",
        "Dynamic wait" => "动态等待",
        "Early pixel check (RDNA 3)" => "提前检查像素（RDNA 3）",
        "Editions you own" => "已拥有的版本",
        "Element buffer views" => "按元素访问缓冲区视图",
        "Engine" => "引擎",
        "English" => "英语",
        "Español" => "西班牙语",
        "Essential" => "必需项",
        "Even frame pacing" => "均匀帧间隔",
        "Even gaps below the cap" => "低于帧率上限时保持均匀间隔",
        "Exact borderless" => "精确无边框模式",
        "Exact mesh counts" => "精确网格计数",
        "Experimental ray tracing" => "实验性光线追踪",
        "Exposure" => "曝光",
        "Extra gamepads" => "额外手柄",
        "Extra streaming memory" => "额外流式加载内存",
        "F10 menu size" => "F10 菜单大小",
        "FG Camera" | "Frame generation camera" => "帧生成相机",
        "FP16 rounding modes" => "FP16 舍入模式",
        "FSR 4 Light" => "FSR 4 轻量版",
        "FSR 4 upscaling" => "FSR 4 超分辨率",
        "FSR folder" => "FSR 文件夹",
        "FSR frame generation" => "FSR 帧生成",
        "FSR frame-generation version" => "FSR 帧生成版本",
        "FSR quality" => "FSR 质量",
        "FSR sharpening" => "FSR 锐化",
        "FSR sharpening filter" => "FSR 锐化滤镜",
        "FSR upscaling" => "FSR 超分辨率",
        "FSR version" => "FSR 版本",
        "Face shapes first use" => "首次使用面部形态",
        "Face shapes wait (ms)" => "面部形态等待时间（毫秒）",
        "Fast cores" => "高性能核心",
        "Fast float operations" => "快速浮点运算",
        "Fast heap tables" => "快速堆表",
        "Faster shader inputs" => "加快着色器输入",
        "Faster texture catch-up" => "加快纹理加载",
        "FidelityFX folder" => "FidelityFX 文件夹",
        "Film grain" => "胶片颗粒",
        "First cores" => "前几个核心",
        "First-person view" => "第一人称视角",
        "Fit to aspect" => "保持宽高比",
        "Fix distant window lights" => "修复远处窗户灯光",
        "Flight mouse" => "飞行时使用鼠标",
        "Follow the screen" => "跟随屏幕",
        "Frame Warp edge (pixels)" => "Frame Warp 边缘（像素）",
        "Frame Warp hint for DLSS frames" => "DLSS 帧生成的 Frame Warp 提示",
        "Frame Warp input delay (ms)" => "Frame Warp 输入延迟（毫秒）",
        "Frame Warp orbit" => "Frame Warp 环绕",
        "Frame Warp reach (degrees)" => "Frame Warp 转动范围（度）",
        "Frame Warp stick pitch" => "Frame Warp 摇杆俯仰",
        "Frame Warp with DLSS frames" => "DLSS 帧生成时使用 Frame Warp",
        "Frame generation" => "帧生成",
        "Frame generation backend" => "帧生成后端",
        "Frame generation midpoint pacing" => "帧生成中点同步",
        "Frame generation pacing fix" => "帧生成间隔修复",
        "Frame generation type" => "帧生成类型",
        "Frame generation without HUD" => "排除 HUD 的帧生成",
        "Frame generator" => "帧生成器",
        "Frame interval (ms)" => "帧间隔（毫秒）",
        "Frame pacing" => "帧间隔控制",
        "Frame pacing fix" => "帧间隔修复",
        "Frame queue limit" => "帧队列上限",
        "Frame rate" => "帧率",
        "Frame wait spin (us)" => "帧等待自旋时间（微秒）",
        "Frame-generation VRAM reserve" => "帧生成预留显存",
        "Frame-rate counter" => "帧率计数器",
        "Frame-rate counter scale" => "帧率计数器缩放",
        "Frames in flight" => "处理中的帧数",
        "Français" => "法语",
        "Free RAM line for the trim (MB)" => "内存回收阈值（MB）",
        "Free RAM to keep (MB)" => "保留可用内存（MB）",
        "Free cores" => "空闲核心",
        "Free empty memory" => "释放空闲内存",
        "Free for the mouse only" => "仅释放鼠标",
        "Free right click in vehicles" => "释放载具中的鼠标右键",
        "Full" => "完整",
        "Full size (DLAA)" => "原生分辨率（DLAA）",
        "Full-detail reflections" => "全细节反射",
        "Full-size reflections" => "全尺寸反射",
        "Fullscreen" => "全屏",
        "Fullscreen size" => "全屏尺寸",
        "GPU BVH builder" => "GPU BVH 构建器",
        "GPU runtime" => "显卡运行库",
        "Game controlled" => "由游戏控制",
        "Game default (TAAU)" => "游戏默认（TAAU）",
        "Game display" => "游戏显示器",
        "Game language" => "游戏语言",
        "Game's own" | "The game's own" => "游戏自带",
        "Game's own limit" => "游戏自带的限制",
        "Get the mouse back" => "重新捕获鼠标",
        "Graphics adapter" => "显示适配器",
        "Graphics card" => "显卡",
        "Graphics crash details" => "图形崩溃详情",
        "Green" => "绿色",
        "Guard against bad draws" => "异常绘制防护",
        "Guard batch" => "批量保护",
        "Guard hot memory" => "保护热内存",
        "Guard locks" => "保护锁",
        "HDR brightness refresh" => "刷新 HDR 亮度",
        "HDR menu brightness" => "HDR 菜单亮度",
        "HDR paper white" => "HDR 纸白亮度",
        "HDR paper white (nits)" => "HDR 纸白亮度（尼特）",
        "HDR peak brightness" => "HDR 峰值亮度",
        "HDR peak brightness (nits)" => "HDR 峰值亮度（尼特）",
        "HDR refresh at start" => "启动时刷新 HDR",
        "HDR10 output" => "HDR10 输出",
        "Hair in sun shadows" => "阳光下的毛发阴影",
        "Hair tile shadows" => "毛发分块阴影",
        "Hand unused memory back" => "释放未使用的内存",
        "Hardware profile" => "硬件配置",
        "Hardware ray tracing" => "硬件光线追踪",
        "Heat Haze" | "Heat haze" => "热浪扭曲",
        "Hide shader progress" => "隐藏着色器进度",
        "Hide the pointer with a controller" => "使用手柄时隐藏光标",
        "High" => "高",
        "High priority" => "高优先级",
        "High-end PC" => "高端电脑",
        "Hold Dolby Vision" => "保持杜比视界",
        "Host wave" => "主机波次",
        "Hot memory guard (ms)" => "热内存保护（毫秒）",
        "Idle GPU copies (ms)" => "GPU 空闲复制时间（毫秒）",
        "In three groups" => "分为三组",
        "Indirect batch" => "间接批处理",
        "Indirect window" => "间接窗口",
        "Individual uploads" => "单独上传",
        "Input mode" => "输入模式",
        "Intel XeSS frame generation" => "Intel XeSS 帧生成",
        "Intel XeSS upscaling" => "Intel XeSS 超分辨率",
        "Interface language" => "界面语言",
        "Invert map drag" => "反转地图拖动方向",
        "Invert map wheel" => "反转地图滚轮方向",
        "Invert vertical look" => "反转垂直视角",
        "Invert wheel scrolling" => "反转滚轮方向",
        "Join Fewer" => "减少合并",
        "Join changes in a row" => "合并连续更改",
        "Join copies" => "合并复制",
        "Join fast mouse reports" => "合并高频鼠标报告",
        "Join parts" => "合并分块",
        "Joined staging copies" => "合并暂存复制",
        "Keep DLSS loaded" => "保持 DLSS 加载",
        "Keep DLSS upscaling loaded" => "保持 DLSS 超分辨率加载",
        "Keep Shown" => "保留已显示内容",
        "Keep Windows awake" => "使 Windows 保持唤醒",
        "Keep drawn pipelines" => "保留已绘制的管线",
        "Keep full texture copies" => "保留完整纹理副本",
        "Keep lasting pipelines" => "保留持久管线",
        "Keep old shaders" => "保留旧着色器",
        "Keep warmed graphics pipelines" => "保留已预热的图形管线",
        "Keep world-load pipelines" => "保留世界加载管线",
        "Key bindings file" => "按键绑定文件",
        "Keyboard" => "键盘",
        "Keyboard and mouse" => "键盘和鼠标",
        "Keyboard driving" => "键盘驾驶",
        "Keyboard icons in prompts" => "按键提示显示键盘图标",
        "Keyboard keys" => "键盘按键",
        "Keyboard layout" => "键盘布局",
        "Landing threads" => "落地线程数",
        "Large streaming pool" => "大型流式加载池",
        "Lazy host command lists" => "延迟创建主机命令列表",
        "Leave it alone" => "保持原样",
        "Leave it to Windows" | "Let Windows decide" => "由 Windows 决定",
        "Left mouse melee" => "鼠标左键近战",
        "Legacy GTX 10xx" => "旧版 GTX 10 系列",
        "Legacy runtime" => "旧版运行库",
        "Lens flares" => "镜头光晕",
        "Less clean-up" => "减少降噪",
        "Letterbox bars" => "上下黑边",
        "Light" => "浅色",
        "Light follows vibration" => "灯光随振动变化",
        "Like a stick" | "Stick emulation" => "模拟摇杆",
        "Linux shader loop fix" => "Linux 着色器循环修复",
        "Linux: frame-rate cap" => "Linux 帧率上限",
        "Linux: resolution" => "Linux 分辨率",
        "Linux: saves folder (Windows path)" => "Linux 存档文件夹（Windows 路径）",
        "Lists in flight" => "处理中的列表数",
        "Local GPU memory" => "本地显存",
        "Log DLSS/NGX messages" => "记录 DLSS/NGX 消息",
        "Log Frame Warp" => "记录 Frame Warp 日志",
        "Log Ray Reconstruction" => "记录光线重建日志",
        "Log busy threads" => "记录繁忙线程",
        "Log detail" => "日志详细程度",
        "Log file" => "日志文件",
        "Log slow frames (ms)" => "慢帧记录阈值（毫秒）",
        "Log texture updates" => "记录纹理更新",
        "Look beside the mod first" => "优先在模组目录查找",
        "Low" => "低",
        "Low-end" => "低配",
        "Low-memory preset" => "低内存预设",
        "Lower detail when memory is full" => "内存占满时降低细节",
        "MAP Held" => "保留映射",
        "MFG Unlocker file" => "MFG Unlocker 文件",
        "MNK" => "键鼠输入",
        "Magenta" => "品红色",
        "Main screen" => "主屏幕",
        "Map drag sensitivity" => "地图拖动灵敏度",
        "Map only" => "仅地图",
        "Map threads" => "映射线程数",
        "Mapped memory window (MB)" => "映射内存窗口（MB）",
        "Max" => "最高",
        "Maximum" => "最大",
        "Maximum timer step (ms)" => "最大计时步长（毫秒）",
        "Medium" => "中等",
        "Memory priority on Linux" => "Linux 内存优先级",
        "Memory tuning" => "内存优化",
        "Menu language" => "菜单语言",
        "Merge barriers" => "合并屏障",
        "Mini" => "迷你",
        "Mip drop" => "Mip 级别降幅",
        "Missing system calls" => "缺失的系统调用",
        "Mixed input" => "混合输入",
        "Mod host file name" => "模组宿主文件名",
        "Mod loader file" => "模组加载器文件",
        "Mods folder" => "模组文件夹",
        "Mods to load" => "要加载的模组",
        "Monitor native" => "显示器原生分辨率",
        "More DLSS frames on RTX 40" => "在 RTX 40 系列上启用更多 DLSS 帧",
        "More about slow frames" => "慢帧详细信息",
        "Motion blur" => "动态模糊",
        "Mouse + keyboard" | "Mouse and keyboard" => "鼠标和键盘",
        "Mouse and keyboard off" => "禁用鼠标和键盘",
        "Mouse on the world map" => "在世界地图上使用鼠标",
        "Mouse sensitivity" => "鼠标灵敏度",
        "Multi frame generation" => "多帧生成",
        "NVIDIA's choice" => "由 NVIDIA 选择",
        "Native" => "原生",
        "Native (experimental)" => "原生（实验性）",
        "Native / DLAA" => "原生 / DLAA",
        "Native 1440p" => "原生 1440p",
        "Native ultrawide" => "原生超宽屏",
        "Natural" => "自然",
        "Never" => "从不",
        "New speed options" => "新版性能选项",
        "No background shader rebuilds" => "禁用后台着色器重建",
        "No background work" => "禁用后台任务",
        "No black bars" => "去除黑边",
        "No cap" | "Uncapped" => "不限帧率",
        "No clean-up" => "不降噪",
        "No sparse buffers (Proton)" => "禁用稀疏缓冲区（Proton）",
        "No sparse buffers (Wine)" => "禁用稀疏缓冲区（Wine）",
        "No-RT (GTX 16xx)" => "禁用光追（GTX 16 系列）",
        "No-RT / Legacy GPU runtime (GTX 16xx / 10xx)" => {
            "无光追或旧版 GPU 运行库（GTX 16 / 10 系列）"
        }
        "No-RT runtime" => "无光追运行库",
        "None" => "无",
        "Normal" => "正常",
        "Normal priority" => "普通优先级",
        "Normal, no power saving" => "正常，不省电",
        "Off" => "关闭",
        "Off (not NVIDIA)" => "关闭（非 NVIDIA 显卡）",
        "Older input relay" => "旧版输入中继",
        "On" => "开启",
        "On + boost" => "开启并增强",
        "One-shot intros" => "一次性开场动画",
        "Only at the start" => "仅在启动时",
        "Optimizer off" => "关闭优化",
        "Optimizer off (12 GB+)" => "关闭优化（12 GB 及以上）",
        "Output" => "输出",
        "Output resolution" => "输出分辨率",
        "Output size" => "输出尺寸",
        "Overlay opacity" => "浮层不透明度",
        "Own layer" => "独立图层",
        "PS5 haptics (experimental)" => "PS5 触觉反馈（实验性）",
        "Pack ray tracing data" => "打包光线追踪数据",
        "Page section (MB)" => "分页区大小（MB）",
        "Pages Fine" => "细粒度分页",
        "Panel color" => "面板颜色",
        "Panel corner" => "面板位置",
        "Panel opacity" => "面板不透明度",
        "Panel scale" => "面板缩放",
        "Panel small details" => "面板详细信息",
        "Parallel refresh sifting" => "并行筛选刷新项",
        "Pass hot wakeups" => "传递高频唤醒信号",
        "Pause it in menus" => "在菜单中暂停",
        "Performance" => "性能",
        "Performance (0.5)" => "性能（0.5）",
        "Performance overlay" => "性能监视浮层",
        "Performance overlay background" => "性能监视浮层背景",
        "Performance overlay key" => "性能监视浮层快捷键",
        "Performance overlay position" => "性能监视浮层位置",
        "Performance overlay size" => "性能监视浮层大小",
        "Pipeline blobs on disk" => "将管线数据保存到磁盘",
        "Pipeline cache folder" => "管线缓存文件夹",
        "Pipeline preload" => "管线预加载",
        "Pipeline preload run" => "运行管线预加载",
        "Pipeline wait (ms)" => "管线等待时间（毫秒）",
        "Pipeline wait budget" => "管线等待时限",
        "Plain shaders" => "简单着色器",
        "PlayStation controllers" => "PlayStation 手柄",
        "PlayStation controllers through SDL" => "通过 SDL 连接 PlayStation 手柄",
        "PlayStation effects" => "PlayStation 手柄效果",
        "PlayStation pads beside XInput" => "允许 PlayStation 手柄和 XInput 共存",
        "PlayStation touchpad" => "PlayStation 触摸板",
        "Player light" => "玩家指示灯",
        "Polski" => "波兰语",
        "Português (BR)" | "Português (Brasil)" => "葡萄牙语（巴西）",
        "Prefetch swapped-out memory" => "预取换出的内存",
        "Preload flush wait" => "预加载刷新等待",
        "Preload threads" => "预加载线程数",
        "Prepare shaders first" => "先准备着色器",
        "Prepare shaders while playing" => "游戏时准备着色器",
        "Prepare the fallback upscaler" => "准备备用超分辨率技术",
        "Preset" => "预设",
        "Previously used" => "优先加载用过的着色器",
        "Problems only" => "仅记录问题",
        "Profile" => "配置",
        "Projection" => "投影",
        "Quality" => "质量",
        "Quality (0.6667)" => "质量（0.6667）",
        "RT" | "Ray tracing" => "光线追踪",
        "RT Ultra" => "极高光追",
        "Radar placement" => "雷达位置",
        "Radar size" => "雷达大小",
        "Radeon crash fix (Linux)" => "Radeon 崩溃修复（Linux）",
        "Radial panels on wheel" => "滚轮切换环形面板",
        "Rain fix" => "降雨修复",
        "Rain in thunderstorms" => "雷暴天气降雨",
        "Raw" => "原始",
        "Raw reflections" => "原始反射",
        "Ray Reconstruction" => "光线重建",
        "Ray Reconstruction hold" => "保持光线重建",
        "Ray Reconstruction model" => "光线重建模型",
        "Ray Reconstruction order" => "光线重建顺序",
        "Ray Reconstruction preset" => "光线重建预设",
        "Ray Reconstruction quality" => "光线重建质量",
        "Ray Reconstruction reflections" => "光线重建反射",
        "Ray Reconstruction shadows" => "光线重建阴影",
        "Ray tracing clean-up" => "光线追踪降噪",
        "Ray tracing off" => "关闭光线追踪",
        "Ray-tracing probes" => "光线追踪探针",
        "Recording async compute" => "异步计算命令录制",
        "Recording threads" => "命令录制线程数",
        "Red" => "红色",
        "Reflection motion for DLSS" => "DLSS 反射运动",
        "Reflex limit through Streamline" => "通过 Streamline 限制 Reflex",
        "Reflex minimum queue" => "Reflex 最小队列",
        "Reflex pre-tick sleep" => "Reflex 帧前休眠",
        "Reflex wait through Streamline" => "通过 Streamline 控制 Reflex 等待",
        "Reflex waiting" => "Reflex 等待",
        "Reflex with XeSS frames" => "XeSS 帧生成时使用 Reflex",
        "Refresh rate" => "刷新率",
        "Rehash runs" => "重新计算哈希的次数",
        "Relay Each" => "逐项中继",
        "Relay copies" => "中继复制",
        "Relay mode" => "中继模式",
        "Release held resources early" => "提前释放占用的资源",
        "Remember the window" => "记住窗口设置",
        "Render scale" => "渲染比例",
        "Rendering threads" => "渲染线程数",
        "Repair motion" => "修复运动效果",
        "Replacement shaders folder" => "自定义着色器文件夹",
        "Resolution" => "分辨率",
        "Resolution override" => "覆盖分辨率",
        "Rest the sound decoder" => "暂停音频解码器",
        "Reuse command lists" => "复用命令列表",
        "Reuse shader results (Radeon)" => "复用着色器结果（Radeon）",
        "Room before the world loads" => "加载世界前的可用空间",
        "Room counted in texture blocks (MB)" => "纹理块空间（MB）",
        "Ryzen core groups" => "Ryzen 核心组",
        "SDL folder" => "SDL 文件夹",
        "Safe memory moves on Linux" => "Linux 安全内存移动",
        "Safe mode" => "安全模式",
        "Safe mode: land echo" => "安全模式：land echo",
        "Safe mode: under-wide" => "安全模式：under-wide",
        "Save copies (minutes)" => "存档备份间隔（分钟）",
        "Save in the background" => "后台保存",
        "Scale 0.50" => "缩放 0.50",
        "Scale 0.58" => "缩放 0.58",
        "Scale 0.667" => "缩放 0.667",
        "Screen 1" => "屏幕 1",
        "Screen 2" => "屏幕 2",
        "Screen edges" => "屏幕边缘",
        "Script crash guard" => "脚本崩溃防护",
        "Script hooks" => "脚本钩子",
        "Scrub HDR flashes" => "消除 HDR 闪烁",
        "Separate compute queue" => "独立计算队列",
        "Series S (lighter)" => "Series S（轻量）",
        "Series S (safer on 8–12 GB)" => "Series S（适合 8–12 GB）",
        "Series S build" => "Series S 版本",
        "Series S profile" => "Series S 配置",
        "Series S profile (8-12 GB cards)" => "Series S 配置（8–12 GB 显卡）",
        "Series S profile (8-12 GB)" => "Series S 配置（8–12 GB）",
        "Series X (full)" => "Series X（完整）",
        "Series X profile" => "Series X 配置",
        "Series X profile (16 GB+)" => "Series X 配置（16 GB 及以上）",
        "Shader compiler threads" => "着色器编译线程数",
        "Shader precompile" => "着色器预编译",
        "Shader precompile before play" => "游戏开始前预编译着色器",
        "Shader progress text" => "着色器进度文字",
        "Shader threads while playing" => "游戏时的着色器线程数",
        "Shared picture memory" => "共享画面内存",
        "Sharp" => "锐利",
        "Sharpener" => "锐化器",
        "Sharpening" => "锐化",
        "Sharpening filter" => "锐化滤镜",
        "Sharper ray-traced reflections" => "清晰光追反射",
        "Show after upload" => "上传后显示",
        "Silence startup advisor" => "关闭启动建议",
        "Simple" => "简单",
        "Skip Bink movies" => "跳过 Bink 视频",
        "Skip bundled Agility SDK" | "Skip the bundled Agility SDK" => "跳过自带的 Agility SDK",
        "Skip needless waits" => "跳过不必要的等待",
        "Skip redundant views" => "跳过重复视图",
        "Skip shader hashes" => "跳过着色器哈希检查",
        "Skip the intro" | "Skip the intro movie" => "跳过开场动画",
        "Slot eviction scan" => "槽位淘汰扫描",
        "Small" => "小",
        "Small buffer pool" => "小型缓冲池",
        "Small texture blocks" => "小型纹理块",
        "Smart" => "智能",
        "Smooth" => "平滑",
        "Smooth frame pacing" => "平滑帧间隔",
        "Smooth lamp shadows" => "平滑灯光阴影",
        "Smooth shader compiles" => "平滑着色器编译",
        "Smooth steering" => "平滑转向",
        "Soft" => "柔和",
        "Soft page views" => "软页面视图",
        "Sound buffer (ms)" => "音频缓冲（毫秒）",
        "Sound goes first" => "音频优先",
        "Sound on which cores" => "音频处理核心",
        "Sparse textures" => "稀疏纹理",
        "Specular estimate" => "镜面反射估算",
        "Speed vignette" => "高速移动暗角",
        "Split frame wait" => "分段帧等待",
        "Spread" => "分散调度",
        "Spread out" => "分散",
        "Spread the work" => "分散工作负载",
        "Stacks on watchdog kill" => "看门狗终止进程时记录调用栈",
        "Staging RAM reserve (MB)" => "预留暂存内存（MB）",
        "Staging linger (MB)" => "暂存数据保留量（MB）",
        "Standard" => "标准",
        "Start without mods" => "禁用模组启动",
        "Startup warm-up" => "启动时预热",
        "Static" => "固定",
        "Static BVH only" => "仅静态 BVH",
        "Static VRAM pools" => "静态显存池",
        "Statistics on screen" => "屏幕统计信息",
        "Steady" => "稳定",
        "Steady water ripples" => "稳定水面波纹",
        "Stick drag range" => "摇杆拖动范围",
        "Stop" => "停止",
        "Stop safely" => "安全停止",
        "Stores beside guard" => "保护区旁的写入",
        "Stream budget (MB)" => "流式加载预算（MB）",
        "Streaming heap (MB)" => "流式加载堆（MB）",
        "Streamline back buffers" => "Streamline 后缓冲区",
        "Streamline folder" => "Streamline 文件夹",
        "Streamline interface" => "Streamline 接口",
        "Streamline log folder" => "Streamline 日志文件夹",
        "Streamline present queue" => "Streamline 呈现队列",
        "Stretch" => "拉伸",
        "Stretch to window" => "拉伸至窗口大小",
        "Strict safe mode" => "严格安全模式",
        "Strong" => "强",
        "Strongest" => "最强",
        "Subrender workers" => "子渲染工作线程数",
        "Sun" => "太阳",
        "Sun and lamps" => "太阳和灯光",
        "Super ultrawide" => "超宽屏 5K",
        "Swap-chain back buffers" => "交换链后缓冲区",
        "Tabled Bits" => "位表",
        "Texture budget (MB)" => "纹理预算（MB）",
        "Texture detail" => "纹理细节",
        "Texture filtering" => "纹理过滤",
        "Texture inflate cache (MB)" => "纹理解压缓存（MB）",
        "Texture level offset" => "纹理级别偏移",
        "Texture levels on demand" => "按需加载纹理级别",
        "Texture pass time (ms)" => "纹理处理时间（毫秒）",
        "Texture queue boost" => "提高纹理队列优先级",
        "Texture retention cache (MB)" => "纹理保留缓存（MB）",
        "Texture sharpness" => "纹理锐度",
        "Texture size cap" => "纹理尺寸上限",
        "Texture uploads do not wait" => "纹理上传免等待",
        "Textures at driving speed" => "驾驶时的纹理加载",
        "Textures kept resident" => "纹理常驻",
        "The game camera" => "游戏相机",
        "Thin submission" => "精简提交",
        "Three tiers" => "三级分配",
        "Tidy render sizes" => "规整渲染尺寸",
        "Title VRAM budget (MB)" => "游戏显存预算（MB）",
        "Title placement" => "游戏默认分配",
        "Title priorities" => "游戏线程优先级",
        "Title screen fix" => "标题画面修复",
        "Title watchdog off" => "关闭游戏卡死监测",
        "Top centre" => "顶部居中",
        "Top left" => "左上角",
        "Top right" => "右上角",
        "Traffic" => "交通",
        "Traffic Density" | "Traffic density" => "交通密度",
        "Trainer shared page" => "修改器共享页面",
        "Translator priority" => "转译器优先级",
        "Tree distance" => "树木绘制距离",
        "Tree settings after loading" => "加载后的树木设置",
        "Trigger effects and lights" => "扳机效果和灯光",
        "Trigger strength" => "扳机强度",
        "Trim far textures" => "降低远处纹理精度",
        "Trim the driver's shader cache" => "清理驱动程序着色器缓存",
        "Two halves" => "两半",
        "Türkçe" => "土耳其语",
        "UI Mouse" => "界面鼠标",
        "Ultimate Edition" => "终极版",
        "Ultra Performance" | "Ultra performance" => "极致性能",
        "Ultra Quality" | "Ultra quality" => "极致质量",
        "Ultra indirect light" => "极高间接光照",
        "Ultra light detail" => "极高光照细节",
        "Ultrawide" => "超宽屏",
        "Ultrawide 1440p" => "超宽屏 1440p",
        "Ultrawide map layer" => "超宽屏地图图层",
        "Ultrawide mod DLL" => "超宽屏模组 DLL",
        "Unimplemented imports" => "未实现的导入函数",
        "Unpacked data cache (MB)" => "解压数据缓存（MB）",
        "Unpacking library" => "解压库",
        "Upload ahead" => "提前上传",
        "Upscaler" => "超分辨率技术",
        "Upscaler quality" => "超分辨率质量",
        "Upscaler scale" => "超分辨率缩放比例",
        "Urgent loading first" => "优先加载紧急资源",
        "Use bundled Agility SDK" => "使用自带的 Agility SDK",
        "Use nothing from Windows" => "禁用 Windows 组件",
        "Use the title's upscaler" => "使用游戏自带的超分辨率技术",
        "VRAM limit" | "Video memory limit" => "显存上限",
        "VRAM profile" => "显存配置",
        "VSync" => "垂直同步",
        "Validate shaders" => "校验着色器",
        "Variable rate shading" => "可变速率着色",
        "Vehicle camera auto-center" => "载具视角自动回正",
        "Verify Streamline signature" => "验证 Streamline 签名",
        "Vibration" => "振动",
        "Vice City Pack" => "罪恶都市扩展包",
        "View distance scale" => "视距比例",
        "Vignette" => "暗角",
        "Wait after loading" => "加载后等待",
        "Wait before mesh draws" => "绘制网格前等待",
        "Wait between compute steps" => "计算步骤之间等待",
        "Wait for shaders before play" => "等待着色器就绪后再启动",
        "Walk key" => "步行键",
        "Walk speed" => "步行速度",
        "Wall" => "硬阻力",
        "Watch shared memory" => "监控共享内存",
        "Water disturbance order" => "水面扰动顺序",
        "Wave32 on AMD" => "AMD Wave32",
        "Weak" => "弱",
        "Weather fix" | "Weather fixes" => "天气修复",
        "Weather mode" => "天气模式",
        "White" => "白色",
        "Who handles keys and mouse" => "键鼠输入处理方式",
        "Wide backing" => "宽后备区",
        "Window shape" => "窗口宽高比",
        "Windowed" => "窗口化",
        "Windows file cache" => "Windows 文件缓存",
        "Windows memory bar (MB)" => "Windows 内存阈值（MB）",
        "Worker stack size" => "工作线程栈大小",
        "Xbox button light" => "Xbox 按钮灯",
        "Xbox console profile" => "Xbox 主机配置",
        "XeSS FG" => "XeSS 帧生成",
        "XeSS folder" => "XeSS 文件夹",
        "XeSS host upscaling" => "XeSS 主机端超分辨率",
        "XeSS log level" => "XeSS 日志级别",
        "XeSS motion-vector scale" => "XeSS 运动矢量比例",
        "Yellow" => "黄色",
        "Z-ROX trainer page" => "Z-ROX 修改器页面",
        "Zoom with the mouse wheel" => "使用鼠标滚轮缩放",
        "bindings.ini file" => "bindings.ini 文件",
        "controls.ini file" => "controls.ini 文件",
        "Русский" => "俄语",
        "繁體中文" => "繁体中文",
        _ => text,
    }
}

/// Keep custom recipe help intact unless it matches a known description.
pub fn display_description(text: &str) -> &str {
    match text {
        "0 keeps no compiled pipelines on disk (pipelines\\blobs-*) and loads none from there: every pipeline is compiled anew each run, while the lists of earlier runs' pipelines are kept. A workaround for corruption from cached..." => {
            "设为 0 时不在磁盘保存或读取编译后的管线（pipelines\\blobs-*）。每次启动都会重新编译管线，保留此前的管线列表。可用于排查缓存损坏。"
        }
        "0 keeps the vehicle camera where you left it (no auto-center); auto holds it free for 1.5 s after mouse motion, then auto-centers smoothly (build 1.0.2.1). Also vehicle_auto_center in controls.ini." => {
            "设为 0 时载具视角保持在上次位置。auto 会在鼠标停止移动 1.5 秒后平滑回正。需要版本 1.0.2.1，也可在 controls.ini 中设置 vehicle_auto_center。"
        }
        "0 to 1. How much of the up and down stick movement is predicted." => {
            "取值 0 至 1，控制摇杆上下移动的预测幅度。"
        }
        "0 to 1. How much the camera moves round the character instead of only turning." => {
            "取值 0 至 1，控制视角转动时相机围绕角色移动的幅度。"
        }
        "0 to 2048 MiB for decoded DirectStorage data; 0 turns it off." => {
            "为 DirectStorage 解码数据分配 0 至 2048 MiB。设为 0 可关闭。"
        }
        "0 to 50. Reads the mouse this long before the turn." => {
            "取值 0 至 50，指定转动前提前多久读取鼠标输入。"
        }
        "0 to 60. How often the last picture may repeat when a frame misses its data. Normal is 8." => {
            "取值 0 至 60，设置帧数据缺失时允许重复上次画面的次数，默认值为 8。"
        }
        "1 forces the title's native PS5 adaptive triggers (ps5_trigger), dynamic light bar, R2 vehicle throttle notch, and PS5 rumble curve (build 1.0.2.1); 0 disables all hooks; 2 fixed strong test; 3 PS5 preset demo. Triggers..." => {
            "1 启用原生 PS5 自适应扳机、动态灯条、R2 油门阻力及 PS5 振动曲线（需 1.0.2.1）。0 关闭全部钩子，2 测试固定强阻力，3 演示 PS5 预设。"
        }
        "1 stretches the picture to the window instead of keeping its aspect with black letter/pillar-box bars on non-16:9 windows." => {
            "设为 1 时将画面拉伸至整个窗口。窗口比例非 16:9 时也不会保留上下或左右黑边。"
        }
        "5 keeps the original arrays and allows native async compute. auto counts physical cores in the preferred class and L3 domain(s) within process affinity. On symmetric multi-CCD CPUs, LARP_CORES=ccd counts the selected..." => {
            "设为 5 时保留原始数组，支持原生异步计算。auto 根据进程可用的物理核心、优先核心类型和三级缓存域自动计数。"
        }
        "A guarded memory block the title writes again within this time of its guarding stays unguarded that long and is re-copied at each refresh instead. Fewer write faults and protection changes, which are far more costly..." => {
            "内存块受保护后在此时间内被再次写入时，会临时解除保护并在每次刷新时重新复制，减少写入异常和保护切换。"
        }
        "A language code the game knows. The port's own launcher lists them." => {
            "游戏支持的语言代码。可在移植版自带的启动器中查看列表。"
        }
        "A larger buffer crackles less. The port's own launcher uses 150 for steadier sound." => {
            "较大缓冲区可减少爆音。移植版自带启动器使用 150 提高音频稳定性。"
        }
        "Applies Windows 10/11 dark title bar (auto follows system theme)." => {
            "在 Windows 10/11 中应用深色标题栏。自动模式跟随系统主题。"
        }
        "Asks for XeSS frame generation when the Intel files are there." => {
            "检测到 Intel 相关文件时请求使用 XeSS 帧生成。"
        }
        "Auto skips the wait while the processor is the limit." => {
            "自动模式会在 CPU 成为瓶颈时跳过等待。"
        }
        "Auto uses them when no Xbox controller is there. Native talks to them directly." => {
            "自动模式在未连接 Xbox 手柄时使用这些手柄。原生模式直接与手柄通信。"
        }
        "Back buffers of the swap chain while Streamline owns it (Streamline backend only)." => {
            "由 Streamline 管理交换链时的后缓冲区数量。仅适用于 Streamline 后端。"
        }
        "Borderless fills the screen. Windowed keeps a normal window." => {
            "无边框模式铺满屏幕，窗口模式使用普通窗口。"
        }
        "Brightness of the HUD and menus in HDR. Normal is 150." => {
            "HDR 模式下的抬头显示和菜单亮度，默认值为 150。"
        }
        "Brings back missing rain in free roam on game version 1.0.2.1. On by default." => {
            "恢复游戏版本 1.0.2.1 在自由探索时缺失的降雨。默认开启。"
        }
        "Controls whether reflex::tick_begin() calls the driver's pre-tick Reflex CPU sleep. Setting 0 skips only the pre-tick sleep while keeping Streamline Reflex and PCL frame markers active for DLSS Frame Generation. Not a..." => {
            "控制 reflex::tick_begin() 是否调用驱动的 Reflex 帧前 CPU 休眠。设为 0 时只跳过帧前休眠，保留 DLSS 帧生成需要的 Streamline Reflex 和 PCL 帧标记。"
        }
        "DLSS for NVIDIA and FSR for AMD come with this install. XeSS needs its files in an xess folder beside the port. Off uses the game's own." => {
            "已包含适用于 NVIDIA 的 DLSS 和适用于 AMD 的 FSR。XeSS 需要将相关文件放在移植版旁的 xess 文件夹中。关闭后使用游戏自带的技术。"
        }
        "Dark corners while aiming or driving fast. Needs game version 1.0.2.1." => {
            "瞄准或高速驾驶时使画面四角变暗。需要游戏版本 1.0.2.1。"
        }
        "Dark corners. Turning it off rebuilds about 13 shaders at the next start." => {
            "屏幕四角变暗。关闭后，下次启动时将重新编译约 13 个着色器。"
        }
        "DirectStorage staging buffer size in MiB for fast NVMe drives." => {
            "高速 NVMe 驱动器的 DirectStorage 暂存缓冲区大小，单位为 MiB。"
        }
        "Disables DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING and DXGI_PRESENT_ALLOW_TEARING even when the OS/driver supports them. Use when focused borderless/direct-flip presentation shows a tear band; leave unset when relying on VRR...." => {
            "即使系统或驱动支持，也禁用 DXGI_SWAP_CHAIN_FLAG_ALLOW_TEARING 和 DXGI_PRESENT_ALLOW_TEARING。无边框或直接翻转模式出现撕裂时可尝试。使用可变刷新率时请留空。"
        }
        "Documented option for this port." => "此移植版文档中列出的选项。",
        "Enables native HDR10 (DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020) when Windows HDR is on; the title is told the display's luminance and makes its own HDR picture. Also the F10 HDR10 output row (hdr in settings.ini);..." => {
            "Windows 启用 HDR 时使用原生 HDR10。移植版将显示器亮度信息提供给游戏，由游戏生成 HDR 画面。也可使用 F10 菜单或 settings.ini 中的 hdr 选项。"
        }
        "Enables the built-in native MFG unlocker (2x–6x on RTX 40 Ada with DLSS-G 310.1+/310.7+ / OTA .bin and RTX 50 Blackwell) and loads an external winmm.dll / MFGUnlocker.dll from <exe>\\mfg\\, <exe>\\..\\mfg\\,..." => {
            "启用内置多帧生成解锁组件，支持 RTX 40 Ada 与 RTX 50 Blackwell 的 2×–6× 帧生成，并从 mfg 目录加载外部 winmm.dll 或 MFGUnlocker.dll。"
        }
        "Enters borderless — a frameless window covering its monitor — at startup. fullscreen is not a separate exclusive mode: it posts the same borderless switch as borderless." => {
            "启动时使用覆盖整个显示器的无边框窗口。fullscreen 与 borderless 都启用无边框模式。"
        }
        "Experimental fix for the title's stuck weather (also the F10 weather_fix row and weather_fix in settings.ini; the variable wins): clears expired weather holds, lets go of weather locks that scripts leave behind, and..." => {
            "实验性天气修复。清理过期的天气保持状态和脚本遗留的天气锁定。此变量优先于 F10 菜单及 settings.ini 中的 weather_fix。"
        }
        "Experimental radar placement on native ultrawide output." => {
            "实验性选项，用于调整原生超宽屏画面中的雷达位置。"
        }
        "Experimental radar size, anchored at the bottom left." => {
            "实验性选项，以左下角为基准调整雷达大小。"
        }
        "Experimental. Frees weather that got stuck." => "实验性功能，解除天气卡死状态。",
        "Experimental. Loads more textures at once after two slow frames." => {
            "实验性功能，连续出现两个慢帧后同时加载更多纹理。"
        }
        "Experimental. Soft loads more detail at speed when memory has room. Off removes the game's limit." => {
            "实验性功能。柔和模式在内存充足时为高速移动场景加载更多细节。关闭后移除游戏的限制。"
        }
        "Experimental. Try it on Linux when a shader cannot be translated." => {
            "实验性功能。在 Linux 上遇到着色器转译失败时可尝试。"
        }
        "Extra pictures between real frames. FSR works with this install. DLSS works on RTX 40 and 50 cards, whose files ViceLauncher installs. XeSS needs more files, which the port's own launcher can fetch under System, Runtimes." => {
            "在真实帧之间生成额外画面。此安装支持 FSR 和 RTX 40/50 显卡上的 DLSS，ViceLauncher 会安装所需的 DLSS 文件。XeSS 所需的其他文件可从移植版自带启动器的“系统”→“运行库”获取。"
        }
        "Fine vibration over a USB cable. On by default." => {
            "通过 USB 连接提供细腻的振动反馈，默认开启。"
        }
        "Folder holding DittoSR's amd_fidelityfx_dx12.dll (and its dittosr.ini): the upscaler dittosr and the frame generator ditto in the F10 menu. DittoSR's frame generation is given the frame without the interface and the..." => {
            "存放 DittoSR 的 amd_fidelityfx_dx12.dll 和 dittosr.ini 的文件夹，对应 F10 菜单中的 dittosr 超分辨率和 ditto 帧生成。"
        }
        "Folder holding FSR's amd_fidelityfx_loader_dx12.dll for AMD FSR upscaling/frame generation. Unset with no fsr\\ folder beside larp.exe, FSR is unavailable." => {
            "指定存放 amd_fidelityfx_loader_dx12.dll 的文件夹，供 AMD FSR 超分辨率和帧生成使用。若未设置且 larp.exe 旁没有 fsr 文件夹，FSR 将不可用。"
        }
        "Folder of replacement shaders; 0 runs every shader as translated (no folder needed). For bisecting 0x887A0005." => {
            "指定替换着色器的文件夹。设为 0 时使用全部原始转译着色器，无需指定文件夹。可用于排查 0x887A0005。"
        }
        "Folder with sl.interposer.dll, for DLSS frame generation." => {
            "包含 sl.interposer.dll 的文件夹，供 DLSS 帧生成使用。"
        }
        "For processors with fast and slow cores. On by default." => {
            "适用于同时配备性能核和能效核的处理器。默认开启。"
        }
        "Frame generation excludes the title's interface (DLSS-G HUDLess / FSR HUDLessColor) by capturing the frame before the UI composite. Set to 0 only if that capture misbehaves; frame generation then works as before it..." => {
            "在合成界面前捕获画面，使帧生成排除游戏界面（DLSS-G HUDLess / FSR HUDLessColor）。仅在捕获异常时设为 0，以恢复原有方式。"
        }
        "Frame generation paces the shown frames from when the GPU has made the first generated one, not from the title's present. Before, the generated frame reached the screen a generation's GPU time late while the title's own..." => {
            "以 GPU 完成第一张生成帧的时间作为显示节奏的起点，减少生成帧与游戏原始画面的时间差。"
        }
        "Frame pacing: a frame begins at least one frame interval after the last one began, and is never begun early to catch up after a late one (otherwise a 45 ms frame at a 33 ms cap is followed by one 14 ms later, which..." => {
            "每帧至少等待一个完整帧间隔，即使上一帧耗时过长也不提前启动下一帧追赶进度，以保持画面流畅。"
        }
        "Frame-rate cap the title aims for (the frame interval it asks for and the least step of its game clock). Wins over settings.ini." => {
            "设置游戏目标帧率上限，同时影响帧间隔及游戏时钟的最小步长。优先于 settings.ini。"
        }
        "Full path of a bindings.ini to use." => "指定要使用的 bindings.ini 的完整路径。",
        "Full path of a file to write the log to." => "指定日志文件的完整路径。",
        "Gain in dB applied to the PadHaptics USB actuator stream; a value outside the range is clamped to it. Also adjustable live (0 to +14 dB) in F10 → Controls." => {
            "PadHaptics 的 USB 触觉反馈增益，超出范围的值将限制在有效区间内。也可在 F10 菜单的“控制”中实时调整（0 至 +14 dB）。"
        }
        "Gives the sound thread priority in Windows. Use it with a sound buffer of 150 for steadier sound." => {
            "在 Windows 中提高音频线程的优先级。可配合 150 的音频缓冲值提高稳定性。"
        }
        "Goes straight to the menu." => "直接进入菜单。",
        "Hides the mouse pointer until the mouse moves again." => {
            "隐藏鼠标指针，直到鼠标再次移动。"
        }
        "How bright your screen gets. Normal asks the screen itself." => {
            "屏幕峰值亮度。默认值会读取显示器提供的信息。"
        }
        "How far away detail stays visible. Lower is faster." => {
            "画面细节的可见距离。调低可提升性能。"
        }
        "How hard the triggers push back." => "设置扳机回弹阻力的强度。",
        "How large it is." => "调整显示大小。",
        "How large the picture is before it is upscaled. Lower is faster and softer." => {
            "超分辨率处理前的渲染尺寸。数值越小，速度越快，画面越柔和。"
        }
        "How many cars drive around. Lower helps the processor." => {
            "路上的车辆数量。调低可减轻 CPU 负载。"
        }
        "How many people walk the streets. Lower helps the processor." => {
            "街上的行人数量。调低可减轻 CPU 负载。"
        }
        "How many pictures wait in line while Streamline shows them." => {
            "Streamline 显示画面时队列中等待的帧数。"
        }
        "How many pictures wait in line without Streamline." => {
            "未使用 Streamline 时队列中等待的帧数。"
        }
        "How many pixels are mirrored at each edge. Normal is 96, 0 turns it off." => {
            "每条边缘的镜像像素数，默认 96。设为 0 可关闭。"
        }
        "How many processor threads prepare shaders." => "用于准备着色器的 CPU 线程数。",
        "How many threads build the picture. Async compute only works with 5." => {
            "用于生成画面的线程数。异步计算仅在设为 5 时可用。"
        }
        "How many threads unpack game data." => "用于解压游戏数据的线程数。",
        "How much video memory unused textures may keep. 0 turns it off." => {
            "未使用的纹理可以保留的显存大小。设为 0 可关闭。"
        }
        "How the triggers shake when they cannot push back." => {
            "当扳机无法提供阻力时，设置其振动方式。"
        }
        "In an aircraft's pilot seat, with flight keys bound (flight_*), the mouse flies pitch / roll instead of turning the camera (flight_mouse). Needs build 1.0.2.1." => {
            "绑定飞行按键（flight_*）后，驾驶飞机时用鼠标控制俯仰和横滚（flight_mouse）。需要版本 1.0.2.1。"
        }
        "Inverts scroll-wheel weapon/radio cycling direction." => "反转滚轮切换武器或电台的方向。",
        "Inverts vertical mouse look when 1." => "设为 1 时反转鼠标垂直视角。",
        "Keeps Reflex running during XeSS frame generation. It is paused by default." => {
            "在 XeSS 帧生成期间保持 Reflex 运行，默认会暂停。"
        }
        "Keeps more prepared shaders in RAM. Needs a lot of it. All keeps the most." => {
            "将更多已准备好的着色器保留在内存中，需要大量内存。选择“全部”占用最多。"
        }
        "Keeps only the graphics pipelines that actual draws asked for in earlier runs (drawn-pipelines.txt) resident in RAM at startup to eliminate first-use hitches without requiring 64 GB RAM. Automatically pauses retention..." => {
            "启动时仅将此前实际绘制用到的图形管线（drawn-pipelines.txt）驻留在内存中，以减少首次使用时的卡顿，无需 64 GB 内存。"
        }
        "Keeps the borderless window one pixel shorter, so Windows draws it together with the desktop." => {
            "无边框窗口高度减少一个像素，让 Windows 将其与桌面一同合成。"
        }
        "Keeps the pipelines the title creates during its world's load (after the menu's hold, before its render phases are built). With 0, one nothing has asked for yet is made and released, or skipped, and the world's first..." => {
            "保留菜单结束后、渲染阶段构建前加载世界时创建的管线。设为 0 时尚未使用的管线会被释放或跳过。"
        }
        "Keeps warmed graphics pipelines in system RAM to reduce first-use hitches. Enable only with 64 GB or more of installed system RAM and sufficient Windows commit headroom. The page file and memory committed by other..." => {
            "将预热过的图形管线保留在系统内存中，减少首次使用时的卡顿。仅建议在系统内存至少 64 GB 且 Windows 内存提交额度充足时开启。"
        }
        "Left-stick length while the walk key is held (walk_scale in controls.ini)." => {
            "按住步行键时左摇杆的偏移幅度，对应 controls.ini 中的 walk_scale。"
        }
        "Lets picture buffers share video memory. On by default. Off uses more memory." => {
            "允许画面缓冲区共享显存。默认开启，关闭后占用更多显存。"
        }
        "Lets the card do two kinds of work at once. Only works with 5 subrender workers." => {
            "允许显卡同时处理两种任务。仅在子渲染工作线程数为 5 时可用。"
        }
        "Limits how many threads prepare shaders after the start." => {
            "限制启动后准备着色器使用的线程数。"
        }
        "Live adaptive-trigger force intensity scaling, matching the console trigger effect intensity setting. Also adjustable live in F10 → Controls." => {
            "实时调整自适应扳机阻力，对应主机的扳机效果强度。也可在 F10 菜单的“控制”中调整。"
        }
        "Live brightness offset in EV (also adjustable live in the F10 menu). The F10 menu's choices step by 0.25 between -1.0 and +1.0 and by 0.5 beyond; the variable takes any value in range, e.g. 0.1." => {
            "实时亮度补偿值，单位为 EV。可在 F10 菜单中调整，−1.0 至 +1.0 区间每次调整 0.25，超出后步长为 0.5。变量可填写范围内的任意值。"
        }
        "Look sensitivity multiplier while aiming a weapon on foot, stick and direct camera (ads_sensitivity). Needs build 1.0.2.1." => {
            "徒步瞄准武器时的视角灵敏度倍率，影响摇杆和鼠标直接控制（ads_sensitivity）。需要游戏版本 1.0.2.1。"
        }
        "Lower it when video memory runs out." => "显存不足时请调低。",
        "Lowers how much memory textures and models may use. Leave it alone unless video memory runs out." => {
            "限制纹理和模型的内存用量。仅在显存不足时调整。"
        }
        "Makes the fine vibration stronger or weaker." => "调整细腻振动的强度。",
        "Makes the port act as if the card had this much memory. Useful when other programs share the card." => {
            "让移植版按指定的显存容量运行，适合多个程序共用显卡时使用。"
        }
        "Memory for each shader thread. Raise it on Linux if preparing shaders crashes." => {
            "每个着色器线程的内存大小。如果在 Linux 上准备着色器时崩溃，请调高此值。"
        }
        "Mouse counts from center to a full stick for the puzzle drag keys (stick_drag_range; keys left_stick_drag / right_stick_drag)." => {
            "解谜拖动时，将摇杆从中心移动至最大幅度所需的鼠标计数。对应 stick_drag_range，适用于 left_stick_drag 和 right_stick_drag。"
        }
        "Mouse look sensitivity multiplier (can also be set in controls.ini)." => {
            "鼠标视角灵敏度倍率，也可以在 controls.ini 中设置。"
        }
        "Move and zoom the map with the touchpad." => "使用触摸板移动和缩放地图。",
        "Needs HDR turned on in Windows. Peak brightness and black level are in the F10 menu." => {
            "需要在 Windows 中开启 HDR。峰值亮度和黑位可在 F10 菜单中设置。"
        }
        "Never shows the shader progress text." => "始终隐藏着色器进度文字。",
        "Never trims that pixel: the window covers the whole screen." => {
            "窗口不缩减高度，完整覆盖屏幕。"
        }
        "No reserved (tiled) buffers: ray tracing structure memory, the positions pool and streamed geometry buffers are made whole. Works around an NVIDIA driver GPU VA mapping failure under Proton + vkd3d-proton..." => {
            "禁用稀疏缓冲区，完整分配光追结构、位置池及流式几何缓冲区，规避 Proton 与 vkd3d-proton 环境下的 NVIDIA 驱动 GPU 虚拟地址映射故障。"
        }
        "Off by default. Base uses the game's own frame time, output the time with made frames." => {
            "默认关闭。基础模式使用游戏原始帧耗时，输出模式则计入生成帧。"
        }
        "Off helps to find the cause of wrong pictures." => "关闭有助于排查画面异常。",
        "Off keeps everything in focus." => "关闭后整个画面都保持清晰。",
        "Off lets two known script crashes happen again. Only for testing." => {
            "关闭后可能再次触发两种已知的脚本崩溃。仅供测试。"
        }
        "Off may prepare the shaders again." => "关闭后可能需要重新准备着色器。",
        "Off pauses Frame Warp while DLSS frame generation runs." => {
            "关闭后，DLSS 帧生成期间会暂停 Frame Warp。"
        }
        "Off removes the priority of the texture queue." => "关闭后，纹理队列不再享有优先级。",
        "Off removes the short boost for urgent loading." => {
            "关闭后，紧急加载时不再短暂提高优先级。"
        }
        "Off skips making the fallback upscaler early on large cards." => {
            "关闭后，大显存显卡将跳过备用超分辨率技术的提前准备。"
        }
        "Off stops making motion data for reflections during Ray Reconstruction." => {
            "关闭后，光线重建期间不再生成反射的运动数据。"
        }
        "Off, or one colour as #RRGGBB. Normal follows the game." => {
            "使用 off 关闭灯条，或以 #RRGGBB 格式指定颜色。默认跟随游戏。"
        }
        "On always allows the wait, off always skips it." => {
            "开启时始终允许等待，关闭时始终跳过等待。"
        }
        "On by default. Untick to disable (restart required)." => {
            "默认开启。取消勾选可禁用，重启后生效。"
        }
        "On by default; 0 (or off) disables. Takes effect on the next start." => {
            "默认开启，设为 0 或 off 可关闭。下次启动时生效。"
        }
        "On keeps it beside Ray Reconstruction and uses more video memory. Off always frees it." => {
            "开启时与光线重建一同保留，占用更多显存。关闭时始终释放。"
        }
        "One more folder to look for mods in, besides mods beside the port." => {
            "除移植版旁的 mods 文件夹外，也在此文件夹中查找模组。"
        }
        "Only if shader-replace is not beside the port." => {
            "仅在 shader-replace 文件夹不在移植版旁时设置。"
        }
        "Opt-in NVIDIA NVAPI CPU-Visible VRAM (CVV) for NVIDIA GPUs with Resizable BAR / expanded BAR1 (> 256 MiB) when D3D12 GPU_UPLOAD is unavailable (e.g. RTX 20 Turing or Windows 10 / pre-24H2 RTX 30/40/50; also toggleable..." => {
            "实验性功能。支持 Resizable BAR 或大于 256 MiB 的 BAR1、但无法使用 D3D12 GPU_UPLOAD 的 NVIDIA 显卡可启用 NVAPI CPU 可访问显存（CVV）。"
        }
        "Overrides display peak luminance reported to the title in HDR10 mode, which its HDR tone mapping aims at. Also the F10 HDR peak brightness (nits) row (hdr_peak_nits); takes effect at the next start." => {
            "覆盖 HDR10 模式下报告给游戏的显示器峰值亮度，作为色调映射目标。也可在 F10 菜单中调整 hdr_peak_nits，下次启动时生效。"
        }
        "Overrides the DualSense LED lightbar with a fixed color (or off to disable the LED); leave unset to follow the title's live PS5 light bar (police lights, character colors). Also adjustable live in F10 → Controls." => {
            "使用固定颜色覆盖 DualSense 灯条。设为 off 可关闭灯条，留空则跟随游戏中的警灯和角色颜色。也可在 F10 菜单的“控制”中实时调整。"
        }
        "Pictures generated between the title's frames: the numbers map 0 off, 1/2 → 2x, 3 → 3x, 4 → 4x, 5 → 5x, 6 → 6x. Needs DLSS, FSR or DittoSR upscaling (and see LARP_FRAME_GENERATOR for what generates them)." => {
            "在游戏原始帧之间生成额外帧。0 表示关闭，1 或 2 表示 2×，3 至 6 分别表示 3× 至 6×。需要 DLSS、FSR 或 DittoSR 超分辨率。生成器由 LARP_FRAME_GENERATOR 指定。"
        }
        "PlayStation capacitive touchpad features over native HID (DualSense USB 0x01/BT 0x31 and DualShock 4 USB 0x01/BT 0x11). auto/on: world-map 1-finger pan and 2-finger pinch-zoom (build 1.0.2.1) plus gameplay 4-direction..." => {
            "通过原生 HID 使用 DualSense 或 DualShock 4 的电容触摸板。auto 或 on 支持世界地图单指平移和双指缩放（需 1.0.2.1）。"
        }
        "Refreshes HDR shortly after the world appears, so the picture does not start dim. On by default." => {
            "游戏世界出现后刷新 HDR，防止开场画面过暗。默认开启。"
        }
        "Render size while DLSS, FSR or DittoSR upscales, each side as a part of the output's: native 1, ultra quality 0.77, quality 0.667, balanced 0.58, performance 0.5, ultra performance 0.333 (any case). Neither side is..." => {
            "使用 DLSS、FSR 或 DittoSR 时，渲染宽高分别占输出尺寸的比例。原生 1，极致质量 0.77，质量 0.667，均衡 0.58，性能 0.5，极致性能 0.333。"
        }
        "Routes the title's PadHaptics mixer submix to channels 3–4 (the actuators) of the 4-channel USB DualSense audio endpoint via WASAPI (build 1.0.2.1). Channels 1–2 are zeroed, so the DualSense built-in speaker stays..." => {
            "在 1.0.2.1 版本中通过 WASAPI 将 PadHaptics 信号发送到 USB DualSense 的第 3、4 声道以驱动振动。第 1、2 声道静音。"
        }
        "Runs the threads that translate drawing commands at normal priority." => {
            "以正常优先级运行负责转译绘图命令的线程。"
        }
        "SDR HUD / UI brightness in nits when HDR10 is on. Also the F10 HDR paper white (nits) row (hdr_paper_white), which changes it while playing." => {
            "HDR10 开启时，设置 SDR 抬头显示和界面亮度（尼特）。也可在游戏中通过 F10 菜单调整 hdr_paper_white。"
        }
        "Scalar trigger rumble fallback style: default uses dynamic 28–80 Hz vibration (0x26); set wall for rigid feedback (0x21)." => {
            "扳机振动的备用方式。默认采用 28–80 Hz 动态振动（0x26），设为 wall 可模拟硬阻力（0x21）。"
        }
        "Seconds to wait for the blob writer before a preload run exits; default 10." => {
            "预加载结束前等待缓存写入的秒数，默认 10 秒。"
        }
        "Sets where the optional SDL controller backend looks for its DLL. See the controller guide for SDL and native DualSense support." => {
            "指定 SDL 手柄后端查找 DLL 的文件夹。SDL 和原生 DualSense 支持详见手柄指南。"
        }
        "Sharpens the upscaled picture." => "锐化放大后的画面。",
        "Sharper reflections, most of all on water and glass. Costs frame rate and video memory. Needs Ray Reconstruction on." => {
            "提高清晰度，尤其是水面和玻璃的反射。会降低帧率并占用更多显存。需要开启光线重建。"
        }
        "Sharper roads and ground at flat angles. On by default. Some shaders are prepared again after a change." => {
            "让斜视角下的道路和地面更清晰。默认开启，更改后需要重新准备部分着色器。"
        }
        "Shorter input delay. Boost also keeps the card at its highest clock." => {
            "减少输入延迟。增强模式还会让显卡保持最高频率。"
        }
        "Shows frame rate and memory. F9 changes it while playing." => {
            "显示帧率和内存占用。游戏中可按 F9 切换。"
        }
        "Shows shader progress only while the game starts." => "仅在游戏启动期间显示着色器进度。",
        "Shows the performance panel (frame rate/time and the layer's counters) from the start; F9 toggles it in game. Case and surrounding spaces are ignored. Set and not blank, it fixes the F10 menu's start panel row; blank,..." => {
            "启动时显示性能面板，包括帧率、帧耗时和运行统计。游戏中可按 F9 切换。非空值将指定 F10 菜单中的启动面板选项。"
        }
        "Skips Bink movies: 1 those that play once (logos, intros), all the looping ones too (menu backgrounds, which then stay dark). Movies looked up by GetProcAddress are not wrapped." => {
            "跳过 Bink 视频。1 跳过仅播放一次的标志和开场动画，all 还会跳过循环播放的菜单背景。通过 GetProcAddress 查找的视频不受影响。"
        }
        "Skips loading .dll/.asi files from mods\\ when 1." => {
            "设为 1 时跳过 mods 文件夹中的 .dll 和 .asi 文件。"
        }
        "Skips optional copies on the card when free RAM drops below this. 768 is a good start." => {
            "可用内存低于此值时，跳过非必需的显卡复制操作。可从 768 开始尝试。"
        }
        "Skips the .dll and .asi files in the mods folder." => {
            "跳过 mods 文件夹中的 .dll 和 .asi 文件。"
        }
        "Skips the intro movie at start (the 3840x2160, 450-frame first movie), straight to the menu. No later movie is skipped." => {
            "跳过开场的第一段视频（3840×2160，共 450 帧），直接进入菜单。后续视频照常播放。"
        }
        "Stack size of the pipeline worker threads. Under Wine, vkd3d-proton's DXIL to SPIR-V translation can recurse past the 2 MiB default. Reserved, not committed. 0 = Rust default (2 MiB)." => {
            "管线工作线程栈大小。在 Wine 下，vkd3d-proton 转换 DXIL 到 SPIR-V 时递归可能超过默认的 2 MiB。此处为预留量，设为 0 使用 Rust 默认值（2 MiB）。"
        }
        "Starts in first person." => "以第一人称视角开始游戏。",
        "Starts sooner and prepares the rest later. Leave it off for the smoothest first visit to a place." => {
            "更快启动，稍后再准备其余着色器。如需在首次进入新区域时尽量减少卡顿，请保持关闭。"
        }
        "Streamed textures one or two levels coarser than the title asks for, at every distance — for a card whose memory fills." => {
            "将各距离的流式纹理精度降低一到两级，适合显存紧张的显卡。"
        }
        "Tells DLSS frame generation how the picture was turned." => {
            "将画面转动信息传给 DLSS 帧生成。"
        }
        "Tells the game which bought extras this copy has. Pick only what you own." => {
            "指定当前副本包含哪些已购买的额外内容。请仅选择已拥有的内容。"
        }
        "The DLSS model preset asked of NGX (its render-preset hint), e.g. K, L or M for the transformer models (with a recent nvngx_dlss.dll). NVIDIA's SDK header marks A..I, N and O as removed, deprecated or reverting to the..." => {
            "指定 NGX 使用的 DLSS 渲染预设。新版 nvngx_dlss.dll 的 Transformer 模型可选 K、L 或 M。NVIDIA SDK 将 A 至 I、N 和 O 标记为已移除、弃用或回退。"
        }
        "The highest frame rate the game aims for." => "游戏的目标帧率上限。",
        "The most disk space for unpacked game data. 0 stores nothing." => {
            "解压后的游戏数据可占用的最大磁盘空间。设为 0 时不缓存。"
        }
        "The most it may turn one picture. Turn Frame Warp on in the F10 menu first." => {
            "单帧允许转动的最大角度。请先在 F10 菜单中开启 Frame Warp。"
        }
        "The shimmer above hot surfaces." => "热表面上方的空气扭曲效果。",
        "The size of the picture. Leave it at normal to use the size saved in the F10 menu." => {
            "画面尺寸。选择默认值将使用 F10 菜单中保存的设置。"
        }
        "The title's own first-person view (also the F10 first_person row and F7 in game). Game build 1.0.2.1 only." => {
            "启用游戏原生第一人称视角。也可以使用 F10 菜单中的 first_person 或游戏中的 F7 切换。仅适用于游戏版本 1.0.2.1。"
        }
        "Triggers that push back. On by default." => "扳机会产生回弹阻力，默认开启。",
        "Try this for blocky HDR text or oversized map markers at 3440x1440 or 2560x1080 on Series X." => {
            "在 Series X 配置下，如果 3440×1440 或 2560×1080 分辨率出现 HDR 文字方块或地图标记过大，可尝试此选项。"
        }
        "Try this if a tear line stays on screen in borderless. Leave it off with a variable refresh rate screen." => {
            "无边框模式下画面持续撕裂时可尝试开启。使用可变刷新率显示器时请保持关闭。"
        }
        "Turn it back on if you see blocky edges." => "如果画面边缘出现方块状锯齿，请重新开启。",
        "Uses SDL, which comes with this install." => "使用安装包自带的 SDL。",
        "Uses the screen's own shape and the settings in ultrawide\\uw-options.ini. Leave the output resolution at normal with this on." => {
            "使用屏幕原生宽高比和 ultrawide\\uw-options.ini 中的设置。开启后请将输出分辨率保留为默认值。"
        }
        "Waits for the screen before showing a frame. Stops tearing and adds some input delay." => {
            "等待屏幕刷新后再显示下一帧。可消除画面撕裂，同时会增加一些输入延迟。"
        }
        "What answers the title's upscaler (wins over settings.ini). off/0 leaves the title's own upscaler unhooked." => {
            "指定超分辨率技术，优先于 settings.ini。设为 off 或 0 时使用游戏自带的超分辨率技术。"
        }
        "What generates the frames between the title's (also the F10 Frame generator row; the variable wins over it): NVIDIA DLSS frame generation, AMD FSR's, MVFG (the layer's own, any card) or DittoSR's. A generator named here..." => {
            "选择帧生成器：NVIDIA DLSS、AMD FSR、适用于任意显卡的 MVFG 或 DittoSR。此处的环境变量优先于 F10 菜单设置。"
        }
        "What happens when the game asks for something the port does not have: stop, or answer zero and go on." => {
            "如果游戏调用移植版尚未实现的功能，可以停止运行，或返回零并继续。"
        }
        "What makes the extra pictures." => "选择用于生成额外帧的技术。",
        "Where SDL3.dll is, if not beside the port." => {
            "如果 SDL3.dll 不在移植版旁，请指定其位置。"
        }
        "Where prepared shaders go." => "存放已准备好的着色器。",
        "Where saves and settings go. Changing it hides the saves you have now." => {
            "存档和设置的保存位置。更改后将看不到当前存档。"
        }
        "Where the DLSS files are, if not in dlss beside the port." => {
            "如果 DLSS 文件不在移植版旁的 dlss 文件夹中，请在这里指定位置。"
        }
        "Where the FSR files are, if not in fsr beside the port." => {
            "如果 FSR 文件不在移植版旁的 fsr 文件夹中，请在这里指定位置。"
        }
        "Where the Streamline files are, for DLSS frame generation." => {
            "供 DLSS 帧生成使用的 Streamline 文件位置。"
        }
        "Where the XeSS files are, if not in xess beside the port." => {
            "如果 XeSS 文件不在移植版旁的 xess 文件夹中，请在这里指定位置。"
        }
        "Where the game's threads run. fast binds them to the CPU's better cores (the larger-cache CCD of an X3D part, or the performance cores of a hybrid CPU) and leaves every other thread on all cores; on a CPU whose cores..." => {
            "选择游戏线程使用的 CPU 核心。fast 将游戏线程分配到高性能核心，如 X3D 的大缓存 CCD 或混合架构 CPU 的性能核，其他线程可使用全部核心。"
        }
        "Which DLSS model to use. Each one trades sharpness for steadiness." => {
            "选择 DLSS 模型。不同模型在清晰度和画面稳定性之间各有取舍。"
        }
        "Which Ray Reconstruction model to use." => "选择光线重建模型。",
        "Which Xbox the game thinks it runs on. Series S uses less memory and suits 8 to 12 GB cards. Series X is the full version." => {
            "选择要模拟的 Xbox 型号。Series S 内存占用较低，适合 8 至 12 GB 显卡。Series X 为完整配置。"
        }
        "Which button pictures the game shows." => "游戏中显示的按键图标。",
        "Which filter does the sharpening." => "选择锐化滤镜。",
        "Which processor cores the game's threads run on." => "运行游戏线程的 CPU 核心。",
        "Which screen the game opens on: primary, or a Windows name such as \\\\.\\DISPLAY2. Windows only." => {
            "选择启动游戏的显示器。可选主屏幕或填写 Windows 显示器名称，如 \\\\.\\DISPLAY2。仅适用于 Windows。"
        }
        "Worker thread count for DirectStorage decompression (unset default shares RAM safely alongside concurrent pipeline compilation and staging buffers; explicit values are not RAM-capped)." => {
            "DirectStorage 解压线程数。默认会根据并行管线编译和暂存缓冲区的内存占用自动限制，手动指定时不受内存上限约束。"
        }
        "Worker thread count for background shader/pipeline compilation. Unset: 75% of the logical processors (2 to 24), and one per logical processor (2 to 24) while the game is held at its menu for the first compilation; both..." => {
            "后台编译着色器和管线的线程数。默认使用逻辑处理器数量的 75%，首次在菜单中等待编译时可使用全部逻辑处理器，均限制在 2 至 24 个线程。"
        }
        "Writes down every frame that took this long. 0 turns it off." => {
            "记录耗时达到此值的每一帧。设为 0 可关闭。"
        }
        "Writes down every turn Frame Warp makes." => "记录 Frame Warp 的每一次转动。",
        "Writes down what the card was doing when it failed. Light costs little." => {
            "记录显卡发生故障时正在执行的操作。轻量模式的开销较小。"
        }
        "mnk forces PC Mouse & Keyboard mode; pad disables Raw Input mouse capture; auto uses KB+M until a gamepad is used." => {
            "mnk 强制使用键盘和鼠标，pad 禁用原始鼠标输入捕获，auto 在使用手柄前优先使用键鼠。"
        }
        _ => text,
    }
}

/// Human-readable label for the selected value of a flag.
pub fn choice_label(flag: &FlagSpec, value: &str) -> String {
    if let Some(choices) = choices_for(flag)
        && let Some(choice) = choices.into_iter().find(|choice| choice.value == value)
    {
        return display_label(&choice.label).to_owned();
    }
    if value.trim().is_empty() {
        display_label(&flag.label).to_owned()
    } else {
        value.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use vl_core::recipe::FlagSpec;

    fn flag(key: &str, kind: &str, value: Value) -> FlagSpec {
        FlagSpec {
            key: key.to_owned(),
            kind: kind.to_owned(),
            value,
            ..FlagSpec::default()
        }
    }

    #[test]
    fn top_port_choices_are_curated() {
        assert!(
            catalog_for("LARP_UPSCALER")
                .unwrap()
                .iter()
                .any(|c| c.value == "dlss")
        );
        assert!(
            catalog_for("LARP_FRAME_RATE")
                .unwrap()
                .iter()
                .any(|c| c.value == "60")
        );
        assert!(
            catalog_for("--res {value}")
                .unwrap()
                .iter()
                .any(|c| c.value == "1080to1440")
        );
        assert!(catalog_for("VODKA_PROFILE").is_some());
        assert!(catalog_for("unknown_flag").is_none());
    }

    #[test]
    fn a_ports_own_choices_win_over_the_shared_ones() {
        let mut pacing = flag("LARP_FRAME_PACING", "Env", json!("off"));
        pacing
            .extra
            .insert("choices".to_owned(), json!(["on|On", "off|Off"]));
        assert_eq!(choices_for(&pacing).unwrap()[1].value, "off");
        assert_eq!(choice_label(&pacing, "off"), "关闭");
        assert!(!is_toggle(&pacing));
        // "smooth" is the shared suggestion, which this port does not know.
        let recipe = Recipe {
            flags: vec![pacing],
            ..Recipe::default()
        };
        assert!(recommended_for(&recipe, &Rig::default()).options.is_empty());
    }

    #[test]
    fn recommendation_adapts_to_nvidia_and_amd_hardware() {
        let recipe = Recipe {
            flags: vec![
                flag("LARP_UPSCALER", "Env", json!("dlss")),
                flag("LARP_UPSCALER_SCALE", "Env", json!("quality")),
                flag("LARP_FRAME_GENERATION", "Env", json!("2x")),
                flag("LARP_RESOLUTION", "Env", json!("2560x1440")),
                flag("LARP_FRAME_RATE", "Env", json!("60")),
                flag("--console", "Value", json!("series-x")),
            ],
            ..Recipe::default()
        };
        let nvidia = Rig {
            gpu_name: "NVIDIA GeForce RTX 4070".to_owned(),
            gpu_vendor: "NVIDIA".to_owned(),
            vram_gb: 12,
            ram_gb: 32,
        };
        let rec = recommended_for(&recipe, &nvidia);
        assert_eq!(
            rec.options.get("LARP_UPSCALER:value").map(String::as_str),
            Some("dlss")
        );
        assert_eq!(
            rec.options
                .get("LARP_FRAME_GENERATION:value")
                .map(String::as_str),
            Some("2x")
        );
        assert_eq!(
            rec.options.get("LARP_RESOLUTION:value").map(String::as_str),
            Some("2560x1440")
        );
        assert_eq!(
            rec.options.get("LARP_FRAME_RATE:value").map(String::as_str),
            Some("60")
        );
        assert_eq!(
            rec.options.get("--console:value").map(String::as_str),
            Some("series-s")
        );

        let amd = Rig {
            gpu_name: "AMD Radeon RX 6600".to_owned(),
            gpu_vendor: "AMD".to_owned(),
            vram_gb: 8,
            ram_gb: 16,
        };
        let rec = recommended_for(&recipe, &amd);
        assert_eq!(
            rec.options.get("LARP_UPSCALER:value").map(String::as_str),
            Some("fsr")
        );
        assert_eq!(
            rec.options
                .get("LARP_UPSCALER_SCALE:value")
                .map(String::as_str),
            Some("balanced")
        );
        assert_eq!(
            rec.options.get("LARP_RESOLUTION:value").map(String::as_str),
            Some("1920x1080")
        );
        assert!(!rec.options.contains_key("LARP_FRAME_GENERATION"));
    }

    #[test]
    fn catalog_tokens_match_top_ports() {
        let rt = catalog_for("--set display.ray_tracing={value}").unwrap();
        assert_eq!(
            rt.iter().map(|c| &*c.value).collect::<Vec<_>>(),
            vec!["off", "on", "custom"]
        );
        let up = catalog_for("LARP_UPSCALER").unwrap();
        assert!(up.iter().any(|c| c.value == "dlss-rr"));
        assert!(up.iter().any(|c| c.value == "dittosr"));
        assert!(!up.iter().any(|c| c.value == "fsr4"));
        assert!(
            catalog_for("--set display.output={value}")
                .unwrap()
                .iter()
                .any(|c| c.value == "monitor")
        );
        assert!(
            catalog_for("DARNER_PROMPTS")
                .unwrap()
                .iter()
                .any(|c| c.value == "keyboard")
        );
        assert!(
            catalog_for("LARP_TEXTURE_DETAIL")
                .unwrap()
                .iter()
                .any(|c| c.value == "1 level down")
        );
    }

    #[test]
    fn path_env_flags_are_not_toggles() {
        let home = FlagSpec {
            key: "DARNER_HOME".to_owned(),
            kind: "Env".to_owned(),
            label: "Settings folder".to_owned(),
            desc: "Where settings go".to_owned(),
            ..FlagSpec::default()
        };
        assert!(!is_toggle(&home));
        let mnk = flag("VICTORY_MNK", "Env", Value::Null);
        assert!(is_toggle(&mnk));
        let cnf = FlagSpec {
            key: "CNF_AMD_PROFILE".to_owned(),
            kind: "Env".to_owned(),
            value: json!("x"),
            default: json!("x"),
            off_value: json!("s"),
            ..FlagSpec::default()
        };
        assert!(!is_toggle(&cnf));
        assert!(choices_for(&cnf).is_some());
    }

    #[test]
    fn pengvin_recommendation_uses_pengvin_tokens() {
        let value_flag = |key: &str, value: &str, default: &str| FlagSpec {
            key: key.to_owned(),
            kind: "Value".to_owned(),
            value: json!(value),
            default: json!(default),
            ..FlagSpec::default()
        };
        let recipe = Recipe {
            flags: vec![
                value_flag("--set title.console={value}", "series-s", "series-s"),
                value_flag("--set display.output={value}", "2560x1440", "2560x1440"),
                value_flag("--set display.upscaler={value}", "fsr4", "fsr4"),
                value_flag("--set display.frame_generation={value}", "fsr", "fsr"),
                value_flag("--set display.ray_tracing={value}", "off", "off"),
                value_flag("--precompile {value}", "smart", "smart"),
            ],
            ..Recipe::default()
        };
        let rig = Rig {
            gpu_name: "NVIDIA GeForce RTX 4070 SUPER".to_owned(),
            gpu_vendor: "NVIDIA".to_owned(),
            vram_gb: 12,
            ram_gb: 32,
        };
        let rec = recommended_for(&recipe, &rig);
        assert_eq!(
            rec.options
                .get("--set display.upscaler={value}:value")
                .map(String::as_str),
            Some("dlss")
        );
        assert_eq!(
            rec.options
                .get("--set display.frame_generation={value}:value")
                .map(String::as_str),
            Some("full")
        );
        assert_eq!(
            rec.options
                .get("--set title.console={value}:value")
                .map(String::as_str),
            Some("series-s")
        );
        assert_eq!(
            rec.options
                .get("--set display.ray_tracing={value}:value")
                .map(String::as_str),
            Some("off")
        );
        assert_eq!(
            rec.options
                .get("--precompile {value}:value")
                .map(String::as_str),
            Some("smart")
        );
    }

    #[test]
    fn low_memory_recommendation_uses_tiered_tokens() {
        let recipe = Recipe {
            flags: vec![
                FlagSpec {
                    key: "--set VICTORY_LEVELS_ON_DEMAND={value}".to_owned(),
                    kind: "Value".to_owned(),
                    value: json!("1"),
                    default: json!("auto"),
                    ..FlagSpec::default()
                },
                FlagSpec {
                    key: "--set VICTORY_POOL_SMALL={value}".to_owned(),
                    kind: "Value".to_owned(),
                    value: json!("1"),
                    default: json!("0"),
                    ..FlagSpec::default()
                },
                FlagSpec {
                    key: "LARP_TEXTURE_DETAIL".to_owned(),
                    kind: "Env".to_owned(),
                    value: json!("full"),
                    ..FlagSpec::default()
                },
                FlagSpec {
                    key: "LARP_RESOLUTION".to_owned(),
                    kind: "Env".to_owned(),
                    value: json!("2560x1440"),
                    ..FlagSpec::default()
                },
                FlagSpec {
                    key: "LARP_FRAME_RATE".to_owned(),
                    kind: "Env".to_owned(),
                    value: json!("60"),
                    ..FlagSpec::default()
                },
            ],
            ..Recipe::default()
        };
        let rig = Rig {
            gpu_name: "NVIDIA GeForce RTX 2060".to_owned(),
            gpu_vendor: "NVIDIA".to_owned(),
            vram_gb: 6,
            ram_gb: 16,
        };
        let rec = recommended_for(&recipe, &rig);
        assert_eq!(
            rec.options.get("LARP_RESOLUTION:value").map(String::as_str),
            Some("1280x720")
        );
        assert_eq!(
            rec.options.get("LARP_FRAME_RATE:value").map(String::as_str),
            Some("30")
        );
        assert_eq!(
            rec.options
                .get("LARP_TEXTURE_DETAIL:value")
                .map(String::as_str),
            Some("1 level down")
        );
        assert_eq!(
            rec.options
                .get("--set VICTORY_POOL_SMALL={value}:value")
                .map(String::as_str),
            Some("1")
        );
        assert_eq!(
            rec.options
                .get("--set VICTORY_LEVELS_ON_DEMAND={value}:value")
                .map(String::as_str),
            Some("auto")
        );
    }

    #[test]
    fn resolve_state_defaults_env_flags_with_value_on() {
        let mut env = flag("CNF_PROFILE", "Env", json!("x"));
        env.default = json!("x");
        let (checked, value) = resolve_state(&env, &Map::new());
        assert!(checked);
        assert_eq!(value.as_deref(), Some("x"));
        let mut options = Map::new();
        options.insert("CNF_PROFILE".to_owned(), Value::String("0".to_owned()));
        assert!(!resolve_state(&env, &options).0);
    }

    #[test]
    fn toggles_are_detected_for_switch_and_env_flags() {
        let switch = flag("--preload", "Switch", Value::Null);
        assert!(is_toggle(&switch));
        let env_on = flag("LARP_HDR", "Env", json!("1"));
        assert!(is_toggle(&env_on));
        let env_choice = flag("LARP_UPSCALER", "Env", json!("dlss"));
        assert!(!is_toggle(&env_choice));
        let env_empty = flag("VICTORY_MNK", "Env", Value::Null);
        assert!(is_toggle(&env_empty));
        assert!(choices_for(&env_empty).is_none());
    }
}
