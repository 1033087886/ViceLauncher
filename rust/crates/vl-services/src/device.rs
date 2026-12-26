//! What kind of machine this is, as far as the interface cares: a Steam Deck or a TV in Steam's
//! own full-screen mode, or an ordinary desktop.

use vl_core::settings::Settings;

pub fn is_steam_deck() -> bool {
    #[cfg(target_os = "linux")]
    {
        let read = |name: &str| {
            std::fs::read_to_string(std::path::Path::new("/sys/class/dmi/id").join(name))
                .unwrap_or_default()
        };
        let deck = |text: String| matches!(text.trim(), "Jupiter" | "Galileo");
        read("sys_vendor").contains("Valve")
            || deck(read("product_name"))
            || deck(read("board_name"))
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

/// Steam's Game Mode or Big Picture started the launcher.
pub fn steam_mode() -> bool {
    steam_mode_from(|name| std::env::var(name).ok())
}

fn steam_mode_from(read: impl Fn(&str) -> Option<String>) -> bool {
    let on = |name: &str| read(name).is_some_and(|value| value.trim() == "1");
    on("SteamGamepadUI")
        || on("SteamTenfoot")
        || read("XDG_CURRENT_DESKTOP")
            .is_some_and(|name| name.to_ascii_lowercase().contains("gamescope"))
}

/// Whether to open full screen with a larger interface: `auto` follows Steam.
pub fn big_screen(settings: &Settings) -> bool {
    match settings.raw("bigScreen").and_then(|value| value.as_str()) {
        Some("on") => true,
        Some("off") => false,
        _ => steam_mode(),
    }
}

/// Opens Steam's on-screen keyboard over the launcher.
pub fn open_keyboard() {
    let address = "steam://open/keyboard";
    #[cfg(target_os = "linux")]
    {
        if let Ok(mut child) = vl_platform::command("steam").arg(address).spawn() {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = vl_platform::open_url(address);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_says_when_it_is_full_screen() {
        let with = |name: &'static str, value: &'static str| {
            steam_mode_from(move |asked| (asked == name).then(|| value.to_owned()))
        };
        assert!(with("SteamGamepadUI", "1"));
        assert!(with("SteamTenfoot", "1"));
        assert!(with("XDG_CURRENT_DESKTOP", "gamescope"));
        assert!(!with("XDG_CURRENT_DESKTOP", "KDE"));
        assert!(!with("SteamGamepadUI", "0"));
        assert!(!with("SteamDeck", "1"));
    }

    #[test]
    fn the_setting_wins_over_steam() {
        let read = |text| Settings::parse(text).unwrap();
        assert!(big_screen(&read(r#"{"bigScreen":"on"}"#)));
        assert!(!big_screen(&read(r#"{"bigScreen":"off"}"#)));
    }
}
