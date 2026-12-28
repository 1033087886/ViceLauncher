//! Per-port cache inventory and cleanup for Settings → Cache.
//!
//! Only places known to hold caches are touched: each port's downloaded archive/workspace
//! cache, cache-named folders under its data directory, and the shared LARP/VIctory engine
//! cache folders. Saves, installs and game files are never part of this report.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use vl_core::count_text;

use vl_core::settings::Settings;

use crate::catalog::Catalog;
use crate::ports::PortRow;
use crate::store;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheDir {
    pub label: String,
    pub path: PathBuf,
    pub bytes: u64,
    /// Clear the folder's contents but keep the folder itself.
    pub keep_root: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortCache {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub shared: bool,
    pub bytes: u64,
    pub dirs: Vec<CacheDir>,
    pub note: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CacheReport {
    pub entries: Vec<PortCache>,
    pub total_bytes: u64,
}

impl CacheReport {
    pub fn find(&self, id: &str) -> Option<&PortCache> {
        self.entries
            .iter()
            .find(|entry| entry.id.eq_ignore_ascii_case(id))
    }
}

/// Human-readable byte size (binary units).
pub fn human_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let value = bytes as f64;
    if value >= GB {
        format!("{:.2} GB", value / GB)
    } else if value >= MB {
        format!("{:.1} MB", value / MB)
    } else if value >= KB {
        format!("{:.0} KB", value / KB)
    } else {
        format!("{bytes} B")
    }
}

struct PortInfo {
    id: String,
    name: String,
    installed: bool,
}

/// Collects every port's cache size and the shared engine caches on this machine.
pub fn collect(
    local_root: &Path,
    settings: &Settings,
    catalog: &Catalog,
    rows: &[PortRow],
) -> CacheReport {
    let data = vl_platform::data_home();
    let roaming = roaming_home();
    collect_in(local_root, settings, catalog, rows, &data, &roaming)
}

pub fn collect_in(
    local_root: &Path,
    settings: &Settings,
    catalog: &Catalog,
    rows: &[PortRow],
    data_home: &Path,
    roaming_home: &Path,
) -> CacheReport {
    let ports = port_infos(catalog, rows);
    let data_children = child_dirs(data_home);
    let roaming_children = child_dirs(roaming_home);

    let (mut shared, shared_paths) = shared_entries(settings, data_home);
    let mut entries: Vec<PortCache> = Vec::new();

    for port in &ports {
        let mut dirs: Vec<CacheDir> = Vec::new();

        // Launcher-managed download archive for this port.
        let archive = store::archive_dir(local_root, settings, &port.id);
        if archive.is_dir() {
            let bytes = dir_size(&archive);
            if bytes > 0 {
                dirs.push(CacheDir {
                    label: "Download archive".to_owned(),
                    path: archive,
                    bytes,
                    keep_root: false,
                });
            }
        }

        // Caches kept inside the port's workspace (for example SHADDER's portable cache).
        for root in [
            store::app_dir(local_root, settings, &port.id),
            store::game_dir(local_root, settings, &port.id),
        ] {
            // Not between the game's own files.
            if store::own_copy(settings, &port.id)
                .is_some_and(|own| own.folder == root && own.is_shared(settings))
            {
                continue;
            }
            for (label, path, bytes) in cache_children(&root, 1, "Local cache") {
                push_dir(&mut dirs, &shared_paths, &label, path, bytes, false);
            }
        }

        // Caches under %LOCALAPPDATA%/<port> or similar data folders.
        let port_keys = port_keys(port);
        for child in &data_children {
            let key = normalize_key(&child_name(child));
            if port_keys.contains(&key) {
                for (label, path, bytes) in cache_children(child, 2, "Port cache") {
                    push_dir(&mut dirs, &shared_paths, &label, path, bytes, false);
                }
            }
        }
        // A few ports keep shader caches under %APPDATA% instead.
        for child in &roaming_children {
            let key = normalize_key(&child_name(child));
            if port_keys.contains(&key) {
                for (label, path, bytes) in cache_children(child, 2, "Shader cache") {
                    push_dir(&mut dirs, &shared_paths, &label, path, bytes, false);
                }
                let cache_dir_txt = child.join("cache-dir.txt");
                if let Ok(raw) = fs::read_to_string(&cache_dir_txt) {
                    let text = raw.trim();
                    if !text.is_empty() && !text.eq_ignore_ascii_case("default") {
                        let path = PathBuf::from(store::expand_env(text));
                        if path.is_dir() {
                            let bytes = dir_size(&path);
                            push_dir(&mut dirs, &shared_paths, "Shader cache", path, bytes, true);
                        }
                    }
                }
            }
        }

        let bytes = dirs.iter().map(|dir| dir.bytes).sum::<u64>();
        let has_cache = bytes > 0 || dirs.iter().any(|dir| dir.path.exists());
        if port.installed || has_cache {
            entries.push(PortCache {
                id: port.id.clone(),
                name: port.name.clone(),
                installed: port.installed,
                shared: false,
                bytes,
                dirs,
                note: String::new(),
            });
        }
    }

    entries.sort_by(|a, b| {
        b.bytes
            .cmp(&a.bytes)
            .then_with(|| b.installed.cmp(&a.installed))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    shared.sort_by_key(|entry| std::cmp::Reverse(entry.bytes));
    let total_bytes = shared
        .iter()
        .chain(entries.iter())
        .map(|entry| entry.bytes)
        .sum();
    shared.extend(entries);
    CacheReport {
        entries: shared,
        total_bytes,
    }
}

/// Removes one entry's cache folders. Returns the bytes removed.
pub fn clear_entry(
    local_root: &Path,
    settings: &Settings,
    catalog: &Catalog,
    rows: &[PortRow],
    id: &str,
) -> Result<u64, String> {
    let report = collect(local_root, settings, catalog, rows);
    let entry = report
        .find(id)
        .ok_or_else(|| "That cache is already gone.".to_owned())?;
    remove_entry(entry)
}

/// Removes every listed cache folder. Returns (bytes removed, folders cleared).
pub fn reset_all(
    local_root: &Path,
    settings: &Settings,
    catalog: &Catalog,
    rows: &[PortRow],
) -> Result<(u64, usize), String> {
    let report = collect(local_root, settings, catalog, rows);
    let mut seen: HashSet<String> = HashSet::new();
    let mut freed = 0u64;
    let mut cleared = 0usize;
    let mut errors: Vec<String> = Vec::new();
    for entry in &report.entries {
        for dir in &entry.dirs {
            let key = path_key(&dir.path);
            if !seen.insert(key) {
                continue;
            }
            match remove_cache_dir(dir) {
                Ok(bytes) => {
                    freed += bytes;
                    cleared += 1;
                }
                Err(error) => errors.push(error),
            }
        }
    }
    if errors.is_empty() {
        Ok((freed, cleared))
    } else {
        Err(format!(
            "Cleared {} ({}), but not everything. {}",
            count_text(cleared, "folder"),
            human_bytes(freed),
            errors.join(" ")
        ))
    }
}

pub fn remove_entry(entry: &PortCache) -> Result<u64, String> {
    let mut freed = 0u64;
    let mut errors = Vec::new();
    for dir in &entry.dirs {
        match remove_cache_dir(dir) {
            Ok(bytes) => freed += bytes,
            Err(error) => errors.push(error),
        }
    }
    if errors.is_empty() {
        Ok(freed)
    } else {
        Err(errors.join(" "))
    }
}

fn remove_cache_dir(dir: &CacheDir) -> Result<u64, String> {
    let path = &dir.path;
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(format!("{}: {error}", path.display())),
    };
    if !is_safe_cache_path(path) {
        return Err(format!(
            "Refused to clear {} because it is not inside a known cache location.",
            path.display()
        ));
    }
    if dir.keep_root && !child_name(path).to_ascii_lowercase().contains("cache") {
        return Err(format!(
            "Refused to clear {} because the folder name does not look like a cache folder.",
            path.display()
        ));
    }
    if meta.file_type().is_symlink() || meta.is_file() {
        let bytes = if meta.is_file() { meta.len() } else { 0 };
        fs::remove_file(path).map_err(|error| format!("{}: {error}", path.display()))?;
        return Ok(bytes);
    }
    if dir.keep_root {
        let mut freed = 0u64;
        let mut errors = Vec::new();
        let entries = match fs::read_dir(path) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
            Err(error) => return Err(format!("{}: {error}", path.display())),
        };
        for entry in entries.flatten() {
            let child = entry.path();
            // A custom cache folder may live beside user data; never clear saves or logs.
            if matches!(
                child_name(&child).to_ascii_lowercase().as_str(),
                "data" | "saves" | "save" | "logs" | "settings" | "settings.json"
            ) {
                continue;
            }
            let child_meta = match fs::symlink_metadata(&child) {
                Ok(meta) => meta,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => {
                    errors.push(format!("{}: {error}", child.display()));
                    continue;
                }
            };
            let bytes = if child_meta.is_dir() && !child_meta.file_type().is_symlink() {
                dir_size(&child)
            } else if child_meta.is_file() {
                child_meta.len()
            } else {
                0
            };
            let result = if child_meta.is_dir() && !child_meta.file_type().is_symlink() {
                fs::remove_dir_all(&child)
            } else {
                fs::remove_file(&child)
            };
            match result {
                Ok(()) => freed += bytes,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => errors.push(format!("{}: {error}", child.display())),
            }
        }
        return if errors.is_empty() {
            Ok(freed)
        } else {
            Err(errors.join(" "))
        };
    }
    let bytes = dir_size(path);
    fs::remove_dir_all(path).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(bytes)
}

fn is_safe_cache_path(path: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    if parent.as_os_str().is_empty() {
        return false;
    }
    let candidate = clean_cache_path(path);
    if candidate.is_empty()
        || candidate == "/"
        || (candidate.len() <= 3 && candidate.ends_with(':'))
    {
        return false;
    }
    // Never clear a user profile/home folder or any ancestor of one.
    for key in ["USERPROFILE", "HOME"] {
        if let Ok(home) = std::env::var(key)
            && !home.trim().is_empty()
            && same_or_parent(&candidate, &clean_cache_path(Path::new(home.trim())))
        {
            return false;
        }
    }
    // Nor the roaming/local app-data roots or their ancestors.
    for key in ["LOCALAPPDATA", "APPDATA", "XDG_DATA_HOME"] {
        if let Ok(data) = std::env::var(key)
            && !data.trim().is_empty()
            && same_or_parent(&candidate, &clean_cache_path(Path::new(data.trim())))
        {
            return false;
        }
    }
    true
}

fn clean_cache_path(path: &Path) -> String {
    let mut text = path
        .to_string_lossy()
        .replace('\\', "/")
        .to_ascii_lowercase();
    while text.len() > 1 && text.ends_with('/') {
        text.pop();
    }
    text
}

/// True when `candidate` is `child` itself or one of its parent folders.
fn same_or_parent(candidate: &str, child: &str) -> bool {
    child == candidate
        || child
            .strip_prefix(candidate)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn push_dir(
    dirs: &mut Vec<CacheDir>,
    shared_paths: &HashSet<String>,
    label: &str,
    path: PathBuf,
    bytes: u64,
    keep_root: bool,
) {
    let key = path_key(&path);
    if shared_paths.contains(&key) || dirs.iter().any(|dir| path_key(&dir.path) == key) {
        return;
    }
    if bytes == 0 && !path.is_dir() {
        return;
    }
    dirs.push(CacheDir {
        label: label.to_owned(),
        path,
        bytes,
        keep_root,
    });
}

fn shared_entries(settings: &Settings, data_home: &Path) -> (Vec<PortCache>, HashSet<String>) {
    let mut entries = Vec::new();
    let mut paths: HashSet<String> = HashSet::new();
    let mut add = |id: &str, name: &str, note: &str, dirs: Vec<(String, PathBuf, u64, bool)>| {
        let mut cache_dirs = Vec::new();
        for (label, path, bytes, keep_root) in dirs {
            let key = path_key(&path);
            if !paths.insert(key) {
                continue;
            }
            cache_dirs.push(CacheDir {
                label,
                path,
                bytes,
                keep_root,
            });
        }
        if cache_dirs.is_empty() {
            return;
        }
        let total = cache_dirs.iter().map(|dir| dir.bytes).sum::<u64>();
        entries.push(PortCache {
            id: format!("shared:{id}"),
            name: name.to_owned(),
            installed: false,
            shared: true,
            bytes: total,
            dirs: cache_dirs,
            note: note.to_owned(),
        });
    };

    // LARP engine cache (shaders, pipelines and DirectStorage), shared by LARP-family ports.
    let larp_root = data_home.join("larp-epoch3-frontier");
    let mut larp_dirs: Vec<(String, PathBuf, u64, bool)> = Vec::new();
    for (label, path, bytes) in cache_children(&larp_root, 1, "LARP engine cache") {
        larp_dirs.push((label, path, bytes, false));
    }
    let larp_cache = data_home.join("larp").join("cache");
    if larp_cache.is_dir() {
        larp_dirs.push((
            "LARP engine cache".to_owned(),
            larp_cache.clone(),
            dir_size(&larp_cache),
            false,
        ));
    }
    // A cache folder chosen in Settings → General is LARP_CACHE_DIR for LARP-family ports.
    let custom = settings
        .string("cacheFolder")
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(store::expand_env)
        .map(PathBuf::from)
        // Clearing refuses a folder that is not named like a cache, so it is not offered either.
        .filter(|path| path.is_dir() && child_name(path).to_ascii_lowercase().contains("cache"));
    if let Some(path) = custom {
        let key = path_key(&path);
        if !larp_dirs.iter().any(|(_, dir, _, _)| path_key(dir) == key) {
            let bytes = dir_size(&path);
            larp_dirs.push(("Custom port cache folder".to_owned(), path, bytes, true));
        }
    }
    if !larp_dirs.is_empty() {
        add(
            "larp",
            "LARP engine cache",
            "Shared shaders, pipelines and DirectStorage cache used by LARP-family ports such as Larp, MiniXS, VODKA, Whiskey and CNF.",
            larp_dirs,
        );
    }

    // Coroq keeps its shaders outside its own folder too.
    let coroq_dirs: Vec<(String, PathBuf, u64, bool)> =
        cache_children(&data_home.join("Coroq"), 1, "Coroq shader cache")
            .into_iter()
            .map(|(label, path, bytes)| (label, path, bytes, false))
            .collect();
    if coroq_dirs.iter().any(|(_, _, bytes, _)| *bytes > 0) {
        add(
            "coroq",
            "Coroq shader cache",
            "Shaders Coroq has prepared. After deleting them, prepare the shaders again or expect stutter.",
            coroq_dirs,
        );
    }

    // The second name is the one from before Suspect 3.
    let suspect_dirs: Vec<(String, PathBuf, u64, bool)> = ["Suspect", "VIctorySuspect"]
        .into_iter()
        .map(|name| data_home.join(name).join("cache"))
        .map(|path| (dir_size(&path), path))
        .filter(|(bytes, _)| *bytes > 0)
        .map(|(bytes, path)| ("Suspect cache".to_owned(), path, bytes, false))
        .collect();
    if !suspect_dirs.is_empty() {
        add(
            "suspect",
            "Suspect cache",
            "Shaders Suspect has prepared. The next start takes longer after deleting them.",
            suspect_dirs,
        );
    }

    // VIctory's shared shader cache.
    let victory_root = data_home.join("victory");
    let victory_dirs: Vec<(String, PathBuf, u64, bool)> =
        cache_children(&victory_root, 1, "VIctory engine cache")
            .into_iter()
            .map(|(label, path, bytes)| (label, path, bytes, false))
            .collect();
    if victory_dirs.iter().any(|(_, _, bytes, _)| *bytes > 0) {
        add(
            "victory",
            "VIctory engine cache",
            "Shared shader cache used by VIctory-family ports such as VIctory, Foxhound and OceanDrive.",
            victory_dirs,
        );
    }

    // A roaming cache-dir.txt override belongs to Gimzzy's own launcher entry.
    (entries, paths)
}

fn cache_children(root: &Path, max_depth: usize, label: &str) -> Vec<(String, PathBuf, u64)> {
    let mut found = Vec::new();
    collect_cache_children(root, max_depth, &mut found);
    found
        .into_iter()
        .map(|path| {
            let bytes = dir_size(&path);
            (label.to_owned(), path, bytes)
        })
        .collect()
}

fn collect_cache_children(dir: &Path, max_depth: usize, out: &mut Vec<PathBuf>) {
    if max_depth == 0 || !dir.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut children: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    children.sort();
    for child in children {
        let Ok(meta) = fs::symlink_metadata(&child) else {
            continue;
        };
        if !meta.is_dir() || meta.file_type().is_symlink() {
            continue;
        }
        let name = child_name(&child);
        if cache_like_name(&name) {
            out.push(child);
        } else if max_depth > 1 {
            collect_cache_children(&child, max_depth - 1, out);
        }
    }
}

fn cache_like_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "cache"
        || lower == "caches"
        || lower == "shadercache"
        || lower == "shader-cache"
        || lower.starts_with("cache-")
        || lower.starts_with("cache_")
        || lower.starts_with("cachev")
        || lower.ends_with("-cache")
        || lower.ends_with("_cache")
}

fn port_keys(port: &PortInfo) -> HashSet<String> {
    let mut keys = HashSet::new();
    let id = normalize_key(&port.id);
    if !id.is_empty() {
        keys.insert(id);
    }
    let name = normalize_key(&port.name);
    if name.chars().count() >= 4 {
        keys.insert(name);
    }
    match port.id.to_ascii_lowercase().as_str() {
        "larp-dilih" => {
            keys.insert("dilihstable".to_owned());
        }
        "gimzzy" => {
            keys.insert("gimzzylarp".to_owned());
        }
        _ => {}
    }
    keys
}

fn normalize_key(text: &str) -> String {
    text.chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn path_key(path: &Path) -> String {
    path.to_string_lossy().to_ascii_lowercase()
}

fn child_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn child_dirs(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            fs::symlink_metadata(path)
                .map(|meta| meta.is_dir() && !meta.file_type().is_symlink())
                .unwrap_or(false)
        })
        .collect();
    dirs.sort();
    dirs
}

fn port_infos(catalog: &Catalog, rows: &[PortRow]) -> Vec<PortInfo> {
    let mut ports: Vec<PortInfo> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut insert = |id: String, name: String, installed: bool| {
        let id = id.trim().to_owned();
        if id.is_empty() {
            return;
        }
        let key = id.to_ascii_lowercase();
        if let Some(existing) = ports
            .iter_mut()
            .find(|port| port.id.eq_ignore_ascii_case(&id))
        {
            if existing.name.trim().is_empty() && !name.trim().is_empty() {
                existing.name = name;
            }
            existing.installed |= installed;
            return;
        }
        if seen.insert(key) {
            let name = if name.trim().is_empty() {
                id.clone()
            } else {
                name
            };
            ports.push(PortInfo {
                id,
                name,
                installed,
            });
        }
    };
    for row in rows {
        insert(row.id.clone(), row.name.clone(), row.installed);
    }
    for runner in &catalog.runners {
        let name = if runner.name.trim().is_empty() {
            runner.recipe.display.clone()
        } else {
            runner.name.clone()
        };
        insert(runner.id.clone(), name, false);
    }
    for recipe in &catalog.recipes {
        let name = if recipe.display.trim().is_empty() {
            recipe.id.clone()
        } else {
            recipe.display.clone()
        };
        insert(recipe.id.clone(), name, false);
    }
    drop(insert);
    ports
}

pub(crate) fn dir_size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.file_type().is_symlink() {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return 0;
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| dir_size(&entry.path()))
        .sum()
}

fn roaming_home() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        for key in ["APPDATA", "LOCALAPPDATA"] {
            if let Some(value) = std::env::var_os(key).filter(|value| !value.is_empty()) {
                return PathBuf::from(value);
            }
        }
        vl_platform::data_home()
    }
    #[cfg(not(target_os = "windows"))]
    {
        if let Some(value) = std::env::var_os("XDG_CONFIG_HOME").filter(|value| !value.is_empty()) {
            return PathBuf::from(value);
        }
        std::env::var_os("HOME")
            .filter(|value| !value.is_empty())
            .map(|home| PathBuf::from(home).join(".config"))
            .unwrap_or_else(vl_platform::data_home)
    }
}
