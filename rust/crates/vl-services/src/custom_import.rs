//! Takes over a port from folders the player picks one by one: its program, saves, cache and the
//! options of a start script. Everything stays where it is.

use crate::catalog::Catalog;
use crate::{americas, install, own_ports, saves_ops, store};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use vl_core::recipe::Recipe;
use vl_core::settings::Settings;

/// The preset that keeps what was chosen in ViceLauncher before an import.
pub const BEFORE: &str = "Before custom import";
const LARGEST_SCRIPT: u64 = 256 * 1024;

/// What to take over. What is `None` stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Custom {
    pub port_id: String,
    pub folder: Option<PathBuf>,
    pub saves: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub options: Option<Script>,
}

/// The options of a start script, or of text the player typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Script {
    pub env: BTreeMap<String, String>,
    /// The words after the program.
    pub args: Vec<String>,
    /// Lines that are not options, so the player can see what is left out.
    pub left_out: Vec<String>,
}

/// The saves folder for a folder the player picked: that one, or the one a data or port folder has.
pub fn saves_in(picked: &Path) -> Option<PathBuf> {
    let title = Path::new(americas::TITLE).join("saves");
    [
        picked.to_path_buf(),
        picked.join("saves"),
        picked.join(&title),
        picked.join("data").join(&title),
    ]
    .into_iter()
    .find(|saves| saves.is_dir() && saves_ops::data_folder(saves).is_some())
}

/// The cache of a port that keeps it next to its program.
pub fn cache_in(folder: &Path) -> Option<PathBuf> {
    Some(folder.join("cache")).filter(|cache| cache.is_dir())
}

/// The variable that makes a port use another cache folder.
pub fn cache_env(port_id: &str, recipe: &Recipe) -> Option<String> {
    match port_id {
        // Its start script does not pass that one on.
        "larp-more-better" => None,
        "cnf-amd" => Some("LARP_CACHE_DIR".to_owned()),
        _ => saves_ops::data_env(recipe)?
            .strip_suffix("_DATA_DIR")
            .map(|family| format!("{family}_CACHE_DIR")),
    }
}

pub fn read_script(file: &Path) -> Result<Script, String> {
    let failed = |error: std::io::Error| format!("{}: {error}", file.display());
    if std::fs::metadata(file).map_err(failed)?.len() > LARGEST_SCRIPT {
        return Err("That file is too large to be a start script.".to_owned());
    }
    let text = std::fs::read(file).map_err(failed)?;
    parse(&String::from_utf8_lossy(&text), file.parent())
}

fn assignment(word: &str) -> Option<(&str, &str)> {
    let (name, value) = word.split_once('=')?;
    let mut letters = name.chars();
    let starts = letters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_');
    (starts && letters.all(|letter| letter.is_ascii_alphanumeric() || letter == '_'))
        .then_some((name, value))
}

fn is_program(word: &str) -> bool {
    let word = word.to_ascii_lowercase();
    word.ends_with(".exe") || word == "%command%"
}

/// Takes `word` off the start of a line, whatever its case.
fn after<'a>(line: &'a str, word: &str) -> Option<&'a str> {
    let head = line.get(..word.len())?;
    head.eq_ignore_ascii_case(word)
        .then(|| line[word.len()..].trim_start())
}

/// Reads batch, PowerShell and shell scripts, Steam launch options, and plain NAME=value lines.
/// `folder` is the one the script is in.
pub fn parse(text: &str, folder: Option<&Path>) -> Result<Script, String> {
    let text = text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace("^\n", " ")
        .replace("`\n", " ");
    let mut script = Script::default();
    // Every variable, also those that only build the others.
    let mut known: BTreeMap<String, String> = BTreeMap::new();
    if let Some(folder) = folder {
        let folder = folder.to_string_lossy();
        known.insert(
            "~dp0".to_owned(),
            format!("{folder}{}", std::path::MAIN_SEPARATOR),
        );
        known.insert("CD".to_owned(), folder.into_owned());
    }
    for whole in text.lines().flat_map(|line| line.split(" && ")) {
        let line = whole.trim().trim_start_matches('@').trim_end_matches(';');
        let quiet = [
            "rem ", "::", "#", "echo", "setlocal", "endlocal", "pause", "exit", "cls", "title ",
            "cd ", "pushd ", "popd",
        ];
        if line.is_empty() || quiet.iter().any(|word| after(line, word).is_some()) {
            continue;
        }
        let line = filled(line, &known);
        let mut words = install::split_command_line(&line);
        let set = ["set ", "export ", "$env:"]
            .iter()
            .find_map(|word| after(&line, word));
        // A lone NAME=value keeps the spaces in its value.
        let lone = set.is_some()
            || !words.iter().skip(1).any(|word| {
                word.starts_with('-') || is_program(word) || assignment(word).is_some()
            });
        if lone {
            let pair = set.unwrap_or(&line).trim();
            // set "NAME=value"
            let pair = match pair.strip_prefix('"') {
                Some(inside) => inside.split('"').next().unwrap_or(inside),
                None => pair,
            };
            let found = pair
                .split_once('=')
                .map(|(name, value)| (name.trim(), value.trim().trim_matches(['"', '\''])))
                .filter(|(name, _)| assignment(&format!("{name}=")).is_some());
            if let Some((name, value)) = found {
                known.insert(name.to_owned(), value.to_owned());
                // Every option of a port has an underscore. The rest are a script's own helpers.
                if name.contains('_') {
                    script.env.retain(|key, _| !key.eq_ignore_ascii_case(name));
                    if !value.is_empty() {
                        script.env.insert(name.to_owned(), value.to_owned());
                    }
                } else {
                    script.left_out.push(whole.trim().to_owned());
                }
                continue;
            }
        }
        // NAME=value NAME=value program arguments
        while let Some((name, value)) = words.first().and_then(|word| assignment(word)) {
            script.env.insert(name.to_owned(), value.to_owned());
            words.remove(0);
        }
        if words.first().is_some_and(|word| word == "&") {
            words.remove(0);
        }
        if words
            .first()
            .is_some_and(|word| word.eq_ignore_ascii_case("start"))
        {
            // Its own switches and the window title come before the program.
            let program = words.iter().position(|word| is_program(word));
            words.drain(..program.unwrap_or(0));
        }
        let program = words.first().is_some_and(|word| is_program(word));
        if program {
            words.remove(0);
        } else if !words.first().is_none_or(|word| word.starts_with('-')) {
            script.left_out.push(whole.trim().to_owned());
            continue;
        }
        words.retain(|word| word != "%*" && word != "$@" && word != "$args");
        if program {
            script.args = words;
        } else {
            script.args.append(&mut words);
        }
    }
    if script.env.is_empty() && script.args.is_empty() {
        return Err(
            "No options were found in it. It needs lines like NAME=value, or a line that starts the port."
                .to_owned(),
        );
    }
    Ok(script)
}

/// Fills in `%NAME%`, `%~dp0` and `$PSScriptRoot`.
fn filled(line: &str, known: &BTreeMap<String, String>) -> String {
    let mut line = line.to_owned();
    if let Some(folder) = known.get("~dp0") {
        line = line.replace("%~dp0", folder);
        line = line.replace("$PSScriptRoot", folder.trim_end_matches(['\\', '/']));
    }
    for (name, value) in known {
        line = line.replace(&format!("%{name}%"), value);
    }
    store::expand_env(&line)
}

/// The words the port is not started with anyway: the game's path and what its recipe adds.
fn own_words(words: &[String], recipe: &Recipe) -> Vec<String> {
    let usual = install::split_command_line(&recipe.run.args);
    let mut out: Vec<String> = Vec::new();
    let mut words = words
        .iter()
        // The command of the program, such as `run`, and the game come before the options.
        .skip_while(|word| !word.starts_with('-'))
        .peekable();
    while let Some(word) = words.next() {
        if word == "--" {
            out.push(word.clone());
            out.extend(words.cloned());
            break;
        }
        if let Some(at) = usual.iter().position(|usual| usual == word) {
            if usual.get(at + 1).is_some_and(|next| next.contains('{')) {
                words.next();
            }
            continue;
        }
        if word != "--execute" && !word.to_ascii_lowercase().ends_with(".exe") {
            out.push(word.clone());
        }
    }
    out
}

/// Takes the port over, and says what of it could not be done.
pub fn import(
    local_root: &Path,
    settings: &Settings,
    catalog: &Catalog,
    custom: &Custom,
) -> Result<(Settings, Vec<String>), String> {
    let id = custom.port_id.as_str();
    let recipe =
        store::recipe_for_id(catalog, id).ok_or("ViceLauncher does not know this port.")?;
    let mut custom = custom.clone();
    let mut notes = Vec::new();

    // All that can be refused comes first, so a refusal changes nothing.
    if install::is_running_anywhere(local_root, settings, id) || install::is_installing(id) {
        return Err("Stop the port, or wait for its install to finish, first.".to_owned());
    }
    if let (Some(script), Some(name)) = (&mut custom.options, saves_ops::data_env(&recipe))
        && let Some(data) = script.env.remove(name)
        && custom.saves.is_none()
    {
        match saves_in(Path::new(&data)) {
            Some(saves) => custom.saves = Some(saves),
            None => notes.push(format!("No saves were found in {data}.")),
        }
    }
    if let Some(picked) = &custom.saves {
        let saves = saves_in(picked).ok_or_else(|| {
            format!(
                "{} is not a saves folder a port can use: it has to be, or hold, {}. Single save files can be imported on the Saves page.",
                picked.display(),
                Path::new(americas::TITLE).join("saves").display()
            )
        })?;
        if let Some(reason) = saves_ops::unsafe_save_folder(local_root, settings, id, &saves) {
            return Err(reason);
        }
        custom.saves = Some(saves);
    }
    let cache = match &custom.cache {
        None => None,
        Some(cache) if !cache.is_dir() || cache.parent().is_none() => {
            return Err("Pick the cache folder itself, not a whole drive.".to_owned());
        }
        Some(cache) => Some((
            cache_env(id, &recipe)
                .ok_or("This port cannot be told to use another cache folder.")?,
            cache.to_string_lossy().into_owned(),
        )),
    };

    let mut settings = settings.clone();
    if let Some(folder) = &custom.folder {
        let ready;
        (settings, ready) = own_ports::use_folder(local_root, &settings, id, &recipe, folder)?;
        if !ready {
            notes.push(
                "The port is not in that folder yet. Press Install to put it there.".to_owned(),
            );
        }
    }

    if custom.options.is_some() || cache.is_some() {
        let flags = store::effective_flags(local_root, &settings, id, &recipe);
        let prefs = store::load_prefs(local_root, &settings, id);
        let mut choices = match &custom.options {
            Some(script) => {
                let env = script
                    .env
                    .iter()
                    .map(|(name, value)| (name.clone(), Some(value.clone())))
                    .collect();
                americas::translate(&env, &own_words(&script.args, &recipe), None, &flags)
            }
            None => americas::Choices {
                options: store::load_options(local_root, &settings, id),
                env: prefs.env,
                args: prefs.args,
            },
        };
        if let Some((name, folder)) = &cache {
            choices.env.retain(|key, _| !key.eq_ignore_ascii_case(name));
            match flags.iter().find(|flag| flag.key.trim() == name) {
                Some(flag) => choices.turn(flag, Some(folder)),
                None => {
                    choices.env.insert(name.clone(), folder.clone());
                }
            }
        }
        americas::store_choices(local_root, &settings, id, choices, BEFORE)?;
    }

    if let Some(saves) = &custom.saves {
        settings = saves_ops::set_save_folder(local_root, catalog, id, None)?;
        let usual = saves_ops::save_dir(local_root, &settings, catalog, id);
        if saves_ops::same_path(&usual, saves) {
            return Ok((settings, notes));
        }
        if saves_ops::data_env(&recipe).is_none() {
            notes.push(format!(
                "This port always keeps its saves in {}, so it does not use the ones you picked.",
                usual.display()
            ));
            return Ok((settings, notes));
        }
        saves_ops::set_save_folder(local_root, catalog, id, Some(&saves.to_string_lossy()))?;
        // The player asked for these saves, so there is no question left about others.
        settings = saves_ops::set_asked_about_saves(local_root, id, true)?;
    }
    Ok((settings, notes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::AssetLayout;
    use serde_json::json;
    use std::fs;

    fn script(text: &str) -> Script {
        parse(text, Some(Path::new("C:/Old Port"))).unwrap()
    }

    #[test]
    fn start_scripts_of_every_kind_are_read() {
        let batch = script(
            "@echo off\r\nset ROOT=D:\\Stuff\r\nset \"LARP_VSYNC=1\"\r\nset LARP_DLSS_PATH=%ROOT%\\My DLSS\r\nset LARP_OFF=\r\nif exist x goto y\r\nstart \"Port\" /high \"%~dp0vodka.exe\" run \"C:\\The Game\\game.exe\" --execute ^\r\n --card-budget 8000 %*\r\npause",
        );
        assert_eq!(batch.env["LARP_VSYNC"], "1");
        assert_eq!(batch.env["LARP_DLSS_PATH"], "D:\\Stuff\\My DLSS");
        assert_eq!(batch.env.len(), 2);
        assert_eq!(
            batch.args,
            [
                "run",
                "C:\\The Game\\game.exe",
                "--execute",
                "--card-budget",
                "8000"
            ]
        );
        assert_eq!(batch.left_out, ["set ROOT=D:\\Stuff", "if exist x goto y"]);

        let shell = script("$env:LARP_VSYNC = \"1\"\n& \"./vodka.exe\" --hdr");
        assert_eq!((&*shell.env["LARP_VSYNC"], &*shell.args[0]), ("1", "--hdr"));
        let steam = script("LARP_VSYNC=1 DXVK_HUD=\"fps, gpu\" %command% --hdr");
        assert_eq!(steam.env["DXVK_HUD"], "fps, gpu");
        assert_eq!(steam.args, ["--hdr"]);
        let plain = script("LARP_VSYNC=1\nLARP_FSR_PATH=C:\\a b\\fsr\n--hdr");
        assert_eq!(plain.env["LARP_FSR_PATH"], "C:\\a b\\fsr");
        assert_eq!(plain.args, ["--hdr"]);
        assert!(parse("hello there", None).is_err());
    }

    #[test]
    fn a_custom_import_starts_the_port_with_what_was_picked() {
        let root = std::env::temp_dir().join(format!("vl-custom-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let write = |path: &str| {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "x").unwrap();
        };
        write("Port/vodka.exe");
        write("Elsewhere/7952987A/saves/SGTA50000");
        write("Fast drive/shaders/a.bin");
        write("Loose/SGTA50000");
        write("local/x");
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap();
        let catalog = crate::catalog::load_catalog(&AssetLayout::from_root(repo)).unwrap();
        let local = root.join("local");
        let settings =
            Settings::parse(&json!({"workspaceRoot": root.join("ports")}).to_string()).unwrap();
        store::save_settings(&local, &settings).unwrap();
        store::save_options(
            &local,
            &settings,
            "vodka",
            json!({"LARP_VSYNC": "1"}).as_object().unwrap(),
        )
        .unwrap();

        let mut custom = Custom {
            port_id: "vodka".to_owned(),
            folder: Some(root.join("Port")),
            saves: Some(root.join("Loose")),
            cache: Some(root.join("Fast drive")),
            options: Some(script(
                "set LARP_RAIN_FIX=1\nset MY_OWN=2\nvodka.exe run \"C:\\Game\\game.exe\" --execute --card-budget 8000",
            )),
        };
        // Refused before anything is changed.
        assert!(import(&local, &settings, &catalog, &custom).is_err());
        assert!(store::own_copy(&store::load_settings(&local), "vodka").is_none());

        custom.saves = Some(root.join("Elsewhere"));
        let (after, notes) = import(&local, &settings, &catalog, &custom).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
        assert!(store::own_copy(&after, "vodka").is_some());
        let (args, env) =
            install::what_starts(&local, &after, &catalog, "vodka", "C:\\Game\\game.exe").unwrap();
        // Not among what the recipe starts VODKA with.
        assert!(!args.contains("--execute"), "{args}");
        assert_eq!(args.matches("game.exe").count(), 1, "{args}");
        assert!(args.contains("--card-budget 8000"), "{args}");
        assert_eq!((&*env["LARP_RAIN_FIX"], &*env["MY_OWN"]), ("1", "2"));
        assert!(!env.contains_key("LARP_VSYNC"));
        assert_eq!(Path::new(&env["LARP_CACHE_DIR"]), root.join("Fast drive"));
        assert_eq!(Path::new(&env["LARP_DATA_DIR"]), root.join("Elsewhere"));
        let prefs = store::load_prefs(&local, &after, "vodka");
        assert_eq!(prefs.presets[0]["options"]["LARP_VSYNC"], "1");

        // Only another cache: the options stay.
        let (after, _) = import(
            &local,
            &after,
            &catalog,
            &Custom {
                port_id: "vodka".to_owned(),
                cache: Some(root.join("Loose")),
                ..Custom::default()
            },
        )
        .unwrap();
        let (_, env) =
            install::what_starts(&local, &after, &catalog, "vodka", "C:\\Game\\game.exe").unwrap();
        assert_eq!(Path::new(&env["LARP_CACHE_DIR"]), root.join("Loose"));
        assert_eq!(env["LARP_RAIN_FIX"], "1");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn every_supported_port_knows_its_cache_variable() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(3)
            .unwrap();
        let catalog = crate::catalog::load_catalog(&AssetLayout::from_root(repo)).unwrap();
        for (id, name) in [
            ("vodka", Some("LARP_CACHE_DIR")),
            ("cnf-amd", Some("LARP_CACHE_DIR")),
            ("coroq", Some("COROQ_CACHE_DIR")),
            ("darner", Some("DARNER_CACHE_DIR")),
            ("suspect", Some("SUSPECT_CACHE_DIR")),
            ("clancy-larp", Some("CLANCY_CACHE_DIR")),
            ("victory-bogdy", Some("BOGDY_CACHE_DIR")),
            ("larp-more-better", None),
        ] {
            let recipe = store::recipe_for_id(&catalog, id).unwrap();
            assert_eq!(cache_env(id, &recipe).as_deref(), name, "{id}");
        }
    }
}
