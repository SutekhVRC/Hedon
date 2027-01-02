use crate::util::toy_service::{SavedAddress, ToyConnection};
use log::{error as logerr, info, warn};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};
use tauri::AppHandle;
use ts_rs::TS;

use crate::{
    error_signal_handler::reporter::ErrorReporter,
    osc::OSCNetworking,
    util::{
        fs::{
            build_path_dir, build_path_file, file_exists, get_config_dir, path_exists,
            set_aside_bad_file,
        },
        settings_file,
    },
    vcore::errors::backend::HedonConfigError,
};

#[derive(Deserialize, Serialize, Debug, Clone)]
// A setting missing from the file (or left out as unreadable) takes its
// default, rather than the whole file failing
#[serde(default)]
pub struct HedonConfig {
    // Change networking to an enum between OSCQuery and setting bind and remote.
    pub networking: OSCNetworking,
    pub scan_on_disconnect: bool,
    pub minimize_on_exit: bool,
    /// Opens hidden in the tray. Off in config files saved before it existed.
    #[serde(default)]
    pub start_minimized: bool,
    pub desktop_notifications: bool,
    pub show_toy_advanced: bool,
    pub show_feature_advanced: bool,
    /// Master intensity, 0.0 to 1.0: scales every toy's level. Defaults to full
    /// intensity, including for config files saved before it existed. Also
    /// reads `master_volume`, its name in early development builds.
    #[serde(default = "full_intensity", alias = "master_volume")]
    pub master_intensity: f64,
    /// How long a Bluetooth scan runs before it stops itself, in seconds. 0
    /// scans until stopped. Defaults to 30 s, including for config files
    /// saved before it existed.
    #[serde(default = "default_scan_length")]
    pub scan_length: u32,
    /// The app's theme id. An id that doesn't exist (e.g. a removed theme)
    /// shows the default theme. Missing in older config files.
    #[serde(default = "default_theme")]
    pub theme: String,
    /// Pressing the scan button turns Hedon on first
    #[serde(default)]
    pub auto_enable_on_scan: bool,
    /// The sidebar is collapsed to icons
    #[serde(default)]
    pub sidebar_collapsed: bool,
    /// The first-start tour was shown (finished or skipped). A new config
    /// starts without it; one saved before it existed counts as seen, so
    /// people updating aren't walked through an app they already use.
    #[serde(default = "seen")]
    pub tour_seen: bool,
    /// How solid the panels are, 0.4 to 1.0 (1.0 solid); below 1 the
    /// background art shows through. Solid in older config files.
    #[serde(default = "solid_panels")]
    pub panel_opacity: f64,
    /// How strongly the theme's background art shows, 0.0 (off) to 1.0. Off
    /// in older config files.
    #[serde(default)]
    pub background_art: f64,
    /// Where toys are reached: Hedon's own Bluetooth, or Intiface
    /// Central (util/toy_service.rs). Local in older config files.
    #[serde(default)]
    pub toy_connection: ToyConnection,
    /// Intiface addresses that connected before, newest first, with the
    /// names the user gave them (util/toy_service.rs `remember`). Kept by
    /// Reset Hedon settings. Empty in older config files.
    #[serde(default)]
    pub intiface_addresses: Vec<SavedAddress>,
    /// The window's frame. The window is made with it when Hedon starts
    /// (lib.rs), so a change shows after a restart on Linux. Hedon's own in
    /// older config files.
    #[serde(default)]
    pub window_frame: WindowFrame,
    /// Lovense devices Buttplug couldn't name a model for ("Lovense
    /// Device") connect. Off, Hedon's own Bluetooth refuses them, so a toy
    /// that wasn't identified (often a weak signal) is disconnected and
    /// tried again on the next scan. On for custom hardware that speaks the
    /// Lovense protocol. Off in older config files.
    #[serde(default)]
    pub allow_generic_lovense: bool,
}

/// The main window's frame
#[derive(Deserialize, Serialize, Debug, Clone, Copy, PartialEq, Eq, Default, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum WindowFrame {
    /// Hedon's own: no title bar or border from the system; the page draws
    /// the window keys
    #[default]
    Hedon,
    /// The window manager's title bar and border
    System,
}

/// The frontend's DEFAULT_THEME_ID
fn default_theme() -> String {
    "hedon".to_owned()
}

fn full_intensity() -> f64 {
    1.0
}

/// For config files saved before the tour existed
fn seen() -> bool {
    true
}

fn solid_panels() -> f64 {
    1.0
}

/// The most see-through the panels can be, so text stays readable
pub const MIN_PANEL_OPACITY: f64 = 0.4;

pub const DEFAULT_SCAN_LENGTH: u32 = 30;
/// Longest scan length that can be set, in seconds (0, until stopped, aside)
pub const MAX_SCAN_LENGTH: u32 = 600;

fn default_scan_length() -> u32 {
    DEFAULT_SCAN_LENGTH
}

impl Default for HedonConfig {
    fn default() -> Self {
        Self {
            networking: OSCNetworking::default(),
            scan_on_disconnect: false,
            minimize_on_exit: false,
            start_minimized: false,
            desktop_notifications: false,
            show_toy_advanced: false,
            show_feature_advanced: false,
            master_intensity: full_intensity(),
            scan_length: default_scan_length(),
            theme: default_theme(),
            auto_enable_on_scan: false,
            sidebar_collapsed: false,
            tour_seen: false,
            panel_opacity: solid_panels(),
            background_art: 0.0,
            toy_connection: ToyConnection::Local,
            intiface_addresses: Vec::new(),
            window_frame: WindowFrame::Hedon,
            allow_generic_lovense: false,
        }
    }
}

/// Writes the default config. A failure is only logged: Hedon runs on
/// the defaults anyway, and saving settings later reports its own error.
fn write_default_config(path: &str) {
    let json = serde_json::to_string(&HedonConfig::default())
        .expect("the default config always serializes");
    if let Err(e) = fs::write(path, json) {
        logerr!("Couldn't write the default config to {}: {}", path, e);
    }
}

/// Loads Hedon's settings, creating its folders and a default config the
/// first time. Problems with the file itself are reported through
/// `reporter`, and Hedon runs on the defaults; only a missing config
/// folder is an error.
pub fn config_load(
    app_handle: &AppHandle,
    reporter: &ErrorReporter,
) -> Result<HedonConfig, HedonConfigError> {
    let vc_root_dir = match get_config_dir(app_handle) {
        Ok(d) => d,
        Err(_) => return Err(HedonConfigError::ConfigDirFail),
    };

    let vc_config_file = build_path_file(&[&vc_root_dir, "Config.json"]);
    let vc_toy_config_dir = build_path_dir(&[&vc_root_dir, "ToyConfigs"]);

    info!("vc_config_file: {}", vc_config_file);
    info!("vc_toy_config_dir: {}", vc_toy_config_dir);

    if !path_exists(&vc_root_dir) {
        if let Err(e) = fs::create_dir_all(&vc_root_dir) {
            logerr!("Cannot create Hedon root directory: {}", e);
            return Err(HedonConfigError::ConfigDirFail);
        }
        info!("Created Hedon root directory.");
    } else {
        info!("Hedon root directory exists.");
    }

    info!("Attempting creation of : {}", vc_toy_config_dir);
    if !path_exists(&vc_toy_config_dir) {
        if let Err(e) = fs::create_dir(&vc_toy_config_dir) {
            logerr!("Cannot create Hedon toy directory: {}", e);
            return Err(HedonConfigError::ConfigDirFail);
        }
        info!("Created Hedon toy config directory.");
    } else {
        info!("Hedon toy config directory.");
    }

    if !file_exists(&vc_config_file) {
        write_default_config(&vc_config_file);
        info!("Created Hedon config.");
    } else {
        info!("Hedon config exists.");
    }

    Ok(load_config_file(Path::new(&vc_config_file), reporter))
}

/// Reads the config at `path`, and says so when it can't all be used:
/// - a setting that can't be read goes back to its default, and the file
///   is kept as it was as `Config.json.bad-<date>` (settings_file.rs);
/// - a file that isn't settings at all is moved there and replaced with
///   the defaults, so the user can still look at it;
/// - a file that can't be read is left alone (it may be a passing problem,
///   like permissions), but the next settings change will overwrite it.
fn load_config_file(path: &Path, reporter: &ErrorReporter) -> HedonConfig {
    let contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(e) => {
            reporter.warning(
                "config",
                "config_unreadable",
                format!(
                    "Couldn't open your settings ({e}), so Hedon is using its defaults. Changing a setting will replace the file at {}.",
                    path.display()
                ),
            );
            return HedonConfig::default();
        }
    };

    match settings_file::read::<HedonConfig>(&contents) {
        settings_file::Read::Whole(config) => {
            info!("Config Loaded Successfully!");
            config
        }
        settings_file::Read::Partly(config, left_out) => {
            let parts: Vec<&str> = left_out.iter().map(|l| l.path.as_str()).collect();
            warn!("Left out of {}: {}", path.display(), parts.join(", "));
            let kept = match settings_file::back_up(path, &contents) {
                Ok(bad) => format!(" The old file is kept as {}.", bad.display()),
                Err(e) => {
                    warn!("Couldn't keep a copy of the config: {}", e);
                    String::new()
                }
            };
            reporter.warning(
                "config",
                "config_partly_read",
                format!(
                    "Some of your settings couldn't be read and went back to their defaults: {}.{kept}",
                    parts.join(", ")
                ),
            );
            config
        }
        settings_file::Read::Unreadable(e) => {
            logerr!("Failed to parse {}: {}", path.display(), e);
            let kept = match set_aside_bad_file(path) {
                Ok(bad) => format!(" The old file was kept as {}.", bad.display()),
                Err(e) => {
                    warn!("Couldn't keep the unreadable config: {}", e);
                    String::new()
                }
            };
            write_default_config(&path.to_string_lossy());
            reporter.warning(
                "config",
                "config_corrupt",
                format!("Your settings file couldn't be read, so Hedon went back to its default settings.{kept}"),
            );
            HedonConfig::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_config(name: &str, contents: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("hedon-config-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Config.json");
        fs::write(&path, contents).unwrap();
        path
    }

    #[test]
    fn a_corrupt_config_is_kept_and_replaced_with_defaults() {
        let path = temp_config("corrupt", "{ not json");
        let (reporter, mut notices) = ErrorReporter::channel();

        let config = load_config_file(&path, &reporter);
        assert_eq!(config.theme, HedonConfig::default().theme);

        let bad = backups(&path);
        assert_eq!(bad.len(), 1);
        assert_eq!(fs::read_to_string(&bad[0]).unwrap(), "{ not json");
        let rewritten: HedonConfig =
            serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(rewritten.theme, HedonConfig::default().theme);

        let notice = notices.try_recv().unwrap();
        assert_eq!(notice.code, "config_corrupt");
        assert!(notice.message.contains("Config.json.bad-"));

        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    /// The `Config.json.bad-<date>` files next to `path`.
    fn backups(path: &Path) -> Vec<std::path::PathBuf> {
        fs::read_dir(path.parent().unwrap())
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("Config.json.bad-")
            })
            .collect()
    }

    /// A setting this build can't read (from a newer build, say) goes back
    /// to its default; the others stay, and the file is kept as it was.
    #[test]
    fn a_setting_that_cant_be_read_goes_back_to_its_default() {
        let mut value = serde_json::to_value(HedonConfig::default()).unwrap();
        value["theme"] = "other".into();
        value["scan_length"] = 12.5.into();
        let text = value.to_string();
        let path = temp_config("partly", &text);
        let (reporter, mut notices) = ErrorReporter::channel();

        let config = load_config_file(&path, &reporter);
        assert_eq!(config.theme, "other");
        assert_eq!(config.scan_length, HedonConfig::default().scan_length);

        let bad = backups(&path);
        assert_eq!(bad.len(), 1);
        assert_eq!(fs::read_to_string(&bad[0]).unwrap(), text);
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            text,
            "kept until the next save"
        );

        let notice = notices.try_recv().unwrap();
        assert_eq!(notice.code, "config_partly_read");
        assert!(notice.message.contains("scan_length"), "{}", notice.message);

        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn a_good_config_loads_without_a_notice() {
        let saved = HedonConfig {
            theme: "other".to_owned(),
            ..Default::default()
        };
        let path = temp_config("good", &serde_json::to_string(&saved).unwrap());
        let (reporter, mut notices) = ErrorReporter::channel();

        assert_eq!(load_config_file(&path, &reporter).theme, "other");
        assert!(notices.try_recv().is_err());

        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    fn config_json_with(key: Option<(&str, f64)>) -> String {
        let mut value = serde_json::to_value(HedonConfig::default()).unwrap();
        let map = value.as_object_mut().unwrap();
        map.remove("master_intensity");
        if let Some((name, level)) = key {
            map.insert(name.to_string(), serde_json::json!(level));
        }
        value.to_string()
    }

    #[test]
    fn master_intensity_loads_from_new_old_and_missing_keys() {
        let load = |json: String| -> f64 {
            serde_json::from_str::<HedonConfig>(&json)
                .unwrap()
                .master_intensity
        };
        assert_eq!(load(config_json_with(Some(("master_intensity", 0.4)))), 0.4);
        assert_eq!(load(config_json_with(Some(("master_volume", 0.6)))), 0.6);
        assert_eq!(load(config_json_with(None)), 1.0);
    }

    #[test]
    fn frontend_preferences_default_when_missing() {
        let mut value = serde_json::to_value(HedonConfig::default()).unwrap();
        let map = value.as_object_mut().unwrap();
        for key in [
            "theme",
            "auto_enable_on_scan",
            "sidebar_collapsed",
            "panel_opacity",
            "background_art",
            "window_frame",
        ] {
            map.remove(key);
        }
        let config: HedonConfig = serde_json::from_value(value).unwrap();
        assert_eq!(config.theme, "hedon");
        assert!(!config.auto_enable_on_scan);
        assert!(!config.sidebar_collapsed);
        assert_eq!(config.panel_opacity, 1.0);
        assert_eq!(config.background_art, 0.0);
        assert_eq!(config.window_frame, WindowFrame::Hedon);
    }

    #[test]
    fn the_tour_is_new_to_a_new_config_but_not_to_an_old_one() {
        assert!(!HedonConfig::default().tour_seen);
        let mut value = serde_json::to_value(HedonConfig::default()).unwrap();
        value.as_object_mut().unwrap().remove("tour_seen");
        let old: HedonConfig = serde_json::from_value(value).unwrap();
        assert!(old.tour_seen);
    }

    #[test]
    fn scan_length_defaults_to_30_seconds_when_missing() {
        let mut value = serde_json::to_value(HedonConfig::default()).unwrap();
        value.as_object_mut().unwrap().remove("scan_length");
        let config: HedonConfig = serde_json::from_value(value).unwrap();
        assert_eq!(config.scan_length, 30);
    }
}
