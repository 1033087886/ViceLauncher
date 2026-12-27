//! Takes over the ports AmericasLauncher installed: the same program, saves, cache and options.
//!
//! Its folders are only read. Every port keeps running from where it is, so nothing is copied and
//! both launchers can go on using it.

use crate::catalog::Catalog;
use crate::{install, own_ports, saves_ops, store};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use vl_core::recipe::{FlagSpec, Recipe};
use vl_core::settings::Settings;

const FOLDER: &str = "AmericasLauncher";
pub(crate) const TITLE: &str = "7952987A";
/// The preset that keeps what was chosen in ViceLauncher before an import.
pub const BEFORE: &str = "Before Americas Launcher";

/// Its name for a port, and ours.
const PORTS: &[(&str, &str)] = &[
    ("vodka", "vodka"),
    ("vodka-continued", "vodka-continued"),
    ("vodka-rdna", "vodka-rdna"),
    ("tequila", "recompdev-tequila"),
    ("coroq", "coroq"),
    ("darner", "darner"),
    ("victory-bogdy", "victory-bogdy"),
    ("lmb", "larp-more-better"),
    ("cnf-amd", "cnf-amd"),
    ("minixs", "minixs"),
];

/// One port as AmericasLauncher has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Port {
    pub port_id: String,
    pub name: String,
    pub folder: PathBuf,
    pub saves: PathBuf,
    pub save_files: usize,
    pub cache: Option<PathBuf>,
    pub cache_bytes: u64,
    /// How many options the player set for it there.
    pub options: usize,
    /// ViceLauncher starts this copy already.
    pub in_use: bool,
    /// The variables it starts the port with. `None` takes one away.
    env: BTreeMap<String, Option<String>>,
    args: String,
    series_x: Option<bool>,
    /// It tells the port where its data is, instead of leaving that to the port.
    tells_data: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    pub home: PathBuf,
    pub ports: Vec<Port>,
    /// What it has that ViceLauncher cannot start.
    pub others: Vec<String>,
    game: Option<PathBuf>,
}

/// The folders of this Windows account that ports use.
struct Homes {
    local: PathBuf,
    roaming: PathBuf,
}

/// Where AmericasLauncher keeps its things on this PC, when it is there.
pub fn default_home() -> Option<PathBuf> {
    let home = vl_platform::data_home().join(FOLDER);
    home.join("config.json").is_file().then_some(home)
}

/// The settings folder for a folder the player picked: that one, the one around it, or the folder
/// of a portable AmericasLauncher.
fn home_in(picked: &Path) -> Option<PathBuf> {
    [
        picked.to_path_buf(),
        picked.join(FOLDER),
        picked.join("LauncherData").join(FOLDER),
    ]
    .into_iter()
    .chain(picked.ancestors().skip(1).take(3).map(Path::to_path_buf))
    .find(|home| {
        home.join("config.json").is_file() && read_json(&home.join("config.json")).is_some()
    })
}

fn read_json(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}'))
        .ok()
        .filter(Value::is_object)
}

/// Reads what AmericasLauncher has. `picked` is a folder the player chose.
pub fn read(
    local_root: &Path,
    settings: &Settings,
    catalog: &Catalog,
    ids: &[String],
    picked: Option<&Path>,
) -> Result<Found, String> {
    let home = match picked {
        Some(picked) => home_in(picked).ok_or(
            "That is not an Americas Launcher folder: it has no config.json. Pick the folder named AmericasLauncher, or the one its program is in.",
        )?,
        None => default_home().ok_or(
            "Americas Launcher was not found in its usual place. Pick its folder yourself.",
        )?,
    };
    let homes = Homes {
        local: vl_platform::data_home(),
        roaming: std::env::var_os("APPDATA").map_or_else(vl_platform::data_home, PathBuf::from),
    };
    read_in(local_root, settings, catalog, ids, home, &homes)
}

fn read_in(
    local_root: &Path,
    settings: &Settings,
    catalog: &Catalog,
    ids: &[String],
    home: PathBuf,
    homes: &Homes,
) -> Result<Found, String> {
    let config = read_json(&home.join("config.json"))
        .or_else(|| read_json(&home.join("config.json.bak")))
        .ok_or("Americas Launcher's config.json could not be read.")?;
    let chosen = read_json(&home.join("launch-options.json")).unwrap_or_default();
    let al = Source {
        data_home: home.parent().unwrap_or(&home).to_path_buf(),
        home: home.clone(),
        config,
        options: chosen["runners"].clone(),
        homes,
    };
    let mut found = Found {
        home,
        game: al.path("GameFolder").filter(|game| game.is_dir()),
        ..Found::default()
    };
    for (theirs, ours) in PORTS {
        let Some(recipe) = ids
            .iter()
            .any(|id| id.eq_ignore_ascii_case(ours))
            .then(|| store::recipe_for_id(catalog, ours))
            .flatten()
        else {
            continue;
        };
        if let Some(mut port) = al.port(theirs, ours, &recipe) {
            port.name = saves_ops::port_name(catalog, ours);
            port.in_use = store::own_copy(settings, ours)
                .is_some_and(|own| saves_ops::same_path(&own.folder, &port.folder))
                && store::state_path(local_root, settings, ours).is_file();
            found.ports.push(port);
        }
    }
    for folder in ["sources", "releases"] {
        let root = al
            .path("CustomRunnersDir")
            .unwrap_or_else(|| al.home.clone());
        for entry in fs::read_dir(root.join(folder))
            .into_iter()
            .flatten()
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.path().is_dir()
                && !PORTS.iter().any(|(id, _)| name.eq_ignore_ascii_case(id))
                && !found.others.contains(&name)
            {
                found.others.push(name);
            }
        }
    }
    Ok(found)
}

struct Source<'a> {
    home: PathBuf,
    data_home: PathBuf,
    config: Value,
    options: Value,
    homes: &'a Homes,
}

impl Source<'_> {
    fn path(&self, key: &str) -> Option<PathBuf> {
        let text = self.config[key].as_str()?.trim().trim_matches('"');
        (!text.is_empty()).then(|| PathBuf::from(text))
    }

    /// A value of one of its lists by port, such as `Resolution`.
    fn of<'v>(&self, list: &'v Value, id: &str) -> Option<&'v Value> {
        list.as_object()?
            .iter()
            .find_map(|(key, value)| key.eq_ignore_ascii_case(id).then_some(value))
    }

    fn vodka_install(&self) -> PathBuf {
        self.path("VodkaInstallDir")
            .unwrap_or_else(|| self.homes.local.join("vodka"))
    }

    /// Where a port can be, the copy it starts first.
    fn places(&self, id: &str) -> Vec<PathBuf> {
        let local = &self.homes.local;
        let built = self
            .path("CustomRunnersDir")
            .unwrap_or_else(|| self.home.clone())
            .join("sources")
            .join(id);
        let mut places = match id {
            "vodka" => {
                let release = self.vodka_install();
                let note = fs::read_to_string(release.join(".al-release.txt")).unwrap_or_default();
                // A later build from source is the one it starts.
                if note.lines().any(|line| line.trim() == "active=0") {
                    vec![built, release]
                } else {
                    vec![release, built]
                }
            }
            "vodka-rdna" => vec![built],
            "vodka-continued" => vec![
                self.path("VodkaContinuedDir")
                    .unwrap_or_else(|| local.join("vodka-continued")),
            ],
            "tequila" => vec![local.join("tequila-n")],
            "coroq" => vec![local.join("coroq")],
            "victory-bogdy" => vec![local.join("VIctoryBogdy")],
            "lmb" => vec![local.join("larp-more-better")],
            "cnf-amd" => vec![
                self.path("CnfAmdFolder")
                    .unwrap_or_else(|| self.data_home.join("CNF-Larp-AMD")),
            ],
            "minixs" => vec![self.path("MiniXsLinkedDir").unwrap_or_else(|| {
                self.path("MiniXsFolder")
                    .unwrap_or_else(|| local.clone())
                    .join("minixs")
            })],
            "darner" => ["DarnerFolder", "NvidiaFolder", "GameFolder"]
                .iter()
                .filter_map(|key| self.path(key))
                .collect(),
            _ => Vec::new(),
        };
        if let Some(program) = self
            .of(&self.config["LinkedRunners"], id)
            .and_then(Value::as_str)
        {
            // Its exe can sit in target/release of the port's folder.
            let program = Path::new(program.trim());
            places.splice(
                0..0,
                program
                    .ancestors()
                    .skip(1)
                    .take(3)
                    .filter(|folder| folder.parent().is_some())
                    .map(Path::to_path_buf),
            );
        }
        places.retain(|place| place.is_absolute() && place.is_dir());
        places
    }

    fn port(&self, id: &str, ours: &str, recipe: &Recipe) -> Option<Port> {
        let (folder, program) = self
            .places(id)
            .iter()
            .find_map(|place| own_ports::find_in(place, recipe))?;
        let near = program.parent().unwrap_or(&folder).to_path_buf();
        let local = &self.homes.local;

        // The data and cache folders, and whether it passes them to the port itself.
        let (data, cache, told) = match id {
            "vodka" => {
                let moved = self.path("VodkaRoot");
                let root = moved.clone().unwrap_or_else(|| self.vodka_install());
                let old = self.data_home.join("larp").join("data");
                let data = root.join("data");
                // Until a release moved them, the saves are in the older folder.
                let data = if moved.is_none() && !data.exists() && old.is_dir() {
                    old
                } else {
                    data
                };
                (data, Some(root.join("cache")), true)
            }
            "vodka-rdna" => {
                let root = self.homes.roaming.join("app.vglalala.vodka-rdna");
                (root.join("data"), Some(root.join("cache")), true)
            }
            "vodka-continued" | "tequila" | "minixs" => {
                (folder.join("data"), Some(folder.join("cache")), true)
            }
            "victory-bogdy" => {
                let root = local.join("VIctoryBogdy");
                (root.join("data"), Some(root.join("bogdy-cache")), false)
            }
            "darner" => {
                let home = darner_home(&local.join("darner"), &folder);
                (home.join("data"), None, false)
            }
            _ => (folder.join("data"), Some(folder.join("cache")), false),
        };

        let mut env: BTreeMap<String, Option<String>> = BTreeMap::new();
        let mut set = |key: &str, value: String| {
            env.insert(key.to_owned(), Some(value));
        };
        let text = |path: PathBuf| path.to_string_lossy().into_owned();
        let larp = matches!(id, "vodka" | "vodka-rdna" | "vodka-continued" | "tequila");
        if larp {
            if self.config["UseRecommended"].as_bool() != Some(false) || id == "tequila" {
                for (key, file) in [
                    ("LARP_DLSS_PATH", "dlss"),
                    ("LARP_FSR_PATH", "fsr"),
                    ("LARP_XESS_PATH", "xess"),
                    ("LARP_STREAMLINE_DIR", "streamline"),
                    ("LARP_MFG_UNLOCKER", "mfg/MFGUnlocker.dll"),
                ] {
                    let path = file
                        .split('/')
                        .fold(near.clone(), |path, part| path.join(part));
                    // vodka-rdna has no unlocker of its own.
                    if path.exists() && (id != "vodka-rdna" || key != "LARP_MFG_UNLOCKER") {
                        set(key, text(path));
                    }
                }
            }
            set("LARP_LAZY_PIPELINES", "0".to_owned());
            let mods = match id {
                "vodka" => self.vodka_install().join("mods"),
                "vodka-rdna" => self
                    .homes
                    .roaming
                    .join("app.vglalala.vodka-rdna")
                    .join("mods"),
                _ => folder.join("mods"),
            };
            if mods != near.join("mods") {
                set("LARP_MODS_DIR", text(mods));
            }
        }
        if larp && id != "tequila" {
            set("LARP_DSTORAGE_CACHE_GB", "256".to_owned());
        }
        if id == "minixs" {
            set("VICTORY_HOME", text(folder.clone()));
        }

        let resolution = |set: &mut dyn FnMut(&str, String), size: &str| {
            let sides: Vec<f64> = size
                .split('x')
                .filter_map(|side| side.parse().ok())
                .collect();
            if size == "ultrawide" {
                set("LARP_ULTRAWIDE", "1".to_owned());
            } else if let [width, height] = sides[..] {
                set("LARP_RESOLUTION", size.to_owned());
                if height > 0.0 && width / height > 2.0 {
                    set("LARP_ULTRAWIDE", "1".to_owned());
                }
            }
        };

        let mut args = String::new();
        let mut options = 0;
        let mut series_x = None;
        match id {
            "vodka" | "vodka-continued" | "vodka-rdna" => {
                let console = self
                    .of(&self.config["ConsoleMode"], id)
                    .and_then(Value::as_str);
                series_x = Some(matches!(console, Some("x" | "pro")));
                options += usize::from(console.is_some());
                if let Some(size) = self
                    .of(&self.config["Resolution"], id)
                    .and_then(Value::as_str)
                    .filter(|size| *size != "default")
                {
                    resolution(&mut set, size);
                    options += 1;
                }
            }
            "tequila" => {
                let state = read_json(&folder.join("tequila.json")).unwrap_or_default();
                let on = |key: &str, usual: bool| state[key].as_bool().unwrap_or(usual);
                options += state.as_object().map_or(0, |state| {
                    state
                        .keys()
                        .filter(|key| !matches!(key.as_str(), "Tag" | "Channel"))
                        .count()
                });
                // Not written down: the port's own rule by graphics memory, which is ours too.
                series_x = state["SeriesS"].as_bool().map(|small| !small);
                for (key, value) in [
                    ("LARP_RT", "hardware"),
                    ("LARP_MIP_BIAS", "stable"),
                    ("LARP_SUBRENDER_WORKERS", "auto"),
                    ("LARP_DS_SPEAKER", "0"),
                    (
                        "LARP_ENGINE",
                        if on("Native", false) {
                            "native"
                        } else {
                            "classic"
                        },
                    ),
                    (
                        "LARP_PERF_OVERLAY",
                        if on("PerfOverlay", false) { "1" } else { "0" },
                    ),
                    (
                        "LARP_WEATHER_FIX",
                        if on("WeatherFix", true) { "1" } else { "0" },
                    ),
                ] {
                    set(key, value.to_owned());
                }
                if on("Vsync", false) {
                    set("LARP_VSYNC", "1".to_owned());
                }
                if on("Trophies", true) {
                    set("LARP_ACHIEVEMENTS", "1".to_owned());
                }
                resolution(&mut set, state["Resolution"].as_str().unwrap_or("default"));
                if on("SkipIntro", true) {
                    args.push_str("-skipToIIS");
                }
                for (key, name) in [
                    ("LARP_DLSS_INT8_DIR", "dlss-int8"),
                    ("LARP_SHADER_REPLACE", "shader-replace"),
                    ("LARP_MNK_BINDINGS", "bindings.ini"),
                ] {
                    if folder.join(name).exists() {
                        set(key, text(folder.join(name)));
                    }
                }
                let picture =
                    fs::read_to_string(data.join(TITLE).join("settings.ini")).unwrap_or_default();
                let picture = |key: &str| {
                    picture
                        .lines()
                        .filter_map(|line| line.split_once('='))
                        .find(|(name, _)| name.trim() == key)
                        .map(|(_, value)| value.trim().to_owned())
                };
                if picture("frame_generator").as_deref() == Some("xess")
                    && let Some(times) = picture("frame_generation")
                    && matches!(times.as_str(), "2x" | "3x" | "4x")
                {
                    set("LARP_XESS_FG", times[..1].to_owned());
                    env.remove("LARP_MFG_UNLOCKER");
                }
            }
            "cnf-amd" => {
                let console = self.config["OneClickCnfConsole"].as_str().unwrap_or("");
                series_x = Some(console == "x");
                options += usize::from(!console.is_empty());
            }
            "minixs" => {
                let state = read_json(&folder.join("minixs.json")).unwrap_or_default();
                series_x = Some(state["SeriesS"].as_bool() == Some(false));
                options += usize::from(state["SeriesS"].is_boolean());
                set("MINIXS_FPS", "60".to_owned());
                args.push_str("--dlss quality");
            }
            _ => {}
        }

        // What the player set for this port comes last and wins.
        if let Some(own) = self.of(&self.options, id) {
            for (key, value) in own["env"].as_object().into_iter().flatten() {
                let Some(value) = value.as_str().map(|value| self.filled(value, &folder)) else {
                    continue;
                };
                env.retain(|name, _| !name.eq_ignore_ascii_case(key));
                env.insert(key.clone(), Some(value).filter(|value| !value.is_empty()));
                options += 1;
            }
            let extra = own["extraArgs"].as_str().unwrap_or("").trim();
            if !extra.is_empty() {
                args = format!("{args} {extra}").trim().to_owned();
                options += 1;
            }
        }

        let mut picked = |keys: [&str; 2]| {
            keys.into_iter()
                .find_map(|key| env.remove(key).flatten())
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
        };
        let own_data = picked(["LARP_DATA_DIR", "VICTORY_DATA_DIR"]);
        let own_cache = picked(["LARP_CACHE_DIR", "VICTORY_CACHE_DIR"]);
        let tells_data = told || own_data.is_some();
        let tells_cache = told || own_cache.is_some();
        let data = own_data.unwrap_or(data);
        let cache = own_cache.or(cache);
        if tells_cache && let Some(cache) = &cache {
            let key = if id == "minixs" {
                "VICTORY_CACHE_DIR"
            } else {
                "LARP_CACHE_DIR"
            };
            env.insert(key.to_owned(), Some(cache.to_string_lossy().into_owned()));
        }
        let saves = data.join(TITLE).join("saves");
        Some(Port {
            port_id: ours.to_owned(),
            name: String::new(),
            save_files: saves_ops::collect_files(&saves).map_or(0, |files| files.len()),
            cache_bytes: cache.as_deref().map_or(0, crate::cache::dir_size),
            cache: cache.filter(|cache| cache.is_dir()),
            folder,
            saves,
            options,
            in_use: false,
            env,
            args,
            series_x,
            tells_data,
        })
    }

    /// Fills in the placeholders its option values can hold.
    fn filled(&self, value: &str, folder: &Path) -> String {
        let game = self.path("GameFolder").unwrap_or_default();
        let program = self.path("GameExe").unwrap_or_default();
        let value = value
            .replace("{sourceDir}", &folder.to_string_lossy())
            .replace("{gameFolder}", &game.to_string_lossy())
            .replace("{gameExe}", &program.to_string_lossy());
        let Some((before, rest)) = value.split_once("{file:") else {
            return value;
        };
        let Some((name, after)) = rest.split_once('}') else {
            return value.clone();
        };
        // Only a small file of the port itself.
        let inside = Path::new(name.trim())
            .components()
            .all(|part| matches!(part, std::path::Component::Normal(_)));
        let file = folder.join(name.trim());
        match fs::metadata(&file) {
            Ok(meta) if inside && meta.len() <= 32 * 1024 => format!(
                "{before}{}{after}",
                fs::read_to_string(&file).unwrap_or_default().trim()
            ),
            _ => String::new(),
        }
    }
}

/// Darner remembers a home the player moved it to in `folders.txt` of the usual one.
fn darner_home(usual: &Path, folder: &Path) -> PathBuf {
    fs::read_to_string(usual.join("folders.txt"))
        .unwrap_or_default()
        .lines()
        .find_map(|line| line.trim().strip_prefix("DARNER_HOME="))
        .map(|home| home.trim().trim_matches('"'))
        .filter(|home| !home.is_empty())
        .map_or_else(|| usual.to_path_buf(), |home| folder.join(home))
}

/// What an import stores for a port: its options, more variables and more arguments.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Choices {
    pub options: Map<String, Value>,
    pub env: BTreeMap<String, String>,
    pub args: String,
}

impl Choices {
    pub fn turn(&mut self, flag: &FlagSpec, value: Option<&str>) {
        let key = flag.key.trim();
        self.options.insert(key.to_owned(), json!("1"));
        if let Some(value) = value {
            self.options.insert(format!("{key}:value"), json!(value));
        }
    }
}

/// An on/off option, as opposed to one that holds a value.
fn is_toggle(flag: &FlagSpec) -> bool {
    flag.value == json!("1") && flag.extra.get("choices").is_none()
}

pub(crate) fn translate(
    env: &BTreeMap<String, Option<String>>,
    words: &[String],
    series_x: Option<bool>,
    flags: &[FlagSpec],
) -> Choices {
    let mut to = Choices::default();
    to.options.insert(install::EXACT_KEY.to_owned(), json!("1"));
    let named = |name: &str| {
        flags
            .iter()
            .find(|flag| flag.key.trim().eq_ignore_ascii_case(name))
    };

    let (runner, game) = match words.iter().position(|word| word == "--") {
        Some(at) => (&words[..at], &words[at + 1..]),
        None => (words, &[][..]),
    };
    let skip = words.iter().any(|word| word == "-skipToIIS");
    let mut left: Vec<String> = Vec::new();
    let mut runner = runner
        .iter()
        .filter(|word| *word != "-skipToIIS")
        .peekable();

    if let Some(large) = series_x {
        let on = |to: &mut Choices, name: &str, on: bool| {
            if on {
                if let Some(flag) = named(name) {
                    to.turn(flag, None);
                }
            } else {
                to.options.insert(name.to_owned(), json!("0"));
            }
        };
        if named("VODKA_PROFILE").is_some() {
            on(&mut to, "VODKA_PROFILE", !large);
        } else if named("CNF_AMD_PROFILE").is_some() {
            on(&mut to, "CNF_AMD_PROFILE", large);
        } else if named("MINIXS_SERIES_X").is_some() {
            on(&mut to, "MINIXS_SERIES_X", large);
        } else {
            let model = if large { "series-x" } else { "series-s" };
            match named("--console") {
                Some(flag) => to.turn(flag, Some(model)),
                None => left.extend(["--console".to_owned(), model.to_owned()]),
            }
        }
    }

    for (key, value) in env {
        let Some(value) = value else { continue };
        match named(key) {
            Some(flag) if is_toggle(flag) && value == "0" => {
                to.options.insert(flag.key.trim().to_owned(), json!("0"));
            }
            Some(flag) if is_toggle(flag) && value == "1" => to.turn(flag, None),
            Some(flag) => to.turn(flag, Some(value)),
            None => {
                to.env.insert(key.clone(), value.clone());
            }
        }
    }

    while let Some(word) = runner.next() {
        let (name, joined) = match word.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (word.as_str(), None),
        };
        let flag = flags.iter().find(|flag| {
            let key = flag.key.trim();
            key == name || key.strip_suffix(" {value}") == Some(name)
        });
        match flag {
            Some(flag) if flag.kind.eq_ignore_ascii_case("Switch") && joined.is_none() => {
                to.turn(flag, None);
            }
            Some(flag) if flag.kind.eq_ignore_ascii_case("Value") => {
                match joined.or_else(|| runner.next().cloned()) {
                    Some(value) => to.turn(flag, Some(&value)),
                    None => left.push(word.clone()),
                }
            }
            _ => left.push(word.clone()),
        }
    }
    let mut after: Vec<String> = game
        .iter()
        .filter(|word| *word != "-skipToIIS")
        .cloned()
        .collect();
    if skip {
        let intro = named("-- -skipToIIS").filter(|_| left.is_empty());
        let variable = flags
            .iter()
            .find(|flag| flag.key.trim().ends_with("_SKIP_INTRO"));
        match intro.or(variable) {
            Some(flag) => to.turn(flag, None),
            None => after.insert(0, "-skipToIIS".to_owned()),
        }
    }
    if !after.is_empty() && !to.options.contains_key("-- -skipToIIS") {
        left.push("--".to_owned());
    }
    left.append(&mut after);
    to.args = left
        .iter()
        .map(|word| install::quote_arg(word))
        .collect::<Vec<_>>()
        .join(" ");
    to
}

/// Replaces the options of a port. What the player had is kept as the preset `before_name`.
pub(crate) fn store_choices(
    local_root: &Path,
    settings: &Settings,
    id: &str,
    choices: Choices,
    before_name: &str,
) -> Result<(), String> {
    let before = store::load_options(local_root, settings, id);
    let mut prefs = store::load_prefs(local_root, settings, id);
    // Importing twice must not replace the player's own choices with the first import.
    let own = !before.contains_key(install::EXACT_KEY)
        && (!before.is_empty() || !prefs.env.is_empty() || !prefs.args.trim().is_empty());
    if own {
        prefs
            .presets
            .retain(|preset| preset["name"].as_str() != Some(before_name));
        prefs.presets.push(json!({
            "name": before_name,
            "args": prefs.args.clone(),
            "env": prefs.env.clone(),
            "options": before,
        }));
    }
    prefs.active_preset.clear();
    prefs.env = choices.env;
    prefs.args = choices.args;
    store::save_prefs(local_root, settings, id, &prefs).map_err(|error| error.to_string())?;
    store::save_options(local_root, settings, id, &choices.options)
        .map_err(|error| error.to_string())
}

/// Makes ViceLauncher start a port exactly as AmericasLauncher does.
pub fn import(
    local_root: &Path,
    settings: &Settings,
    catalog: &Catalog,
    found: &Found,
    port: &Port,
) -> Result<Settings, String> {
    let id = port.port_id.as_str();
    let recipe =
        store::recipe_for_id(catalog, id).ok_or("ViceLauncher does not know this port.")?;
    let mut settings = settings.clone();
    // First, because the ports folder can depend on it.
    if settings.game_folder().is_none()
        && let Some(game) = &found.game
    {
        settings = store::set_setting(local_root, "gameFolder", json!(game.to_string_lossy()))
            .map_err(|error| error.to_string())?;
        own_ports::restore(local_root, &settings, catalog);
    }
    let (settings, ready) =
        own_ports::use_folder(local_root, &settings, id, &recipe, &port.folder)?;
    if !ready {
        return Err(format!("{} is not in its folder any more.", port.name));
    }

    let flags = store::effective_flags(local_root, &settings, id, &recipe);
    let words = install::split_command_line(&port.args);
    let mut choices = translate(&port.env, &words, port.series_x, &flags);
    // The one cache folder for all ports would send it away from the cache it has.
    if let Some(cache) = &port.cache
        && !port.env.contains_key("LARP_CACHE_DIR")
        && settings.string("cacheFolder").is_some()
    {
        let cache = cache.to_string_lossy().into_owned();
        choices.env.insert("LARP_CACHE_DIR".to_owned(), cache);
    }
    store_choices(local_root, &settings, id, choices, BEFORE)?;

    let settings = saves_ops::set_save_folder(local_root, catalog, id, None)?;
    let usual = saves_ops::save_dir(local_root, &settings, catalog, id);
    if !port.tells_data && saves_ops::same_path(&usual, &port.saves) {
        return Ok(settings);
    }
    saves_ops::set_save_folder(local_root, catalog, id, Some(&port.saves.to_string_lossy()))?;
    // The player asked for these saves, so there is no question left about others.
    saves_ops::set_asked_about_saves(local_root, id, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::AssetLayout;

    struct Temp(PathBuf);
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn catalog() -> Catalog {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap();
        crate::catalog::load_catalog(&AssetLayout::from_root(repo)).unwrap()
    }

    /// Every file below a folder with what is in it.
    fn contents(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        saves_ops::collect_files(root)
            .unwrap()
            .into_iter()
            .map(|(_, path)| (path.clone(), fs::read(path).unwrap()))
            .collect()
    }

    struct Pc {
        _temp: Temp,
        local: PathBuf,
        homes: Homes,
        game: PathBuf,
        settings: Settings,
    }

    /// A PC with AmericasLauncher and its ports, laid out as it lays them out itself.
    fn pc(name: &str) -> Pc {
        let root = std::env::temp_dir().join(format!("vl-al-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let homes = Homes {
            local: root.join("Local"),
            roaming: root.join("Roaming"),
        };
        let (game, home) = (root.join("Game"), homes.local.join(FOLDER));
        write(&game.join("game_scarlett_master.exe"), "game");
        write(&game.join("darner.exe"), "x");
        let at = |path: &str| homes.local.join(path);
        for program in [
            "vodka/vodka.exe",
            "vodka/dlss/nvngx_dlss.dll",
            "vodka/mfg/MFGUnlocker.dll",
            "vodka-continued/vodka-continued.exe",
            "tequila-n/tequila.exe",
            "larp-more-better/larp-launcher.exe",
            "CNF-Larp-AMD/bin/larp.exe",
            "minixs/MiniXS.exe",
            "coroq/native/coroq-engine.exe",
            "VIctoryBogdy/victory-amd.exe",
            "AmericasLauncher/sources/vodka-rdna/target/release/vodka.exe",
            "AmericasLauncher/sources/sandbar/target/release/victory.exe",
        ] {
            write(&at(program), "x");
        }
        for owner in [
            "vodka",
            "vodka-continued",
            "tequila-n",
            "larp-more-better",
            "CNF-Larp-AMD",
            "minixs",
            "coroq",
            "VIctoryBogdy",
        ] {
            write(
                &at(owner).join("data").join(TITLE).join("saves/SGTA50000"),
                owner,
            );
            write(&at(owner).join("cache/shaders/a.bin"), "12345");
        }
        let rdna = homes.roaming.join("app.vglalala.vodka-rdna");
        write(
            &rdna.join("data").join(TITLE).join("saves/SGTA50000"),
            "rdna",
        );
        let moved = root.join("Moved");
        write(
            &at("darner/folders.txt"),
            &format!("DARNER_HOME={}\n", moved.display()),
        );
        write(
            &moved.join("data").join(TITLE).join("saves/SGTA50000"),
            "darner",
        );
        write(
            &at("tequila-n/tequila.json"),
            r#"{"SeriesS":true,"Resolution":"3440x1440","SkipIntro":true,"Vsync":true,"WeatherFix":false}"#,
        );
        write(&at("minixs/minixs.json"), r#"{"SeriesS":false}"#);
        write(
            &home.join("config.json"),
            &json!({
                "GameFolder": game, "GameExe": game.join("game_scarlett_master.exe"),
                "ConsoleMode": {"vodka": "x", "vodka-rdna": "s"},
                "Resolution": {"vodka": "2560x1440", "vodka-continued": "default"},
                "LinkedRunners": {}, "UseRecommended": true, "OneClickCnfConsole": "x",
                "CustomRunnersDir": "", "VodkaRoot": "", "VodkaInstallDir": "",
            })
            .to_string(),
        );
        write(
            &home.join("launch-options.json"),
            &json!({"runners": {
                "vodka": {
                    "env": {
                        "LARP_OWNED": "both", "LARP_RAIN_FIX": "1", "LARP_DSTORAGE_WORKERS": "6",
                        "LARP_WEATHER_FIX": "0", "LARP_LAZY_PIPELINES": "",
                        "MY_OWN": "{sourceDir}\\x",
                    },
                    "extraArgs": "-skipToIIS --card-budget 8000",
                },
                "vodka-continued": {"env": {}, "extraArgs": "--something new -- -skipToIIS -foo"},
            }})
            .to_string(),
        );
        let local = root.join("ViceLauncher");
        fs::create_dir_all(&local).unwrap();
        let settings = Settings::parse(
            &json!({"workspaceRoot": root.join("ports"), "cacheFolder": root.join("one-cache")})
                .to_string(),
        )
        .unwrap();
        store::save_settings(&local, &settings).unwrap();
        Pc {
            _temp: Temp(root),
            local,
            homes,
            game,
            settings,
        }
    }

    fn ids() -> Vec<String> {
        PORTS.iter().map(|(_, id)| (*id).to_owned()).collect()
    }

    #[test]
    fn a_port_starts_with_the_same_saves_cache_and_options() {
        let pc = pc("import");
        let catalog = catalog();
        let home = pc.homes.local.join(FOLDER);
        // Something chosen in ViceLauncher before.
        store::save_options(
            &pc.local,
            &pc.settings,
            "vodka",
            json!({"LARP_VSYNC": "1"}).as_object().unwrap(),
        )
        .unwrap();
        let before = contents(&pc.homes.local);
        let look = |settings: &Settings| {
            read_in(
                &pc.local,
                settings,
                &catalog,
                &ids(),
                home.clone(),
                &pc.homes,
            )
            .unwrap()
        };
        let found = look(&pc.settings);
        let names: Vec<&str> = found
            .ports
            .iter()
            .map(|port| port.port_id.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "vodka",
                "vodka-continued",
                "vodka-rdna",
                "recompdev-tequila",
                "coroq",
                "darner",
                "victory-bogdy",
                "larp-more-better",
                "cnf-amd",
                "minixs"
            ]
        );
        assert_eq!(found.others, ["sandbar"]);
        assert!(
            found
                .ports
                .iter()
                .all(|port| port.save_files == 1 && !port.in_use)
        );
        assert_eq!(found.ports[0].cache_bytes, 5);
        assert_eq!(found.ports[0].options, 9);

        let mut settings = pc.settings.clone();
        for port in &found.ports {
            settings = import(&pc.local, &settings, &catalog, &found, port)
                .unwrap_or_else(|error| panic!("{}: {error}", port.port_id));
        }
        assert_eq!(settings.game_folder(), Some(&*pc.game.to_string_lossy()));
        assert!(look(&settings).ports.iter().all(|port| port.in_use));
        for port in &found.ports {
            let saves = saves_ops::save_dir(&pc.local, &settings, &catalog, &port.port_id);
            assert!(
                saves_ops::same_path(&saves, &port.saves),
                "{}: {saves:?}",
                port.port_id
            );
        }
        // Only the small start files are new, and nothing it had was touched.
        let after = contents(&pc.homes.local);
        for (path, text) in &before {
            assert_eq!(after.get(path), Some(text), "{}", path.display());
        }
        for path in after.keys().filter(|path| !before.contains_key(*path)) {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            assert!(
                name.starts_with("run-vicelauncher.") || name == "game-dir.txt",
                "{name}"
            );
        }

        let starts = |id: &str| {
            install::what_starts(&pc.local, &settings, &catalog, id, "C:\\Game\\g.exe").unwrap()
        };
        let folder = |path: &str| pc.homes.local.join(path).to_string_lossy().into_owned();
        let has = |env: &BTreeMap<String, String>, key: &str, value: &str| {
            assert_eq!(env.get(key).map(String::as_str), Some(value), "{key}");
        };

        let (args, env) = starts("vodka");
        assert_eq!(args, "\"C:\\Game\\g.exe\" --card-budget 8000 -- -skipToIIS");
        has(
            &env,
            "LARP_CACHE_DIR",
            &folder("vodka").clone().add_leaf("cache"),
        );
        has(&env, "LARP_DATA_DIR", &folder("vodka").add_leaf("data"));
        has(&env, "LARP_DLSS_PATH", &folder("vodka").add_leaf("dlss"));
        has(&env, "LARP_OWNED", "both");
        has(&env, "LARP_RAIN_FIX", "1");
        has(&env, "LARP_DSTORAGE_WORKERS", "6");
        has(&env, "LARP_DSTORAGE_CACHE_GB", "256");
        has(&env, "LARP_RESOLUTION", "2560x1440");
        has(&env, "MY_OWN", &format!("{}\\x", folder("vodka")));
        for gone in [
            "LARP_VSYNC",
            "LARP_WEATHER_FIX",
            "LARP_LAZY_PIPELINES",
            "VODKA_PROFILE",
        ] {
            assert!(!env.contains_key(gone), "{gone}");
        }
        let prefs = store::load_prefs(&pc.local, &settings, "vodka");
        assert_eq!(prefs.presets.len(), 1);
        assert_eq!(prefs.presets[0]["options"]["LARP_VSYNC"], "1");

        // An argument ViceLauncher does not know has to come before the game's own.
        let (args, _) = starts("vodka-continued");
        assert_eq!(
            args,
            "run \"C:\\Game\\g.exe\" --execute --console series-s --something new -- -skipToIIS -foo"
        );
        let (args, env) = starts("recompdev-tequila");
        assert_eq!(
            args,
            "run \"C:\\Game\\g.exe\" --execute --console series-s -- -skipToIIS"
        );
        has(&env, "LARP_RESOLUTION", "3440x1440");
        has(&env, "LARP_ULTRAWIDE", "1");
        has(&env, "LARP_VSYNC", "1");
        has(
            &env,
            "LARP_CACHE_DIR",
            &folder("tequila-n").add_leaf("cache"),
        );

        let (args, env) = starts("vodka-rdna");
        assert_eq!(args, "run \"C:\\Game\\g.exe\" --execute --console series-s");
        has(
            &env,
            "LARP_CACHE_DIR",
            &pc.homes
                .roaming
                .join("app.vglalala.vodka-rdna")
                .join("cache")
                .to_string_lossy(),
        );
        // Not set there, so the port decides itself.
        assert!(!env.contains_key("LARP_REFLEX"));

        let (args, env) = starts("minixs");
        assert!(args.ends_with("--dlss quality"), "{args}");
        has(&env, "MINIXS_SERIES_X", "1");
        has(&env, "VICTORY_DATA_DIR", &folder("minixs").add_leaf("data"));
        has(
            &env,
            "VICTORY_CACHE_DIR",
            &folder("minixs").add_leaf("cache"),
        );

        let (_, env) = starts("larp-more-better");
        assert!(
            !env.keys()
                .any(|key| key.starts_with("LARP_") && key != "LARP_CACHE_DIR"),
            "{env:?}"
        );
        assert_eq!(starts("cnf-amd").1.get("CNF_AMD_PROFILE").unwrap(), "x");
        assert!(starts("darner").1.contains_key("DARNER_DATA_DIR"));

        // It has no word for its cache, but the folder for all ports must not move it.
        let (_, env) = starts("coroq");
        has(&env, "LARP_CACHE_DIR", &folder("coroq").add_leaf("cache"));
        has(&env, "COROQ_DATA_DIR", &folder("coroq").add_leaf("data"));
        let (_, env) = starts("victory-bogdy");
        let data = folder("VIctoryBogdy").add_leaf("data");
        has(&env, "BOGDY_DATA_DIR", &data);

        // A second import keeps the choices from before the first one.
        import(&pc.local, &settings, &catalog, &found, &found.ports[0]).unwrap();
        let prefs = store::load_prefs(&pc.local, &settings, "vodka");
        assert_eq!(prefs.presets[0]["options"]["LARP_VSYNC"], "1");
    }

    trait AddLeaf {
        fn add_leaf(&self, leaf: &str) -> String;
    }
    impl AddLeaf for String {
        fn add_leaf(&self, leaf: &str) -> String {
            Path::new(self).join(leaf).to_string_lossy().into_owned()
        }
    }

    #[test]
    fn moved_folders_linked_programs_and_portable_copies_are_followed() {
        let pc = pc("moved");
        let root = pc.homes.local.parent().unwrap().to_path_buf();
        let home = pc.homes.local.join(FOLDER);
        for place in [home.clone(), pc.homes.local.clone(), home.join("sources")] {
            assert_eq!(home_in(&place), Some(home.clone()), "{}", place.display());
        }
        assert_eq!(home_in(&pc.game), None);
        let portable = root.join("App/LauncherData").join(FOLDER);
        write(&portable.join("config.json"), "{}");
        assert_eq!(home_in(&root.join("App")), Some(portable));

        write(&root.join("Mine/target/release/vodka.exe"), "x");
        write(&root.join("Data/data").join(TITLE).join("saves/one"), "x");
        write(
            &home.join("config.json"),
            &json!({
                "LinkedRunners": {"Vodka": root.join("Mine/target/release/vodka.exe")},
                "VodkaRoot": root.join("Data"),
            })
            .to_string(),
        );
        let look = || {
            read_in(
                &pc.local,
                &pc.settings,
                &catalog(),
                &ids(),
                home.clone(),
                &pc.homes,
            )
            .unwrap()
        };
        let vodka = look().ports.remove(0);
        assert_eq!(vodka.folder, root.join("Mine/target/release"));
        assert_eq!(
            vodka.saves,
            root.join("Data/data").join(TITLE).join("saves")
        );
        assert_eq!(vodka.save_files, 1);

        // A damaged file is not half read.
        write(&home.join("config.json"), "{ \"VodkaRoot\": ");
        let bad = read_in(&pc.local, &pc.settings, &catalog(), &ids(), home, &pc.homes);
        assert!(bad.is_err());
    }
}
