use crate::assets::AssetLayout;
use crate::catalog::Catalog;
use std::fs;
use std::path::{Path, PathBuf};
use vl_core::settings::Settings;

/// Read-only state loaded once when the desktop window starts.
#[derive(Debug, Clone)]
pub struct StartupSnapshot {
    pub local_root: PathBuf,
    pub assets: Option<AssetLayout>,
    pub settings: Settings,
    pub catalog: Catalog,
    pub settings_error: Option<String>,
    pub catalog_error: Option<String>,
}

/// Reads settings and canonical catalogue data. A damaged settings file is
/// set aside and its backup used; nothing else is written.
pub fn load_startup(local_root: &Path, asset_start: &Path) -> StartupSnapshot {
    let settings_path = local_root.join("settings.json");
    let settings_error = match fs::read_to_string(&settings_path) {
        Ok(raw) => Settings::parse(&raw)
            .err()
            .map(|error| format!("{}: {error}", settings_path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => Some(format!("{}: {error}", settings_path.display())),
    };
    // Falls back to settings.json.bak, so a damaged file never looks like a first run.
    let settings = crate::store::load_settings(local_root);

    let assets = AssetLayout::discover(asset_start);
    let (catalog, catalog_error) = match &assets {
        Some(layout) => match crate::catalog::load_catalog_with_local(layout, local_root) {
            Ok(catalog) => (catalog, None),
            Err(error) => (
                Catalog::default(),
                Some(format!("{}: {error}", layout.root().display())),
            ),
        },
        None => (
            Catalog::default(),
            Some(format!(
                "no Recipes folder and runners.json found near {}",
                asset_start.display()
            )),
        ),
    };

    StartupSnapshot {
        local_root: local_root.to_path_buf(),
        assets,
        settings,
        catalog,
        settings_error,
        catalog_error,
    }
}
