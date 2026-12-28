//! The language this PC is set to.

/// Such as "de-DE" or "pt_BR.UTF-8"; empty when unknown.
#[cfg(target_os = "windows")]
#[allow(unsafe_code)]
pub fn locale() -> String {
    use windows_sys::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName};
    let mut name = [0u16; 85];
    // SAFETY: the buffer is live and its length is passed along.
    let written = unsafe {
        LCIDToLocaleName(
            u32::from(GetUserDefaultUILanguage()),
            name.as_mut_ptr(),
            name.len() as i32,
            0,
        )
    };
    // The count includes the closing zero.
    let length = usize::try_from(written).unwrap_or(0).saturating_sub(1);
    String::from_utf16_lossy(&name[..length])
}

#[cfg(not(target_os = "windows"))]
pub fn locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.trim().is_empty())
        .unwrap_or_default()
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    #[test]
    fn windows_names_its_language() {
        assert!(super::locale().contains('-'), "{}", super::locale());
    }
}
