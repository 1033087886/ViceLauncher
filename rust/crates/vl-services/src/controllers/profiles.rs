//! Named controller remapping profiles stored as JSON under the launcher's data folder.

use crate::store;
use std::fs;
use std::path::{Path, PathBuf};
use vl_core::controller::ControllerProfile;
use vl_core::settings::Settings;

pub const DEFAULT_PROFILE: &str = "Default";

pub fn profiles_dir(local_root: &Path) -> PathBuf {
    local_root.join("controllers").join("profiles")
}

pub fn validate_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Give the profile a name first.".to_owned());
    }
    if name.chars().count() > 40 {
        return Err("Profile names are limited to 40 characters.".to_owned());
    }
    if name.eq_ignore_ascii_case(DEFAULT_PROFILE) {
        return Err("“Default” is the built-in profile. Pick another name.".to_owned());
    }
    if name.chars().any(|c| {
        c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    }) {
        return Err("Profile names cannot contain / \\ : * ? \" < > |".to_owned());
    }
    Ok(name.to_owned())
}

fn hash_name(name: &str) -> u32 {
    let mut hash: u32 = 0x811c_9dc5;
    for byte in name.as_bytes() {
        hash ^= u32::from(*byte);
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            dash = false;
        } else if !dash && !out.is_empty() {
            out.push('-');
            dash = true;
        }
    }
    let out = out.trim_matches('-').to_owned();
    if out.is_empty() {
        "profile".to_owned()
    } else {
        out
    }
}

pub fn profile_file_name(name: &str) -> String {
    format!(
        "{}-{:08x}.json",
        slug(name),
        hash_name(&name.trim().to_ascii_lowercase())
    )
}

fn read_profile(path: &Path) -> Option<ControllerProfile> {
    let raw = fs::read_to_string(path).ok()?;
    let profile: ControllerProfile =
        serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
    let profile = profile.normalized();
    if profile.name.is_empty() || profile.is_default_name() {
        None
    } else {
        Some(profile)
    }
}

/// The built-in Default profile first, then saved profiles in case-insensitive name order.
pub fn list_profiles(local_root: &Path) -> Vec<ControllerProfile> {
    let mut out = vec![ControllerProfile::default_profile()];
    let Ok(entries) = fs::read_dir(profiles_dir(local_root)) else {
        return out;
    };
    let mut saved: Vec<ControllerProfile> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        })
        .filter_map(|path| read_profile(&path))
        .collect();
    saved.sort_by_key(|profile| profile.name.to_lowercase());
    for profile in saved {
        if !out
            .iter()
            .any(|existing| existing.name.eq_ignore_ascii_case(&profile.name))
        {
            out.push(profile);
        }
    }
    out
}

pub fn find_profile(local_root: &Path, name: &str) -> Option<ControllerProfile> {
    let name = name.trim();
    if name.eq_ignore_ascii_case(DEFAULT_PROFILE) {
        return Some(ControllerProfile::default_profile());
    }
    list_profiles(local_root)
        .into_iter()
        .find(|profile| profile.name.eq_ignore_ascii_case(name))
}

pub fn save_profile(
    local_root: &Path,
    profile: ControllerProfile,
) -> Result<ControllerProfile, String> {
    let name = validate_name(&profile.name)?;
    let mut profile = profile;
    profile.name = name;
    let profile = profile.normalized();
    let mut stored = profile.clone();
    stored.updated_at = Some(store::now_iso());
    let path = profiles_dir(local_root).join(profile_file_name(&stored.name));
    let json = serde_json::to_string_pretty(&stored)
        .map_err(|error| format!("could not write the profile: {error}"))?;
    store::atomic_write(&path, json.as_bytes())
        .map_err(|error| format!("could not save {}: {error}", path.display()))?;
    Ok(stored)
}

pub fn delete_profile(local_root: &Path, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.eq_ignore_ascii_case(DEFAULT_PROFILE) {
        return Err("The built-in Default profile cannot be deleted.".to_owned());
    }
    let profile = find_profile(local_root, name)
        .ok_or_else(|| format!("No saved profile is called “{name}”."))?;
    // A copied or renamed file can hold the same profile, so every file with the name goes.
    let entries = fs::read_dir(profiles_dir(local_root)).map_err(|error| error.to_string())?;
    for path in entries.flatten().map(|entry| entry.path()) {
        if read_profile(&path).is_some_and(|found| found.name.eq_ignore_ascii_case(&profile.name)) {
            fs::remove_file(&path)
                .map_err(|error| format!("could not delete {}: {error}", path.display()))?;
        }
    }
    Ok(())
}

pub fn active_profile_name(settings: &Settings) -> String {
    settings
        .string("controllerProfile")
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(DEFAULT_PROFILE)
        .to_owned()
}

pub fn load_active(local_root: &Path, settings: &Settings) -> ControllerProfile {
    let name = active_profile_name(settings);
    find_profile(local_root, &name).unwrap_or_default()
}

pub fn set_active(local_root: &Path, name: &str) -> Result<Settings, String> {
    store::set_setting(
        local_root,
        "controllerProfile",
        serde_json::Value::String(name.to_owned()),
    )
    .map_err(|error| format!("could not remember the loaded profile: {error}"))
}

/// Ports that bring their own profile, as (port id, profile name).
pub fn port_profiles(settings: &Settings) -> Vec<(String, String)> {
    settings
        .raw(PORT_PROFILES)
        .and_then(serde_json::Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(port, name)| Some((port.clone(), name.as_str()?.to_owned())))
        .collect()
}

const PORT_PROFILES: &str = "controllerPortProfiles";

/// Gives a port its own profile, or takes it away with `None`.
pub fn set_port_profile(
    local_root: &Path,
    port_id: &str,
    name: Option<&str>,
) -> Result<Settings, String> {
    store::update_settings(local_root, |settings| {
        let mut rules: serde_json::Map<String, serde_json::Value> = port_profiles(settings)
            .into_iter()
            .filter(|(port, _)| !port.eq_ignore_ascii_case(port_id.trim()))
            .map(|(port, name)| (port, name.into()))
            .collect();
        if let Some(name) = name {
            rules.insert(port_id.trim().to_owned(), name.into());
        }
        settings.set(PORT_PROFILES, rules.into());
    })
    .map_err(|error| format!("could not save the port's profile: {error}"))
}

/// The profile a port brings, when it has one that still exists.
pub fn for_port(
    local_root: &Path,
    settings: &Settings,
    port_id: &str,
) -> Option<ControllerProfile> {
    let (_, name) = port_profiles(settings)
        .into_iter()
        .find(|(port, _)| port.eq_ignore_ascii_case(port_id.trim()))?;
    find_profile(local_root, &name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use vl_core::controller::{InputId, Key, Target};

    fn temp_root(tag: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "vl-controller-profiles-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn a_port_can_bring_its_own_profile() {
        let root = temp_root("ports");
        save_profile(&root, ControllerProfile::new("Racing")).unwrap();
        let settings = set_port_profile(&root, "cnf", Some("Racing")).unwrap();
        assert_eq!(for_port(&root, &settings, "CNF").unwrap().name, "Racing");
        assert!(for_port(&root, &settings, "vodka").is_none());
        let settings = set_port_profile(&root, "Cnf", Some("Gone")).unwrap();
        assert_eq!(port_profiles(&settings).len(), 1);
        assert!(for_port(&root, &settings, "cnf").is_none());
        let settings = set_port_profile(&root, "cnf", None).unwrap();
        assert!(port_profiles(&settings).is_empty());
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn names_are_validated() {
        assert_eq!(validate_name("  GTA 6 swap  "), Ok("GTA 6 swap".to_owned()));
        assert!(validate_name("").is_err());
        assert!(validate_name("   ").is_err());
        assert!(validate_name("Default").is_err());
        assert!(validate_name("a/b").is_err());
        assert!(validate_name(&"x".repeat(41)).is_err());
        assert_eq!(validate_name("A to B"), Ok("A to B".to_owned()));
    }

    #[test]
    fn profiles_save_list_load_and_delete() {
        let root = temp_root("crud");
        assert_eq!(list_profiles(&root).len(), 1, "Default always exists");

        let mut swap = ControllerProfile::new("GTA 6 swap");
        swap.set_target(
            InputId::South,
            Target::Pad {
                button: InputId::East,
            },
        );
        swap.set_target(
            InputId::East,
            Target::Pad {
                button: InputId::South,
            },
        );
        let saved = save_profile(&root, swap.clone()).unwrap();
        assert!(saved.updated_at.is_some());

        let mut keys = ControllerProfile::new("aim keys");
        keys.set_target(InputId::L1, Target::Key { key: Key::F });
        save_profile(&root, keys.clone()).unwrap();

        let listed = list_profiles(&root);
        let names: Vec<&str> = listed.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, vec!["Default", "aim keys", "GTA 6 swap"]);

        let loaded = find_profile(&root, "gta 6 swap").unwrap();
        assert!(loaded.same_mappings(&swap));
        assert_eq!(loaded.remap_count(), 2);
        assert!(find_profile(&root, "Default").unwrap().is_identity());

        // Saving the same name overwrites instead of duplicating.
        let mut changed = swap.clone();
        changed.set_target(InputId::Start, Target::Key { key: Key::Escape });
        save_profile(&root, changed).unwrap();
        assert_eq!(list_profiles(&root).len(), 3);
        assert_eq!(
            find_profile(&root, "GTA 6 swap")
                .unwrap()
                .target(InputId::Start),
            Target::Key { key: Key::Escape }
        );

        delete_profile(&root, "aim keys").unwrap();
        assert!(find_profile(&root, "aim keys").is_none());
        assert!(delete_profile(&root, "Default").is_err());
        assert!(delete_profile(&root, "missing").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn active_profile_is_remembered_in_settings() {
        let root = temp_root("active");
        let mut swap = ControllerProfile::new("GTA 6 swap");
        swap.set_target(
            InputId::South,
            Target::Pad {
                button: InputId::East,
            },
        );
        save_profile(&root, swap.clone()).unwrap();
        let settings = set_active(&root, "GTA 6 swap").unwrap();
        assert_eq!(active_profile_name(&settings), "GTA 6 swap");
        let active = load_active(&root, &settings);
        assert!(active.same_mappings(&swap));

        let fallback = load_active(&root, &Settings::empty());
        assert_eq!(fallback.name, "Default");
        assert!(fallback.is_identity());

        let missing = set_active(&root, "deleted profile").unwrap();
        assert!(load_active(&root, &missing).is_identity());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn broken_profile_files_are_ignored() {
        let root = temp_root("broken");
        let dir = profiles_dir(&root);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("bad.json"), "{ not json").unwrap();
        fs::write(
            dir.join("valid.json"),
            r#"{"name":"Keys","mappings":{"south":{"type":"key","key":"space"}}}"#,
        )
        .unwrap();
        let profiles = list_profiles(&root);
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[1].name, "Keys");
        assert_eq!(
            profiles[1].target(InputId::South),
            Target::Key { key: Key::Space }
        );
        let _ = fs::remove_dir_all(&root);
    }
}
