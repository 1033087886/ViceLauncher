//! What is known about the mods on a port: whether the port loaded them the last time it ran,
//! which of them want the same files, and the settings they keep in text files.

use crate::mods_actions::{self, LiveMod};
use crate::store;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::{Path, PathBuf};
use vl_core::settings::Settings;

/// What the port wrote about a mod in its last run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LastRun {
    Loaded,
    /// Another mod loads it, which writes no line of its own.
    PassedTo(String),
    Failed(String),
    /// The port named other mods, but not this one.
    Missing,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModReport {
    /// `None` when the port says nothing about its mods, or has not run yet.
    pub last_run: Option<LastRun>,
    /// Names of the mods on this port that bring the same files.
    pub shares_with: Vec<String>,
    pub has_settings: bool,
}

/// By port id and mod id, both in lower case.
pub type ModReports = HashMap<(String, String), ModReport>;

pub fn key(port_id: &str, mod_id: &str) -> (String, String) {
    (port_id.to_lowercase(), mod_id.to_lowercase())
}

/// Reports on every mod that is switched on. Reads many files, so not for the thread that draws.
pub fn reports(local_root: &Path, settings: &Settings) -> ModReports {
    let mut out = ModReports::new();
    for (port_id, mods) in mods_actions::live_mods(local_root, settings) {
        let log = store::logs_dir(local_root, settings, &port_id).join("launch.log");
        let run = last_run_text(&log)
            .map(|text| said_about_mods(&text))
            .unwrap_or_default();
        let log_time = fs::metadata(&log).and_then(|meta| meta.modified()).ok();
        for item in &mods {
            // Added or switched on after that run: the folder of its files changed since.
            let folders: HashSet<&Path> =
                item.files.iter().filter_map(|file| file.parent()).collect();
            let changed = folders.into_iter().any(|dir| {
                fs::metadata(dir)
                    .and_then(|meta| meta.modified())
                    .ok()
                    .zip(log_time)
                    .is_some_and(|(dir, log)| dir > log)
            });
            let report = ModReport {
                last_run: last_run_of(item, &run)
                    .filter(|found| !(changed && *found == LastRun::Missing)),
                shares_with: sharing(item, &mods),
                has_settings: !settings_files(item).is_empty(),
            };
            out.insert(key(&port_id, &item.mod_id), report);
        }
    }
    out
}

/// The log of the last run only. A port names its mods early on.
fn last_run_text(log: &Path) -> Option<String> {
    // shortcut: a run that wrote more than this shows no result, read further back if one does
    const TAIL: u64 = 8 << 20;
    const START: usize = 1 << 20;
    let mut file = fs::File::open(log).ok()?;
    let from = file.metadata().ok()?.len().saturating_sub(TAIL);
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut bytes = Vec::new();
    file.take(TAIL).read_to_end(&mut bytes).ok()?;
    let start = bytes.windows(3).rposition(|part| part == b"\n> ")?;
    let run = &bytes[start..];
    Some(String::from_utf8_lossy(&run[..run.len().min(START)]).into_owned())
}

/// The ports of the larp family all write these lines in the same words.
fn said_about_mods(log: &str) -> HashMap<String, LastRun> {
    let mut out = HashMap::new();
    for line in log.lines() {
        let Some(rest) = line.trim().strip_prefix("Mod ") else {
            continue;
        };
        let (name, state) = if let Some((name, _)) = rest.split_once(" loaded (") {
            (name, LastRun::Loaded)
        } else if let Some((name, why)) = rest.split_once(" did not load (Windows error ") {
            let code: String = why.chars().take_while(char::is_ascii_digit).collect();
            (name, LastRun::Failed(windows_reason(&code)))
        } else if let Some((name, host)) = rest.split_once(": left to ") {
            let host = host.split(',').next().unwrap_or(host);
            (name, LastRun::PassedTo(host.trim().to_owned()))
        } else if let Some((name, _)) = rest.split_once(": skipped (disabled)") {
            (
                name,
                LastRun::Failed("it is switched off in the port".to_owned()),
            )
        } else {
            continue;
        };
        out.insert(name.to_lowercase(), state);
    }
    out
}

fn windows_reason(code: &str) -> String {
    match code {
        "5" | "225" => "Windows blocked it, often the virus check".to_owned(),
        "126" => "a file it needs is missing".to_owned(),
        "127" => "it does not fit this version of the port or of a file it needs".to_owned(),
        "193" => "the file is damaged or of the wrong kind".to_owned(),
        "1114" => "it stopped while starting up".to_owned(),
        _ => format!("Windows error {code}"),
    }
}

fn is_program(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        extension.eq_ignore_ascii_case("dll") || extension.eq_ignore_ascii_case("asi")
    })
}

fn last_run_of(item: &LiveMod, said: &HashMap<String, LastRun>) -> Option<LastRun> {
    if said.is_empty() {
        return None;
    }
    // The port only looks at the top of its mods folder.
    let states: Vec<Option<&LastRun>> = item
        .files
        .iter()
        .filter(|file| is_program(file) && file.parent() == Some(item.mods_dir.as_path()))
        .filter(|file| !mods_actions::is_shared_loader(file))
        .filter_map(|file| file.file_stem())
        .map(|stem| said.get(&stem.to_string_lossy().to_lowercase()))
        .collect();
    let find = |wanted: fn(&LastRun) -> bool| states.iter().flatten().find(|state| wanted(state));
    if states.is_empty() {
        return None;
    }
    find(|state| matches!(state, LastRun::Failed(_)))
        .or_else(|| find(|state| *state == LastRun::Loaded))
        .or_else(|| find(|state| matches!(state, LastRun::PassedTo(_))))
        .map_or(Some(LastRun::Missing), |state| Some((*state).clone()))
}

fn sharing(item: &LiveMod, all: &[LiveMod]) -> Vec<String> {
    let own: HashSet<&PathBuf> = item.files.iter().collect();
    let other = |id: &str| all.iter().find(|one| one.mod_id.eq_ignore_ascii_case(id));
    let mut names: Vec<String> =
        item.kept_out_by
            .iter()
            .filter_map(|id| other(id))
            .chain(all.iter().filter(|one| {
                !one.mod_id.eq_ignore_ascii_case(&item.mod_id)
                    && (one
                        .kept_out_by
                        .iter()
                        .any(|id| id.eq_ignore_ascii_case(&item.mod_id))
                        || one.files.iter().any(|file| {
                            own.contains(file) && !mods_actions::is_shared_loader(file)
                        }))
            }))
            .map(|one| one.name.clone())
            .collect();
    names.sort();
    names.dedup();
    names
}

// ---------------------------------------------------------------- settings

/// A settings file by its name, not one of the word lists many menus bring along.
pub(crate) fn is_settings_file(rel: &str) -> bool {
    let rel = rel.replace('\\', "/").to_lowercase();
    let Some((_, extension)) = rel.rsplit_once('.') else {
        return false;
    };
    let words = ["locale", "lang", "theme", "translation", "i18n"];
    matches!(extension, "ini" | "cfg" | "conf" | "toml")
        && !rel.contains(".example.")
        && !rel.rsplit_once('/').is_some_and(|(folders, _)| {
            folders
                .split('/')
                .any(|folder| words.iter().any(|word| folder.starts_with(word)))
        })
}

fn plain_name(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_lowercase()
        .replace(['-', '_', ' '], "")
}

/// The settings files of a mod: those it came with and those it wrote on its first run.
fn settings_files(item: &LiveMod) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = item
        .files
        .iter()
        .filter(|file| {
            let inside = file.strip_prefix(&item.mods_dir).unwrap_or(file);
            let inside = if inside.is_absolute() {
                Path::new(inside.file_name().unwrap_or_default())
            } else {
                inside
            };
            is_settings_file(&inside.to_string_lossy()) && file.is_file()
        })
        .cloned()
        .collect();
    for program in item
        .files
        .iter()
        .filter(|file| is_program(file) && !mods_actions::is_shared_loader(file))
    {
        let name = plain_name(program);
        let beside = program.parent().map(Path::to_path_buf);
        // A folder of its own, whose name may use other dashes.
        let own = beside
            .iter()
            .flat_map(fs::read_dir)
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| plain_name(path) == name && path.is_dir())
            .collect::<Vec<_>>();
        for (dir, any_name) in beside
            .into_iter()
            .map(|dir| (dir, false))
            .chain(own.into_iter().map(|dir| (dir, true)))
            .chain(item.program_dirs.iter().map(|dir| (dir.clone(), false)))
        {
            for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if is_settings_file(&entry.file_name().to_string_lossy())
                    && (any_name || plain_name(&path) == name)
                    && path.is_file()
                    && !found.contains(&path)
                {
                    found.push(path);
                }
            }
        }
    }
    // The folders it brought along, where it may have written its settings since.
    let mut folders: Vec<PathBuf> = item
        .files
        .iter()
        .filter_map(|file| file.strip_prefix(&item.mods_dir).ok())
        .filter(|inside| inside.components().count() > 1)
        .filter_map(|inside| Some(item.mods_dir.join(inside.components().next()?)))
        .collect();
    folders.sort();
    folders.dedup();
    let mut more: Vec<PathBuf> = folders
        .iter()
        .flat_map(fs::read_dir)
        .flatten()
        .flatten()
        .filter(|entry| is_settings_file(&entry.file_name().to_string_lossy()))
        .map(|entry| entry.path())
        .collect();
    more.sort();
    // VISE keeps what a script stores under the name of the script.
    more.extend(item.files.iter().filter_map(|file| {
        let script = file
            .extension()
            .is_some_and(|extension| extension == "luau" || extension == "lua");
        let mut name = file.file_stem()?.to_owned();
        name.push(".json");
        script.then(|| file.with_file_name(".data").join(name))
    }));
    match item.mod_id.to_lowercase().as_str() {
        "gta-vi-achievements" => {
            let inside = Path::new("achievements").join("config.ini");
            more.extend(
                item.program_dirs
                    .iter()
                    .map(|dir| dir.join("data").join(&inside)),
            );
            more.push(item.local_appdata.join("larp").join(inside));
        }
        "local-achievements" => more.push(
            item.mods_dir
                .join("Local-interactives")
                .join("local_achievements.txt"),
        ),
        _ => {}
    }
    for path in more {
        if path.is_file() && !found.contains(&path) {
            found.push(path);
        }
    }
    found
}

pub fn settings_of(
    local_root: &Path,
    settings: &Settings,
    port_id: &str,
    mod_id: &str,
) -> Vec<PathBuf> {
    mods_actions::live_mods(local_root, settings)
        .into_iter()
        .filter(|(port, _)| port.eq_ignore_ascii_case(port_id))
        .flat_map(|(_, mods)| mods)
        .find(|item| item.mod_id.eq_ignore_ascii_case(mod_id))
        .map(|item| settings_files(&item))
        .unwrap_or_default()
}

/// One `key = value` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModSetting {
    pub section: String,
    pub key: String,
    /// Without its quotes.
    pub value: String,
    /// What the file says about it.
    pub note: String,
    /// Where the value is in the file.
    at: Range<usize>,
    quoted: bool,
}

const SWITCHES: [(&str, &str); 3] = [("true", "false"), ("on", "off"), ("yes", "no")];

impl ModSetting {
    /// `None` when it is not a switch. 1 and 0 may well be numbers, so they count as text.
    pub fn is_on(&self) -> Option<bool> {
        SWITCHES.iter().find_map(|(on, off)| {
            if self.value.eq_ignore_ascii_case(on) {
                Some(true)
            } else {
                self.value.eq_ignore_ascii_case(off).then_some(false)
            }
        })
    }

    /// The other side of a switch, in the letter case the file uses.
    pub fn flipped(&self) -> Option<String> {
        let other = SWITCHES.iter().find_map(|(on, off)| {
            if self.value.eq_ignore_ascii_case(on) {
                Some(*off)
            } else {
                self.value.eq_ignore_ascii_case(off).then_some(*on)
            }
        })?;
        Some(if self.value.chars().all(char::is_uppercase) {
            other.to_uppercase()
        } else if self.value.starts_with(char::is_uppercase) {
            other[..1].to_uppercase() + &other[1..]
        } else {
            other.to_owned()
        })
    }
}

/// Reads the plain `key = value` lines; lists and tables stay for a text editor.
fn parse(text: &str) -> Vec<ModSetting> {
    let mut out = Vec::new();
    let mut section = String::new();
    let mut note: Vec<&str> = Vec::new();
    // The end mark of a TOML text or list over several lines.
    let mut until: Option<&str> = None;
    let mut next = 0;
    for whole in text.split_inclusive('\n') {
        let line = next;
        next += whole.len();
        let raw = whole.trim_end_matches(['\n', '\r']);
        if let Some(end) = until {
            if raw.contains(end) {
                until = None;
            }
            continue;
        }
        let trimmed = raw.trim_start_matches('\u{feff}').trim();
        if trimmed.is_empty() {
            note.clear();
            continue;
        }
        if trimmed.starts_with([';', '#']) || trimmed.starts_with("//") {
            let words = trimmed.trim_start_matches([';', '#', '/', ' ', '-', '=']);
            if !words.is_empty() {
                note.push(words);
            }
            continue;
        }
        if trimmed.starts_with('[') {
            section = trimmed
                .trim_start_matches('[')
                .split(']')
                .next()
                .unwrap_or("")
                .trim()
                .to_owned();
            note.clear();
            continue;
        }
        let about = std::mem::take(&mut note).join(" ");
        let Some(equals) = raw.find('=') else {
            continue;
        };
        let key = raw[..equals].trim_start_matches('\u{feff}').trim();
        if key.is_empty() {
            continue;
        }
        let rest = &raw[equals + 1..];
        let value = rest.trim_start();
        let start = line + raw.len() - value.len();
        if let Some(mark) = ["\"\"\"", "'''"]
            .into_iter()
            .find(|mark| value.starts_with(mark))
        {
            until = (!value[3..].contains(mark)).then_some(mark);
            continue;
        }
        if value.starts_with(['[', '{']) {
            until = (value.starts_with('[') && !value.contains(']')).then_some("]");
            continue;
        }
        let quote = value
            .chars()
            .next()
            .filter(|first| matches!(first, '"' | '\''));
        let quoted = quote.and_then(|mark| Some(1..1 + value[1..].find(mark)?));
        let inner = quoted.clone().unwrap_or_else(|| {
            // A comment after the value needs a space before it, so colours like #ff0000 stay.
            let end = value
                .char_indices()
                .find(|(index, mark)| {
                    matches!(mark, ';' | '#') && value[..*index].ends_with([' ', '\t'])
                })
                .map_or(value.len(), |(index, _)| index);
            0..value[..end].trim_end().len()
        });
        let after = value[inner.end..]
            .trim_start_matches(['"', '\'', ' ', '\t'])
            .trim_start_matches([';', '#', ' ', '\t'])
            .trim();
        out.push(ModSetting {
            section: section.clone(),
            key: key.trim_matches('"').to_owned(),
            value: value[inner.clone()].to_owned(),
            note: if after.is_empty() {
                about
            } else {
                after.to_owned()
            },
            at: start + inner.start..start + inner.end,
            quoted: quoted.is_some(),
        });
    }
    out
}

/// The text, and whether it is saved as what Notepad calls "Unicode".
fn read_text(path: &Path) -> Result<(String, bool), String> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let wide = bytes.starts_with(&[0xFF, 0xFE]);
    let text = if wide {
        let units: Vec<u16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_le_bytes(*pair))
            .collect();
        String::from_utf16(&units).ok()
    } else {
        String::from_utf8(bytes).ok()
    };
    text.map(|text| (text, wide))
        .ok_or_else(|| "This file is written in a way only a text editor can change.".to_owned())
}

fn is_kind(path: &Path, kind: &str) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(kind))
}

fn parse_file(path: &Path, text: &str) -> Vec<ModSetting> {
    if is_kind(path, "json") {
        return parse_json(text);
    }
    let mut all = parse(text);
    if is_kind(path, "txt") {
        // Progress and settings in one file, where only the settings carry such a name.
        all.retain(|setting| setting.section.ends_with(".ini"));
    }
    all
}

pub fn read_settings(path: &Path) -> Result<Vec<ModSetting>, String> {
    Ok(parse_file(path, &read_text(path)?.0))
}

/// The single values of a JSON file; lists stay for a text editor.
fn parse_json(text: &str) -> Vec<ModSetting> {
    if serde_json::from_str::<serde_json::Value>(text.trim_start_matches('\u{feff}')).is_err() {
        return Vec::new();
    }
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    // The name of every open object, and `None` for a list.
    let mut open: Vec<Option<String>> = Vec::new();
    let mut key: Option<String> = None;
    let mut at = 0;
    while at < bytes.len() {
        let start = at;
        at += 1;
        let quoted = bytes[start] == b'"';
        match bytes[start] {
            b'{' => open.push(Some(key.take().unwrap_or_default())),
            b'[' => {
                open.push(None);
                key = None;
            }
            b'}' | b']' => {
                open.pop();
            }
            b'"' => {
                while bytes[at] != b'"' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
                at += 1;
            }
            b'-' | b'0'..=b'9' | b't' | b'f' => {
                while at < bytes.len() && !b",]} \t\r\n".contains(&bytes[at]) {
                    at += 1;
                }
            }
            b'n' => {
                key = None;
                continue;
            }
            _ => continue,
        }
        if !quoted && !matches!(bytes[start], b'-' | b'0'..=b'9' | b't' | b'f') {
            continue;
        }
        let place = if quoted { start + 1..at - 1 } else { start..at };
        let value = &text[place.clone()];
        if quoted && key.is_none() && text[at..].trim_start().starts_with(':') {
            key = Some(value.to_owned());
        } else if let Some(name) = key.take()
            && open.iter().all(Option::is_some)
            && !(quoted && value.contains('\\'))
        {
            let names: Vec<&str> = open
                .iter()
                .flatten()
                .map(String::as_str)
                .filter(|name| !name.is_empty())
                .collect();
            out.push(ModSetting {
                section: names.join(" / "),
                key: name,
                value: value.to_owned(),
                note: String::new(),
                at: place,
                quoted,
            });
        }
    }
    out
}

fn with_value(text: &str, setting: &ModSetting, value: &str) -> String {
    let mut out = text.to_owned();
    out.replace_range(setting.at.clone(), value);
    out
}

/// Changes one value and leaves every other character of the file as it is.
pub fn write_setting(path: &Path, setting: &ModSetting, value: &str) -> Result<(), String> {
    let value = value.trim();
    if value.contains(['\n', '\r']) || (setting.quoted && value.contains(['"', '\''])) {
        return Err("This value has a character the file cannot hold.".to_owned());
    }
    let (text, wide) = read_text(path)?;
    if !parse_file(path, &text).contains(setting) {
        return Err("The file changed in the meantime. Try again.".to_owned());
    }
    let new = with_value(&text, setting, value);
    if is_kind(path, "json")
        && serde_json::from_str::<serde_json::Value>(new.trim_start_matches('\u{feff}')).is_err()
    {
        return Err("This setting needs a number, or true or false.".to_owned());
    }
    let bytes = if wide {
        new.encode_utf16().flat_map(u16::to_le_bytes).collect()
    } else {
        new.into_bytes()
    };
    store::atomic_write(path, &bytes).map_err(|error| error.to_string())
}

/// The new version of a settings file with the values the player had in the old one.
pub(crate) fn keep_values(old: &str, new: &str) -> String {
    let had = parse(old);
    let mut out = new.to_owned();
    // From the end, so that the places of the earlier ones stay right.
    for setting in parse(new).iter().rev() {
        if let Some(before) = had.iter().find(|one| {
            one.section == setting.section
                && one.key == setting.key
                && one.quoted == setting.quoted
                && one.value != setting.value
        }) {
            out = with_value(&out, setting, &before.value);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "vl-mod-info-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_log_says_which_mods_loaded() {
        let said = said_about_mods(
            "\u{1b}[2mtime\u{1b}[0m INFO mod loaded mod_name=ViceHook\n\
             Mod ViceHook loaded (J:\\app\\mods\\ViceHook.dll).\n\
             Mod BogdyMenu: left to ViceHook.dll, which loads the .asi files beside it.\n\
             Mod My Mod did not load (Windows error 126: missing): running without it.\n",
        );
        let dir = Path::new("mods");
        let item = |files: &[&str]| LiveMod {
            mods_dir: dir.to_path_buf(),
            files: files.iter().map(|file| dir.join(file)).collect(),
            ..LiveMod::default()
        };
        assert_eq!(
            last_run_of(&item(&["BogdyMenu.asi", "ViceHook.dll"]), &said),
            Some(LastRun::PassedTo("ViceHook.dll".to_owned()))
        );
        assert_eq!(
            last_run_of(&item(&["My Mod.dll"]), &said),
            Some(LastRun::Failed("a file it needs is missing".to_owned()))
        );
        assert_eq!(
            last_run_of(&item(&["other.dll"]), &said),
            Some(LastRun::Missing)
        );
        assert_eq!(last_run_of(&item(&["picture.png"]), &said), None);
        assert_eq!(last_run_of(&item(&["other.dll"]), &HashMap::new()), None);
    }

    #[test]
    fn only_the_last_run_of_a_log_counts() {
        let dir = temp_dir();
        let log = dir.join("launch.log");
        fs::write(
            &log,
            "\n> old.exe\nMod A loaded (x).\n\n> new.exe\nMod B loaded (x).\n",
        )
        .unwrap();
        let said = said_about_mods(&last_run_text(&log).unwrap());
        assert!(said.contains_key("b") && !said.contains_key("a"));
    }

    #[test]
    fn mods_that_bring_the_same_file_are_named() {
        let item = |id: &str, files: &[&str], out: &[&str]| LiveMod {
            mod_id: id.to_owned(),
            name: id.to_uppercase(),
            files: files.iter().map(PathBuf::from).collect(),
            kept_out_by: out.iter().map(|id| (*id).to_owned()).collect(),
            ..LiveMod::default()
        };
        let all = [
            item("a", &["ViceHook.dll", "x.rpf"], &[]),
            item("b", &["ViceHook.dll", "x.rpf"], &[]),
            item("c", &["ViceHook.dll"], &["a", "gone"]),
        ];
        assert_eq!(sharing(&all[0], &all), ["B", "C"]);
        assert_eq!(sharing(&all[1], &all), ["A"]);
        assert_eq!(sharing(&all[2], &all), ["A"]);
    }

    const FILE: &str = "\u{feff}; Mod\r\n\r\n[General]\r\n; Shows the menu\r\nEnabled = True ; on or off\r\nColor=#ff0000\r\nName = \"a # b\"\r\nEmpty=\r\n\r\n[Keys]\r\n# Opens it\r\nMenu = F5\r\nlist = [\r\n 1,\r\n]\r\nLast = 2.5";

    #[test]
    fn settings_are_read_and_written_in_place() {
        let dir = temp_dir();
        let path = dir.join("mod.ini");
        fs::write(&path, FILE).unwrap();
        let all = read_settings(&path).unwrap();
        let short: Vec<_> = all
            .iter()
            .map(|one| {
                (
                    one.section.as_str(),
                    one.key.as_str(),
                    one.value.as_str(),
                    one.note.as_str(),
                )
            })
            .collect();
        assert_eq!(
            short,
            [
                ("General", "Enabled", "True", "on or off"),
                ("General", "Color", "#ff0000", ""),
                ("General", "Name", "a # b", ""),
                ("General", "Empty", "", ""),
                ("Keys", "Menu", "F5", "Opens it"),
                ("Keys", "Last", "2.5", ""),
            ]
        );
        assert_eq!(all[0].flipped().as_deref(), Some("False"));
        assert_eq!(all[4].is_on(), None);
        assert!(write_setting(&path, &all[2], "a\"b").is_err());
        write_setting(&path, &all[4], "F10").unwrap();
        write_setting(&path, &all[3], "x").unwrap();
        write_setting(&path, &all[0], "False").unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            FILE.replace("= True", "= False")
                .replace("Empty=", "Empty=x")
                .replace("F5", "F10")
        );
        // Read before the change above.
        assert!(write_setting(&path, &all[4], "F1").is_err());
    }

    #[test]
    fn json_and_wide_files_work_too() {
        let dir = temp_dir();
        let path = dir.join("police.json");
        let text = "{\n \"fines\": true, \"list\": [1, {\"a\": 2}], \"none\": null,\n \"hud\": {\"size\": 1.5, \"name\": \"big\"}\n}";
        fs::write(&path, text).unwrap();
        let all = read_settings(&path).unwrap();
        let short: Vec<_> = all
            .iter()
            .map(|one| (one.section.as_str(), one.key.as_str(), one.value.as_str()))
            .collect();
        assert_eq!(
            short,
            [
                ("", "fines", "true"),
                ("hud", "size", "1.5"),
                ("hud", "name", "big")
            ]
        );
        assert!(write_setting(&path, &all[1], "wide").is_err());
        write_setting(&path, &all[2], "small").unwrap();
        write_setting(&path, &all[0], "false").unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            text.replace("big", "small").replace("true", "false")
        );

        let path = dir.join("modmee.ini");
        let wide =
            |text: &str| -> Vec<u8> { text.encode_utf16().flat_map(u16::to_le_bytes).collect() };
        fs::write(&path, wide("\u{feff}pad_open=LB\r\nui3=1\r\n")).unwrap();
        let all = read_settings(&path).unwrap();
        write_setting(&path, &all[1], "0").unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            wide("\u{feff}pad_open=LB\r\nui3=0\r\n")
        );

        // Only the settings of a file that also holds the progress.
        let path = dir.join("local.txt");
        fs::write(
            &path,
            "[[progress.txt]]\na = 1\n[[achievements.ini]]\nkey = F7\n",
        )
        .unwrap();
        assert_eq!(read_settings(&path).unwrap().len(), 1);
    }

    #[test]
    fn an_update_keeps_the_players_values() {
        let new = "[General]\nEnabled = true\nFresh = 1\n[Keys]\nMenu = F5\n";
        let old = "[Keys]\nMenu = F10\nGone = 3\n[General]\nEnabled = false\n";
        assert_eq!(
            keep_values(old, new),
            "[General]\nEnabled = false\nFresh = 1\n[Keys]\nMenu = F10\n"
        );
    }

    #[test]
    fn settings_written_on_the_first_run_are_found() {
        let dir = temp_dir();
        for file in [
            "native_input.dll",
            "native-input/native-input.ini",
            "native-input/locales/de.ini",
            "other.ini",
            "My Menu.asi",
            "My_Menu.toml",
            "menyooStuff/menyooConfig.ini",
            "menyooStuff/menyooConfig.example.ini",
            "menyooStuff/scripts/x.ini",
            "scripts/.data/Police.json",
        ] {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "a = 1").unwrap();
        }
        let item = LiveMod {
            files: vec![
                dir.join("native_input.dll"),
                dir.join("My Menu.asi"),
                dir.join("menyooStuff").join("menyooConfig.example.ini"),
                dir.join("scripts").join("Police.luau"),
            ],
            mods_dir: dir.clone(),
            ..LiveMod::default()
        };
        assert_eq!(
            settings_files(&item),
            [
                dir.join("native-input").join("native-input.ini"),
                dir.join("My_Menu.toml"),
                dir.join("menyooStuff").join("menyooConfig.ini"),
                dir.join("scripts").join(".data").join("Police.json")
            ]
        );
    }

    #[test]
    fn word_lists_are_not_settings() {
        assert!(is_settings_file("Menu/settings.ini") && is_settings_file("a.TOML"));
        assert!(!is_settings_file("Kerosene/locales/de-DE.ini"));
        assert!(!is_settings_file("menu.json"));
    }

    #[test]
    fn mods_with_thousands_of_files_are_compared_quickly() {
        let big = |id: &str, folder: &str| LiveMod {
            mod_id: id.to_owned(),
            name: id.to_owned(),
            files: (0..20_000)
                .map(|index| Path::new(folder).join(format!("file-{index}.bin")))
                .collect(),
            ..LiveMod::default()
        };
        let all = [big("a", "one"), big("b", "two"), big("c", "two")];
        let start = std::time::Instant::now();
        assert!(sharing(&all[0], &all).is_empty());
        assert_eq!(sharing(&all[1], &all), ["c"]);
        // Comparing each file with each other one took minutes.
        assert!(start.elapsed().as_secs() < 5);
    }
}
