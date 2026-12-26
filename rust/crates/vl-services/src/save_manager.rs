//! Read-only Save Manager view: named slots, automatic backups, pre-made saves,
//! and saves kept by other ports.

use crate::assets::AssetLayout;
use crate::catalog::Catalog;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use vl_core::recipe::Recipe;
use vl_core::settings::Settings;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveSlotRow {
    pub name: String,
    pub detail: String,
    pub created: String,
    /// Archive file name in the port's library (`auto/` for automatic backups).
    pub archive: String,
    /// For saves kept by another port, that port's id; empty otherwise.
    pub other_port: String,
    /// The user's note kept with the slot, when there is one.
    pub note: String,
    /// Story progress read from the save header, e.g. "37.9%".
    pub progress: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SaveStoryProgress {
    pub label: String,
    pub title: String,
    /// Where the best save was found, e.g. "Demo · Imported 100" or a port name.
    pub source: String,
    /// 0..1, for the progress bar.
    pub value: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveSyncPortRow {
    pub port_id: String,
    pub port_name: String,
    /// Label shown for the chosen save, "Not chosen", or a missing-save warning.
    pub label: String,
    /// "sourcePort/archive.zip" key for the chosen save; empty when none is chosen.
    pub key: String,
    pub missing: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SaveSyncChoice {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, Default)]
pub struct SaveManagerData {
    pub port_id: String,
    pub port_name: String,
    pub folder_text: String,
    pub has_chosen: bool,
    pub slots: Vec<SaveSlotRow>,
    pub autos: Vec<SaveSlotRow>,
    pub premades: Vec<SaveSlotRow>,
    pub others: Vec<(String, SaveSlotRow)>,
    pub sync_enabled: bool,
    pub sync_ports: Vec<SaveSyncPortRow>,
    pub sync_choices: Vec<SaveSyncChoice>,
    /// The best save's story progress (live folders and kept saves), like AmericasLauncher's
    /// "best save": most progress, then newest.
    pub best_progress: Option<SaveStoryProgress>,
}

#[derive(Debug, Clone)]
pub struct SaveManagerView {
    pub data: SaveManagerData,
}

impl SaveManagerView {
    pub fn load(
        local_root: &Path,
        settings: &Settings,
        port_id: &str,
        catalog: &Catalog,
        assets: Option<&AssetLayout>,
        installed_ports: &[(String, String)],
    ) -> Self {
        let port_id = port_id.trim().to_owned();
        let runner = catalog
            .runners
            .iter()
            .find(|runner| runner.id.eq_ignore_ascii_case(&port_id));
        let recipe: Option<&Recipe> = runner
            .map(|runner| &runner.recipe)
            .filter(|recipe| !recipe.id.is_empty())
            .or_else(|| {
                catalog
                    .recipes
                    .iter()
                    .find(|recipe| recipe.id.eq_ignore_ascii_case(&port_id))
            });
        let port_name = runner
            .map(|runner| runner.name.trim())
            .filter(|name| !name.is_empty())
            .or_else(|| {
                recipe
                    .map(|r| r.display.trim())
                    .filter(|name| !name.is_empty())
            })
            .unwrap_or(&port_id)
            .to_owned();

        let (folder_text, has_chosen) = save_folder(local_root, settings, &port_id, recipe);
        let mut best: Option<(f64, Option<i64>, SaveStoryProgress)> = None;
        let saves_root = local_root.join("saves");

        let mut slots: Vec<SaveSlotRow> =
            json_array(&saves_root.join(&port_id).join("slots.json"), "slots")
                .into_iter()
                .filter_map(|slot| {
                    let archive = text(&slot, "archive");
                    let path = saves_root.join(&port_id).join(&archive);
                    if archive.is_empty() || !path.is_file() {
                        return None;
                    }
                    let name = text(&slot, "name");
                    let note = text(&slot, "note");
                    let created_raw = text(&slot, "created");
                    let bytes = slot.get("bytes").and_then(Value::as_u64).unwrap_or(0);
                    let detail = slot_detail(&created_raw, bytes, &note);
                    let progress = crate::save_progress::scan_zip(&path).progress_text();
                    Some(SaveSlotRow {
                        name: if name.is_empty() {
                            "Save".to_owned()
                        } else {
                            name
                        },
                        detail,
                        created: created_raw,
                        archive,
                        other_port: String::new(),
                        note,
                        progress,
                    })
                })
                .collect();
        slots.sort_by_key(|row| std::cmp::Reverse(crate::store::parse_iso_unix(&row.created)));

        let auto_dir = saves_root.join(&port_id).join("auto");
        let mut autos: Vec<SaveSlotRow> = json_array(&auto_dir.join("backups.json"), "backups")
            .into_iter()
            .filter_map(|backup| {
                let archive = text(&backup, "archive");
                let path = auto_dir.join(&archive);
                if archive.is_empty() || !path.is_file() {
                    return None;
                }
                let created_raw = text(&backup, "created");
                let reason = text(&backup, "reason");
                let bytes = backup.get("bytes").and_then(Value::as_u64).unwrap_or(0);
                let name = if reason.trim().is_empty() {
                    "Automatic backup".to_owned()
                } else {
                    capitalize(reason.trim())
                };
                let detail = slot_detail(&created_raw, bytes, &reason);
                let progress = crate::save_progress::scan_zip(&path).progress_text();
                Some(SaveSlotRow {
                    name,
                    detail,
                    created: created_raw,
                    archive,
                    other_port: String::new(),
                    note: reason,
                    progress,
                })
            })
            .collect();
        autos.sort_by_key(|row| std::cmp::Reverse(crate::store::parse_iso_unix(&row.created)));

        let mut premades = Vec::new();
        if let Some(root) = assets.map(AssetLayout::root) {
            let mut seen = std::collections::HashSet::new();
            for dir in saves_dirs(root, &port_id) {
                let Ok(entries) = fs::read_dir(&dir) else {
                    continue;
                };
                for entry in entries.filter_map(Result::ok) {
                    let path = entry.path();
                    if path.extension().and_then(|ext| ext.to_str()) != Some("zip") {
                        continue;
                    }
                    let name = path
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or("Save")
                        .to_owned();
                    if !seen.insert(name.to_lowercase()) {
                        continue;
                    }
                    let meta = entry.metadata().ok();
                    let bytes = meta.as_ref().map(|meta| meta.len()).unwrap_or(0);
                    let made = meta
                        .and_then(|meta| meta.modified().ok())
                        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                        .map(|span| date_text(span.as_secs() as i64))
                        .unwrap_or_default();
                    let detail = if made.is_empty() {
                        format!("Made · {}", size_text(bytes))
                    } else {
                        format!("Made {made} · {}", size_text(bytes))
                    };
                    premades.push(SaveSlotRow {
                        name,
                        detail,
                        created: made,
                        archive: path
                            .file_name()
                            .and_then(|name| name.to_str())
                            .unwrap_or("")
                            .to_owned(),
                        other_port: String::new(),
                        note: String::new(),
                        progress: None,
                    });
                }
            }
        }
        if premades.is_empty() && assets.is_some() {
            premades.extend(online_premades().into_iter().map(|save| SaveSlotRow {
                name: save.name,
                detail: format!("Downloads {} when you add it", size_text(save.bytes)),
                created: String::new(),
                archive: String::new(),
                other_port: String::new(),
                note: String::new(),
                progress: None,
            }));
        }
        premades.sort_by_key(|row| row.name.to_lowercase());

        let mut others: Vec<((String, String), String, SaveSlotRow)> = Vec::new();
        let mut sync_choices_raw: Vec<(String, SaveSyncChoice)> = Vec::new();
        if let Ok(entries) = fs::read_dir(&saves_root) {
            let mut dirs: Vec<PathBuf> = entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.is_dir())
                .collect();
            dirs.sort();
            for dir in dirs {
                let owner_id = dir
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("")
                    .to_owned();
                if owner_id.is_empty() {
                    continue;
                }
                let owner_name = catalog_port_name(catalog, &owner_id);
                let is_current = owner_id.eq_ignore_ascii_case(&port_id);
                for slot in json_array(&dir.join("slots.json"), "slots") {
                    let archive = text(&slot, "archive");
                    let path = dir.join(&archive);
                    if archive.is_empty() || !path.is_file() {
                        continue;
                    }
                    let name = text(&slot, "name");
                    let name = if name.is_empty() {
                        "Save".to_owned()
                    } else {
                        name
                    };
                    let created_raw = text(&slot, "created");
                    let made = display_time(&created_raw);
                    let summary = crate::save_progress::scan_zip(&path);
                    let progress = summary.progress_text();
                    consider_best(&mut best, &summary, format!("{owner_name} · {name}"));
                    let mut sync_label = if made.is_empty() {
                        format!("{name} · {owner_name}")
                    } else {
                        format!("{name} · {owner_name} · {made}")
                    };
                    if let Some(progress) = &progress {
                        sync_label.push_str(&format!(" · {progress}"));
                    }
                    sync_choices_raw.push((
                        created_raw.clone(),
                        SaveSyncChoice {
                            key: format!("{owner_id}/{archive}"),
                            label: sync_label,
                        },
                    ));
                    if is_current {
                        continue;
                    }
                    let note = text(&slot, "note");
                    let bytes = slot.get("bytes").and_then(Value::as_u64).unwrap_or(0);
                    let detail = slot_detail(&created_raw, bytes, &note);
                    let created = created_raw.clone();
                    others.push((
                        (created, owner_id.clone()),
                        owner_name.clone(),
                        SaveSlotRow {
                            name,
                            detail,
                            created: created_raw,
                            archive,
                            other_port: owner_id.clone(),
                            note,
                            progress,
                        },
                    ));
                }
            }
        }
        let made = |raw: &str| crate::store::parse_iso_unix(raw);
        others.sort_by(|a, b| {
            made(&b.0.0)
                .cmp(&made(&a.0.0))
                .then_with(|| a.0.1.cmp(&b.0.1))
        });
        let others = others
            .into_iter()
            .map(|(_, port_name, slot)| (port_name, slot))
            .collect();
        sync_choices_raw.sort_by(|a, b| {
            made(&b.0)
                .cmp(&made(&a.0))
                .then_with(|| a.1.label.to_lowercase().cmp(&b.1.label.to_lowercase()))
        });
        let sync_choices: Vec<SaveSyncChoice> = sync_choices_raw
            .into_iter()
            .map(|(_, choice)| choice)
            .collect();

        let mut sync_ports: Vec<SaveSyncPortRow> = Vec::new();
        let mut seen_ports = std::collections::HashSet::new();
        let mut ordered_ports: Vec<(String, String)> = installed_ports.to_vec();
        if !ordered_ports
            .iter()
            .any(|(id, _)| id.eq_ignore_ascii_case(&port_id))
        {
            ordered_ports.push((port_id.clone(), port_name.clone()));
        }
        ordered_ports.sort_by_key(|a| a.1.to_lowercase());
        for (id, shown_name) in ordered_ports {
            let id = id.trim().to_owned();
            if id.is_empty() || !seen_ports.insert(id.to_lowercase()) {
                continue;
            }
            let shown_name = if shown_name.trim().is_empty() {
                catalog_port_name(catalog, &id)
            } else {
                shown_name.trim().to_owned()
            };
            let mut row = SaveSyncPortRow {
                port_id: id.clone(),
                port_name: shown_name,
                label: "Not chosen".to_owned(),
                key: String::new(),
                missing: false,
            };
            if let Some(assignment) = crate::saves_ops::save_sync_assignment(settings, &id) {
                row.key = format!("{}/{}", assignment.port_id, assignment.archive);
                match sync_choices.iter().find(|choice| {
                    choice.key.eq_ignore_ascii_case(&row.key)
                        || choice.key.eq_ignore_ascii_case(&format!(
                            "{}/{}",
                            assignment.port_id, assignment.archive
                        ))
                }) {
                    Some(choice) => row.label = choice.label.clone(),
                    None => {
                        row.missing = true;
                        row.label = "Chosen save is missing. Pick another".to_owned();
                    }
                }
            }
            sync_ports.push(row);
        }
        for port in &sync_ports {
            let summary = crate::save_progress::scan_folder(&crate::saves_ops::save_dir(
                local_root,
                settings,
                catalog,
                &port.port_id,
            ));
            consider_best(&mut best, &summary, port.port_name.clone());
        }

        Self {
            data: SaveManagerData {
                port_id,
                port_name,
                folder_text,
                has_chosen,
                slots,
                autos,
                premades,
                others,
                sync_enabled: crate::saves_ops::save_sync_enabled(settings),
                sync_ports,
                sync_choices,
                best_progress: best.map(|(_, _, progress)| progress),
            },
        }
    }
}

fn consider_best(
    best: &mut Option<(f64, Option<i64>, SaveStoryProgress)>,
    summary: &crate::save_progress::SaveSummary,
    source: String,
) {
    if !summary.has_saves() {
        return;
    }
    let better = match best {
        None => true,
        Some((progress, saved_at, _)) => {
            summary.progress > *progress
                || ((summary.progress - *progress).abs() <= f64::EPSILON
                    && summary.saved_at_unix.unwrap_or(i64::MIN) > saved_at.unwrap_or(i64::MIN))
        }
    };
    if better {
        *best = Some((
            summary.progress,
            summary.saved_at_unix,
            SaveStoryProgress {
                label: crate::save_progress::format_progress(summary.progress),
                title: summary.title.clone(),
                source,
                value: summary.progress.clamp(0.0, 1.0),
            },
        ));
    }
}

fn catalog_port_name(catalog: &Catalog, id: &str) -> String {
    catalog
        .runners
        .iter()
        .find(|runner| runner.id.eq_ignore_ascii_case(id))
        .map(|runner| runner.name.trim())
        .filter(|name| !name.is_empty())
        .or_else(|| {
            catalog
                .recipes
                .iter()
                .find(|recipe| recipe.id.eq_ignore_ascii_case(id))
                .map(|recipe| recipe.display.trim())
                .filter(|name| !name.is_empty())
        })
        .unwrap_or(id)
        .to_owned()
}

fn capitalize(raw: &str) -> String {
    let mut chars = raw.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn slot_detail(created_raw: &str, bytes: u64, note: &str) -> String {
    let created = display_time(created_raw);
    let mut parts = vec![created, size_text(bytes)];
    if !note.trim().is_empty() {
        parts.push(note.trim().to_owned());
    }
    parts.retain(|part| !part.is_empty());
    parts.join(" · ")
}

/// A pre-made save the packages leave out, because the saves would be most of their size.
#[derive(serde::Deserialize)]
pub(crate) struct OnlinePremade {
    pub(crate) name: String,
    pub(crate) bytes: u64,
    pub(crate) sha256: String,
}

impl OnlinePremade {
    /// Pinned to a commit, so the file always matches its checksum.
    pub(crate) fn url(&self) -> String {
        format!(
            "https://raw.githubusercontent.com/LuckyHead11/ViceLauncher/222a7a4274a706fdb22e9a82d85fe46a1d2fa632/Saves/common/{}.zip",
            self.name.replace('%', "%25").replace(' ', "%20")
        )
    }
}

pub(crate) fn online_premades() -> Vec<OnlinePremade> {
    serde_json::from_str(include_str!("../../../../Data/premade-saves.json")).unwrap_or_default()
}

pub(crate) fn saves_dirs(root: &Path, port_id: &str) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if !port_id.is_empty() {
        dirs.push(root.join("Saves").join(port_id));
    }
    dirs.push(root.join("Saves").join("common"));
    dirs
}

fn json_array(path: &Path, key: &str) -> Vec<Value> {
    crate::saves_ops::load_entries(path, key)
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

fn save_folder(
    local_root: &Path,
    settings: &Settings,
    port_id: &str,
    recipe: Option<&Recipe>,
) -> (String, bool) {
    let port_dir = crate::ports::workspace_path(local_root, settings).join(port_id);
    if let Some(overrides) = settings.raw("saveOverrides").and_then(Value::as_object)
        && let Some(override_path) = overrides.iter().find_map(|(key, value)| {
            key.eq_ignore_ascii_case(port_id)
                .then(|| value.as_str())
                .flatten()
        })
    {
        let expanded = crate::store::expand_save_env(&port_dir, override_path);
        let expanded = if cfg!(target_os = "windows") {
            expanded.replace('/', "\\")
        } else {
            expanded
        };
        return (format!("{expanded}  (chosen by you)"), true);
    }
    let relative = recipe
        .map(|recipe| recipe.saves.trim())
        .filter(|saves| !saves.is_empty())
        .unwrap_or("game/Saves");
    if relative.contains('%')
        || relative.contains('$')
        || relative.starts_with('~')
        || Path::new(relative).is_absolute()
    {
        let expanded = crate::store::expand_save_env(&port_dir, relative);
        let expanded = if cfg!(target_os = "windows") {
            expanded.replace('/', "\\")
        } else {
            expanded
        };
        return (expanded, false);
    }
    let port_text = port_dir.to_string_lossy();
    let full = format!(
        "{}/{}",
        port_text.trim_end_matches(['/', '\\']),
        relative.trim_start_matches(['/', '\\'])
    );
    let resolved = normalize_path(&full);
    let root = normalize_path(&format!("{}/", port_text.trim_end_matches(['/', '\\'])));
    if resolved.starts_with(&root) {
        let display = if cfg!(target_os = "windows") {
            resolved.replace('/', "\\")
        } else {
            resolved
        };
        (display, false)
    } else {
        let fallback = format!("{}", port_dir.join("game").join("Saves").display());
        let display = if cfg!(target_os = "windows") {
            fallback.replace('/', "\\")
        } else {
            fallback
        };
        (display, false)
    }
}

/// Collapses `.` and `..` segments in a slash-separated path.
fn normalize_path(raw: &str) -> String {
    let absolute = raw.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in raw.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    let joined = parts.join("/");
    if absolute {
        format!("/{joined}")
    } else {
        joined
    }
}

pub(crate) fn size_text(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
    } else if bytes >= 1 << 20 {
        format!("{:.1} MB", bytes as f64 / (1u64 << 20) as f64)
    } else if bytes >= 1 << 10 {
        format!("{} KB", bytes / 1024)
    } else {
        format!("{bytes} B")
    }
}

fn display_time(raw: &str) -> String {
    // Rust writes UTC, C# wrote the wall clock with its offset.
    let local;
    let raw = if raw.trim().ends_with('Z')
        && let Some(unix) = crate::store::parse_iso_unix(raw)
    {
        local = crate::store::local_iso(unix);
        local.as_str()
    } else {
        raw.trim()
    };
    if raw.len() < 16 || raw.as_bytes().get(4) != Some(&b'-') {
        return raw.to_owned();
    }
    let year = &raw[0..4];
    let month: usize = raw[5..7].parse().unwrap_or(0);
    let day: usize = raw[8..10].parse().unwrap_or(0);
    let hour = &raw[11..13];
    let minute = &raw[14..16];
    let Some(month_name) = MONTHS.get(month.saturating_sub(1)) else {
        return raw.to_owned();
    };
    format!("{day} {month_name} {year}, {hour}:{minute}")
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Local calendar date from Unix seconds, e.g. "20 Dec 2026".
pub(crate) fn date_text(seconds: i64) -> String {
    let days = seconds.div_euclid(86400);
    // Howard Hinnant's civil_from_days.
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if month <= 2 { 1 } else { 0 };
    let Some(month_name) = MONTHS.get(month.saturating_sub(1) as usize) else {
        return String::new();
    };
    format!("{day} {month_name} {year}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_detail_matches_wpf_order() {
        assert_eq!(
            slot_detail("2026-12-06T21:49:55.97-06:00", 1530395, "Pre-made save."),
            "6 Dec 2026, 21:49 · 1.5 MB · Pre-made save."
        );
        assert_eq!(
            slot_detail("2026-12-06T21:49:55.97-06:00", 1530395, ""),
            "6 Dec 2026, 21:49 · 1.5 MB"
        );
    }

    #[test]
    fn pre_made_saves_match_the_files_in_the_repository() {
        let saves = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Saves/common");
        let listed = online_premades();
        assert_eq!(listed.len(), fs::read_dir(&saves).unwrap().count());
        for save in &listed {
            let file = saves.join(format!("{}.zip", save.name));
            assert_eq!(fs::metadata(&file).unwrap().len(), save.bytes);
            crate::updater::verify_sha256_file(&file, &save.sha256).unwrap();
        }
        assert!(
            listed
                .iter()
                .any(|save| save.url().ends_with("/50%25%20Story.zip"))
        );
    }

    #[test]
    fn size_text_matches_wpf_rounding() {
        assert_eq!(size_text(512), "512 B");
        assert_eq!(size_text(1536), "1 KB");
        assert_eq!(size_text(1530395), "1.5 MB");
        assert_eq!(size_text(2789650), "2.7 MB");
        assert_eq!(size_text(1 << 30), "1.0 GB");
    }

    #[test]
    fn save_folder_joins_the_port_dir_like_wpf() {
        let settings = Settings::parse(r#"{"workspaceRoot":"/tmp/vl-ports"}"#).unwrap();
        let recipe = Recipe {
            saves: "app/data/7952987A/saves".to_owned(),
            ..Default::default()
        };
        let (folder, chosen) = save_folder(
            Path::new("/tmp/vl-local"),
            &settings,
            "larp-more-better",
            Some(&recipe),
        );
        let normalized = folder.replace('\\', "/");
        assert!(!chosen);
        assert!(
            normalized.ends_with("larp-more-better/app/data/7952987A/saves"),
            "{folder}"
        );
        assert!(normalized.starts_with("/tmp/vl-ports/"), "{folder}");
    }

    #[test]
    fn capitalize_keeps_rest() {
        assert_eq!(capitalize("before play"), "Before play");
        assert_eq!(capitalize(""), "");
    }

    #[test]
    fn load_exposes_archive_and_other_port_identifiers() {
        let unique = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp = std::env::temp_dir().join(format!("vl-svm-{}-{unique}", std::process::id()));
        let demo = temp.join("saves").join("demo");
        fs::create_dir_all(demo.join("auto")).unwrap();
        fs::write(demo.join("20261220-120000.zip"), b"x").unwrap();
        fs::write(
            demo.join("slots.json"),
            r#"{"slots":[{"id":"20261220-120000","name":"A","note":"n","created":"2026-12-20T12:00:00Z","archive":"20261220-120000.zip","bytes":3}]}"#,
        )
        .unwrap();
        fs::write(demo.join("auto").join("20261220-130000.zip"), b"y").unwrap();
        fs::write(
            demo.join("auto").join("backups.json"),
            r#"{"backups":[{"id":"20261220-130000","created":"2026-12-20T13:00:00Z","archive":"20261220-130000.zip","bytes":3,"reason":"before play"}]}"#,
        )
        .unwrap();
        let other = temp.join("saves").join("other");
        fs::create_dir_all(&other).unwrap();
        fs::write(other.join("20261220-140000.zip"), b"z").unwrap();
        fs::write(
            other.join("slots.json"),
            r#"{"slots":[{"id":"20261220-140000","name":"O","note":"","created":"2026-12-20T14:00:00Z","archive":"20261220-140000.zip","bytes":3}]}"#,
        )
        .unwrap();

        let view = SaveManagerView::load(
            &temp,
            &Settings::empty(),
            "demo",
            &Catalog::default(),
            None,
            &[],
        );
        assert_eq!(view.data.slots[0].archive, "20261220-120000.zip");
        assert_eq!(view.data.slots[0].other_port, "");
        assert_eq!(view.data.autos[0].archive, "20261220-130000.zip");
        assert_eq!(view.data.others.len(), 1);
        assert_eq!(view.data.others[0].1.archive, "20261220-140000.zip");
        assert_eq!(view.data.others[0].1.other_port, "other");
        assert!(!view.data.sync_enabled);
        assert_eq!(view.data.sync_choices.len(), 2);
        assert_eq!(view.data.sync_ports.len(), 1);
        assert_eq!(view.data.sync_ports[0].label, "Not chosen");
        let _ = fs::remove_dir_all(temp);
    }

    #[test]
    fn load_exposes_sync_state_and_missing_choice() {
        let unique = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp =
            std::env::temp_dir().join(format!("vl-svm-sync-{}-{unique}", std::process::id()));
        let demo = temp.join("saves").join("demo");
        fs::create_dir_all(&demo).unwrap();
        fs::write(demo.join("a.zip"), b"x").unwrap();
        fs::write(
            demo.join("slots.json"),
            r#"{"slots":[{"id":"a","name":"Shared","created":"2026-12-20T12:00:00Z","archive":"a.zip","bytes":3}]}"#,
        )
        .unwrap();
        let settings = Settings::parse(
            r#"{"saveSync":{"enabled":true,"assignments":{"demo":{"port":"demo","archive":"a.zip"},"gone":{"port":"demo","archive":"missing.zip"}}}}"#,
        )
        .unwrap();
        let installed = vec![
            ("demo".to_owned(), "Demo".to_owned()),
            ("gone".to_owned(), "Gone".to_owned()),
        ];
        let view = SaveManagerView::load(
            &temp,
            &settings,
            "demo",
            &Catalog::default(),
            None,
            &installed,
        );
        assert!(view.data.sync_enabled);
        assert_eq!(view.data.sync_choices[0].key, "demo/a.zip".to_owned());
        let demo_row = view
            .data
            .sync_ports
            .iter()
            .find(|row| row.port_id == "demo")
            .unwrap();
        assert_eq!(demo_row.label, view.data.sync_choices[0].label);
        assert!(!demo_row.missing);
        let gone_row = view
            .data
            .sync_ports
            .iter()
            .find(|row| row.port_id == "gone")
            .unwrap();
        assert!(gone_row.missing);
        let _ = fs::remove_dir_all(temp);
    }

    #[test]
    fn load_reads_story_progress_for_live_save_and_slots() {
        use std::io::Write;
        use zip::write::FileOptions;
        use zip::{CompressionMethod, ZipWriter};

        fn header(title: &str, progress: f32) -> Vec<u8> {
            let mut data = vec![0u8; 296];
            data[16..24].copy_from_slice(&1_796_000_000_i64.to_le_bytes());
            let fraction = (progress * 4_294_967_296.0) as u32;
            data[24..28].copy_from_slice(&fraction.to_le_bytes());
            let units: Vec<u16> = title.encode_utf16().collect();
            for (index, unit) in units.iter().enumerate() {
                let offset = 36 + index * 2;
                if offset + 2 <= 296 {
                    data[offset..offset + 2].copy_from_slice(&unit.to_le_bytes());
                }
            }
            data
        }

        let unique = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp =
            std::env::temp_dir().join(format!("vl-svm-progress-{}-{unique}", std::process::id()));
        let workspace = temp.join("ports");
        let live = workspace
            .join("demo")
            .join("game")
            .join("Saves")
            .join("user")
            .join("profile")
            .join("SARC0000~hash")
            .join("v1");
        fs::create_dir_all(&live).unwrap();
        fs::write(live.join("1"), header("The End of the Road", 0.379)).unwrap();

        let library = temp.join("saves").join("demo");
        fs::create_dir_all(&library).unwrap();
        let zip_path = library.join("slot.zip");
        let mut writer = ZipWriter::new(std::fs::File::create(&zip_path).unwrap());
        writer
            .start_file(
                "saves/user/profile/SARC0000~hash/v1/1",
                FileOptions::default().compression_method(CompressionMethod::Deflated),
            )
            .unwrap();
        writer
            .write_all(&header("The End of the Road", 0.99995))
            .unwrap();
        writer.finish().unwrap();
        fs::write(
            library.join("slots.json"),
            r#"{"slots":[{"id":"slot","name":"Kept","created":"2026-12-20T12:00:00Z","archive":"slot.zip","bytes":100}]}"#,
        )
        .unwrap();

        let assets_root = temp.join("assets");
        let premade_path = assets_root.join("Saves").join("common").join("Premade.zip");
        fs::create_dir_all(premade_path.parent().unwrap()).unwrap();
        let mut writer = ZipWriter::new(std::fs::File::create(&premade_path).unwrap());
        writer
            .start_file(
                "saves/user/profile/SARC0000~hash/v1/1",
                FileOptions::default().compression_method(CompressionMethod::Deflated),
            )
            .unwrap();
        writer.write_all(&header("Premade Story", 0.5)).unwrap();
        writer.finish().unwrap();
        let layout = crate::assets::AssetLayout::from_root(&assets_root);

        let settings = Settings::parse(&format!(
            "{{\"workspaceRoot\":{}}}",
            serde_json::json!(workspace.to_string_lossy())
        ))
        .unwrap();
        let catalog = Catalog {
            recipes: vec![Recipe {
                id: "demo".to_owned(),
                display: "Demo".to_owned(),
                saves: "game/Saves".to_owned(),
                ..Default::default()
            }],
            runners: Vec::new(),
        };
        let view = SaveManagerView::load(&temp, &settings, "demo", &catalog, Some(&layout), &[]);
        let best = view.data.best_progress.expect("best progress");
        assert_eq!(best.label, "100%");
        assert_eq!(best.title, "The End of the Road");
        assert_eq!(best.source, "Demo · Kept");
        assert_eq!(view.data.slots[0].progress.as_deref(), Some("100%"));
        assert_eq!(view.data.premades.len(), 1);
        assert_eq!(view.data.premades[0].progress, None);
        let _ = fs::remove_dir_all(temp);
    }
}
