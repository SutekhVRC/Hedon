use buttplug_client::ButtplugClientDevice;
use buttplug_core::message::OutputType;
use core::fmt;
use hedon_core::modules::buttplug::LegacyLayout;
use log::{debug, error as logerr, info, warn};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::{collections::HashMap, fs, sync::Arc};
use tauri::AppHandle;
use ts_rs::TS;

use crate::{
    config::toy::{VCToyAnatomy, VCToyConfig},
    frontend::{
        frontend_types::{
            FeLevelTweaks, FeProcessingMode, FeToyParameter, FeVCFeatureType, FeVCToyFeature,
        },
        FromFrontend, ToBackend, ToFrontend,
    },
    util::{
        fs::{file_exists, set_aside_bad_file},
        settings_file,
    },
    vcore::config::toy_location::toy_settings_path,
    vcore::errors::{
        self,
        backend::{HedonFSError, HedonToyConfigError},
    },
};

use crate::toy_handling::input_processor::penetration_systems::PenetrationSystem;

use super::ToyPower;

#[derive(Clone, Debug)]
pub struct VCToy {
    pub toy_id: u32,
    pub toy_name: String,
    pub toy_power: ToyPower,
    pub toy_connected: bool,
    /// The toy's actuators, numbered the way its config numbers its features.
    pub layout: LegacyLayout,
    pub parsed_toy_features: VCToyFeatures,
    pub osc_data: bool,
    pub listening: bool,
    pub bt_update_rate: u64,
    pub device_handle: Arc<ButtplugClientDevice>,
    pub config: Option<VCToyConfig>,
    pub sub_id: u8,
    pub app_handle: AppHandle,
}

impl VCToy {
    /// The toy's settings. Every connected toy has them: they're loaded or
    /// created (`populate_toy_config`) before the toy is added.
    pub fn config_mut(&mut self) -> &mut VCToyConfig {
        self.config
            .as_mut()
            .expect("a connected toy's config is loaded or created when it connects")
    }

    /// The toy's anatomy tag for the frontend (the default before its config
    /// is loaded).
    pub fn anatomy(&self) -> crate::frontend::frontend_types::FeVCToyAnatomy {
        self.config
            .as_ref()
            .map(|c| c.anatomy.to_fe())
            .unwrap_or_else(|| VCToyAnatomy::default().to_fe())
    }

    fn populate_linears(&mut self, layout: &LegacyLayout) {
        for index in 0..layout.linears.len() as u32 {
            self.parsed_toy_features.features.push(VCToyFeature::new(
                vec![ToyParameter {
                    parameter: format!("/avatar/parameters/{:?}_{}", VCFeatureType::Linear, index),
                    processing_mode: ProcessingMode::Raw,
                    stroker_motion: Some(StrokerMotion::Follow),
                }],
                index,
                VCFeatureType::Linear,
            ));
        }
        info!("Populated {} linears", layout.linears.len());
    }

    fn populate_rotators(&mut self, layout: &LegacyLayout) {
        for index in 0..layout.rotators.len() as u32 {
            self.parsed_toy_features.features.push(VCToyFeature::new(
                vec![],
                index,
                VCFeatureType::Rotator,
            ));
        }
        info!("Populated {} rotators", layout.rotators.len());
    }

    fn populate_scalars(&mut self, layout: &LegacyLayout) {
        for (index, &(_, output)) in layout.scalars.iter().enumerate() {
            let feature_type = match output {
                OutputType::Vibrate => VCFeatureType::Vibrator,
                OutputType::Rotate => VCFeatureType::ScalarRotator,
                OutputType::Oscillate => VCFeatureType::Oscillate,
                OutputType::Constrict => VCFeatureType::Constrict,
                OutputType::Position => VCFeatureType::Position,
                // LegacyLayout only lists the outputs above
                _ => continue,
            };
            self.parsed_toy_features.features.push(VCToyFeature::new(
                vec![],
                index as u32,
                feature_type,
            ));
        }
        info!("Populated {} scalars", layout.scalars.len());
    }

    // Populate if no config can be read for toy
    fn populate_routine(&mut self) {
        info!("Populating toy: {}", self.toy_id,);

        let layout = self.layout.clone();

        self.populate_linears(&layout);
        self.populate_rotators(&layout);
        self.populate_scalars(&layout);

        self.config = Some(VCToyConfig {
            toy_name: self.toy_name.clone(),
            features: self.parsed_toy_features.clone(),
            osc_data: false,
            bt_update_rate: 10,
            anatomy: VCToyAnatomy::default(),
        });
        self.mark_stroker_parts();
        info!("Set toy config populate defaults");
        // Save toy on first time add
        if let Err(e) = self.save_toy_config() {
            warn!("Couldn't save {}'s new settings: {}", self.toy_name, e);
        }
    }

    /// Whether `conf` has the features this toy has. If it doesn't, the user
    /// probably swapped between connection types (this used to be a bug
    /// when LC impl in bp-rs wasnt done for the Max2; kept in case it
    /// happens again).
    fn config_fits(&self, conf: &VCToyConfig) -> bool {
        // Each kind of actuator counts only if the config has the same
        // number of them as the toy
        let counts = [
            (
                conf.features.get_feature_scalar_count(),
                self.layout.scalars.len(),
            ),
            (
                conf.features.get_feature_rotator_count(),
                self.layout.rotators.len(),
            ),
            (
                conf.features.get_feature_linear_count(),
                self.layout.linears.len(),
            ),
        ];
        let conn_toy_feature_count: usize = counts
            .iter()
            .filter(|(in_config, on_toy)| in_config == on_toy)
            .map(|(_, on_toy)| on_toy)
            .sum();
        debug!("Feature counts (config, toy): {:?}", counts);
        conn_toy_feature_count == conf.features.features.len()
    }

    /// Marks level features that drive the same motor as one of the toy's
    /// strokers (see `VCToyFeature::stroker_part`).
    fn mark_stroker_parts(&mut self) {
        let layout = &self.layout;
        for f in &mut self.parsed_toy_features.features {
            f.stroker_part = f.feature_type != VCFeatureType::Linear
                && f.feature_type != VCFeatureType::Rotator
                && layout
                    .scalars
                    .get(f.feature_index as usize)
                    .is_some_and(|(feature, _)| layout.linears.contains(feature));
        }
        if let Some(config) = self.config.as_mut() {
            config.features = self.parsed_toy_features.clone();
        }
    }

    /// Takes the loaded config's features and settings.
    fn apply_config(&mut self, conf: &VCToyConfig) {
        self.parsed_toy_features = conf.features.clone();
        self.osc_data = conf.osc_data;
        self.bt_update_rate = conf.bt_update_rate;
        self.mark_stroker_parts();
    }

    pub fn populate_toy_config(&mut self) {
        match self.config.clone() {
            // If config is loaded check that its feature count matches the toy that loaded it. Then set the feature map to the one from the config.
            Some(conf) => {
                // If Toy has a different count of features repopulate config
                if !self.config_fits(&conf) {
                    warn!("Config is likely corrupted! Repopulating features!");
                    self.populate_routine();
                    return;
                }

                // Feature count is the same so its probably safe to assume the toy config is intact
                self.apply_config(&conf);
                info!("Populated toy with loaded config from file!");
            }
            // If config is not loaded populate the toy
            None => {
                self.populate_routine();
            }
        }
    }

    /// Loads the toy's settings again from wherever they're kept now (see
    /// toy_location.rs) and uses them. Returns false, keeping the current
    /// settings, if there's no file there or it doesn't fit this toy.
    pub fn reload_toy_config(&mut self) -> bool {
        let current = self.config.clone();
        // Read in part counts: what couldn't be read is on its defaults
        let loaded = matches!(
            self.load_toy_config(),
            Ok(()) | Err(HedonToyConfigError::PartlyRead)
        );
        match self.config.clone() {
            Some(conf) if loaded && self.config_fits(&conf) => {
                self.apply_config(&conf);
                true
            }
            _ => {
                warn!(
                    "Couldn't reload {}'s settings; keeping the ones in use",
                    self.toy_name
                );
                self.config = current;
                false
            }
        }
    }

    /// The toy as the frontend shows it.
    pub fn to_fe(&self) -> crate::frontend::frontend_types::FeVCToy {
        crate::frontend::frontend_types::FeVCToy {
            toy_id: Some(self.toy_id),
            toy_anatomy: self.anatomy(),
            toy_name: self.toy_name.clone(),
            toy_power: self.toy_power.clone(),
            toy_connected: self.toy_connected,
            features: self.parsed_toy_features.features.to_frontend(),
            listening: self.listening,
            osc_data: self.osc_data,
            bt_update_rate: self.bt_update_rate,
            sub_id: self.sub_id,
        }
    }

    pub fn load_toy_config(&mut self) -> Result<(), HedonToyConfigError> {
        let config_path = toy_settings_path(&self.app_handle, &self.toy_name)?;

        if !file_exists(&config_path) {
            self.config = None;
            debug!("Attempted to load toy config file: {}", config_path);
            Ok(())
        } else {
            let con = match fs::read_to_string(&config_path) {
                Ok(con) => con,
                Err(e) => {
                    warn!("Couldn't read toy config {}: {}", config_path, e);
                    self.config = None;
                    return Err(errors::backend::HedonToyConfigError::ReadFailure);
                }
            };

            let config: VCToyConfig = match settings_file::read(&con) {
                settings_file::Read::Whole(vc_toy_config) => vc_toy_config,
                settings_file::Read::Partly(vc_toy_config, left_out) => {
                    let parts: Vec<&str> = left_out.iter().map(|l| l.path.as_str()).collect();
                    warn!(
                        "Left out of toy config {}: {}",
                        config_path,
                        parts.join(", ")
                    );
                    if let Err(e) = settings_file::back_up(Path::new(&config_path), &con) {
                        warn!("Couldn't keep a copy of the toy config: {}", e);
                    }
                    self.config = Some(vc_toy_config);
                    return Err(errors::backend::HedonToyConfigError::PartlyRead);
                }
                settings_file::Read::Unreadable(e) => {
                    warn!("Couldn't parse toy config {}: {}", config_path, e);
                    self.config = None;
                    // The toy is about to be saved with defaults: keep the
                    // old file rather than overwrite it
                    return Err(match set_aside_bad_file(Path::new(&config_path)) {
                        Ok(_) => errors::backend::HedonToyConfigError::CorruptSetAside,
                        Err(e) => {
                            warn!("Couldn't keep the unreadable toy config: {}", e);
                            errors::backend::HedonToyConfigError::DeserializeError
                        }
                    });
                }
            };
            debug!("Loaded & parsed toy config successfully!");
            self.config = Some(config);
            Ok(())
        }
    }

    // Save Toy config by name
    pub fn save_toy_config(&self) -> Result<(), HedonToyConfigError> {
        let config_path = toy_settings_path(&self.app_handle, &self.toy_name)?;
        info!("Saving toy config to: {}", config_path);

        if let Some(conf) = &self.config {
            if let Ok(json_string) = serde_json::to_string(conf) {
                match fs::write(&config_path, json_string) {
                    Ok(()) => {
                        info!("Saved toy config: {}", config_path);
                    }
                    Err(e) => {
                        logerr!("Failed to write to file: {}", e);
                        return Err(HedonToyConfigError::FSFailure(
                            HedonFSError::FileWriteFailure,
                        ));
                    }
                }
            } else {
                warn!("Failed to serialize config to json");
                return Err(HedonToyConfigError::SerializeError);
            }
        } else {
            warn!("save_toy_config() called while toy config is None");
        }
        Ok(())
    }

    pub fn mutate_state_by_anatomy(&mut self, anatomy_type: &VCToyAnatomy, value: bool) -> bool {
        if self
            .config
            .as_ref()
            .is_some_and(|c| c.anatomy == *anatomy_type)
        {
            self.parsed_toy_features
                .features
                .iter_mut()
                .for_each(|feature| {
                    feature.feature_enabled = value;
                });
            return true;
        }
        false
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub enum ProcessingMode {
    Raw,
    Smooth,
    Rate,
    Constant,
}

impl ToFrontend<FeProcessingMode> for ProcessingMode {
    type OutputType = FeProcessingMode;

    fn to_frontend(&self) -> Self::OutputType {
        match self {
            Self::Raw => FeProcessingMode::Raw,
            Self::Smooth => FeProcessingMode::Smooth,
            Self::Rate => FeProcessingMode::Rate,
            Self::Constant => FeProcessingMode::Constant,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct ToyParameter {
    pub parameter: String,
    pub processing_mode: ProcessingMode,
    /// How the parameter moves a stroker (Linear features only). Missing
    /// from settings saved before strokers had their own page.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub stroker_motion: Option<StrokerMotion>,
}

/// How a value moves a stroker (see hedon-core's `modules::stroker`).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq, TS)]
#[ts(export)]
pub enum StrokerMotion {
    /// The value is the position.
    #[default]
    Follow,
    /// The value is how fast it strokes.
    Stroke,
    /// The value is the position; back-and-forth movement is played as
    /// whole strokes in time with it.
    Rhythm,
}

impl StrokerMotion {
    pub fn to_core(self) -> hedon_core::modules::stroker::Motion {
        match self {
            Self::Follow => hedon_core::modules::stroker::Motion::Follow,
            Self::Stroke => hedon_core::modules::stroker::Motion::Stroke,
            Self::Rhythm => hedon_core::modules::stroker::Motion::Rhythm,
        }
    }
}

/// A stroker's settings (Linear features). Every field has a default, so
/// settings saved before these existed still load; older versions ignore
/// them.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, TS)]
#[serde(default)]
#[ts(export)]
pub struct StrokerTweaks {
    /// Bottom of the stroke zone, 0 to 1.
    pub bottom: f64,
    /// Top of the stroke zone, 0 to 1.
    pub top: f64,
    /// Stroke: full strokes a minute at the lowest value.
    pub slowest: f64,
    /// Stroke: full strokes a minute at full value; Follow's top speed.
    pub fastest: f64,
    /// Swap top and bottom.
    pub swap: bool,
    /// Where it goes when the value is exactly 0, within the zone (0 to 1).
    /// None: Stroke stops where it is, Follow goes to the bottom.
    #[ts(optional = nullable)]
    pub idle_position: Option<f64>,
    /// How the SPS/TPS processor moves it. Rhythm: depth goes in and out.
    pub processor_motion: StrokerMotion,
}

impl Default for StrokerTweaks {
    fn default() -> Self {
        Self {
            bottom: 0.0,
            top: 1.0,
            slowest: 30.0,
            fastest: 120.0,
            swap: false,
            idle_position: None,
            processor_motion: StrokerMotion::Rhythm,
        }
    }
}

impl StrokerTweaks {
    pub fn to_core(self) -> hedon_core::modules::stroker::StrokerSettings {
        hedon_core::modules::stroker::StrokerSettings {
            bottom: self.bottom,
            top: self.top,
            slowest: self.slowest,
            fastest: self.fastest,
            swap: self.swap,
            idle: self.idle_position,
        }
    }
}

impl ToFrontend<Vec<FeToyParameter>> for Vec<ToyParameter> {
    type OutputType = Vec<FeToyParameter>;

    fn to_frontend(&self) -> Self::OutputType {
        let mut out = Vec::new();

        for tp in self {
            out.push(FeToyParameter {
                parameter: tp.parameter.clone(),
                processing_mode: tp.processing_mode.to_frontend(),
                stroker_motion: tp.stroker_motion,
            });
        }

        out
    }
}

/*
#[derive(Clone, Debug, Default)]
pub struct FeatureProcessor {


    pub rate_saved_level: f64,
    pub rate_saved_osc_input: f64,
    pub rate_timestamp: Option<Instant>,
}
*/
#[derive(Clone, Debug, Serialize, Deserialize, TS)]
pub struct VCToyFeature {
    // The feature index of the toy
    pub feature_index: u32,
    // Is this feature enabled
    pub feature_enabled: bool,
    // The type of feature
    pub feature_type: VCFeatureType,
    // Assigned OSC parameters with their respective processing modes
    pub osc_parameters: Vec<ToyParameter>,
    // The assigned penetration system to the feature
    pub penetration_system: PenetrationSystem,
    // Should toy input be flipped
    pub flip_input_float: bool,
    // Various user defined parameters
    pub feature_levels: LevelTweaks,
    // Smooth mode enabled (This will be removed with multi-param update)
    pub smooth_enabled: bool,
    // Rate mode enabled (This will be removed with multi-param update)
    pub rate_enabled: bool,
    /// Stroker settings, for Linear features
    #[serde(default)]
    pub stroker: StrokerTweaks,
    /// A level output on the same motor as the toy's stroker (the Solace
    /// Pro's built-in stroke). Hidden and not driven, so it can't fight the
    /// stroker. Worked out when the toy connects.
    #[serde(default)]
    pub stroker_part: bool,
}

impl VCToyFeature {
    pub(crate) fn new(
        osc_parameters: Vec<ToyParameter>,
        feature_index: u32,
        feature_type: VCFeatureType,
    ) -> Self {
        VCToyFeature {
            feature_enabled: true,
            feature_type,
            osc_parameters,
            penetration_system: PenetrationSystem::default(),
            feature_index,
            flip_input_float: false,
            feature_levels: LevelTweaks::default(),
            smooth_enabled: true,
            rate_enabled: false,
            stroker: StrokerTweaks::default(),
            stroker_part: false,
            //processor: FeatureProcessor::default(),
        }
    }

    /*
    pub fn from_fe(&mut self, fe_feature: FeVCToyFeature) {
        self.feature_enabled = fe_feature.feature_enabled;
        // Not including feature type because the feature type is decided by the Server Core not the frontend user
        // we don't want to allow users to mutate feature types as it could break / make the feature unuseable until restart
        //self.feature_type.from_fe(fe_feature.feature_type);
        self.flip_input_float = fe_feature.flip_input_float;
        self.osc_parameters.from_frontend(fe_feature.osc_parameters);
        self.feature_levels.from_fe(fe_feature.feature_levels);
        self.smooth_enabled = fe_feature.smooth_enabled;
        self.rate_enabled = fe_feature.rate_enabled;
    }*/
}

impl FromFrontend<FeVCToyFeature> for VCToyFeature {
    type OutputType = bool;

    fn from_frontend(&mut self, frontend_type: FeVCToyFeature) -> Self::OutputType {
        self.feature_enabled = frontend_type.feature_enabled;
        // Not including feature type because the feature type is decided by the Server Core not the frontend user
        // we don't want to allow users to mutate feature types as it could break / make the feature unuseable until restart
        //self.feature_type.from_fe(fe_feature.feature_type);
        self.flip_input_float = frontend_type.flip_input_float;
        self.osc_parameters
            .from_frontend(frontend_type.osc_parameters);
        self.penetration_system
            .from_frontend(frontend_type.penetration_system);
        self.feature_levels.from_fe(frontend_type.feature_levels);
        self.smooth_enabled = frontend_type.smooth_enabled;
        self.rate_enabled = frontend_type.rate_enabled;
        self.stroker = frontend_type.stroker;
        true
    }
}

impl FromFrontend<Vec<FeToyParameter>> for Vec<ToyParameter> {
    type OutputType = bool;

    fn from_frontend(&mut self, frontend_type: Vec<FeToyParameter>) -> Self::OutputType {
        // Remove make not shit
        self.clear();

        for toy_param in frontend_type {
            info!("FTP: {:?}", toy_param);
            self.push(ToyParameter {
                parameter: toy_param.parameter,
                processing_mode: toy_param.processing_mode.to_backend(),
                stroker_motion: toy_param.stroker_motion,
            });
        }

        true
    }
}

impl ToFrontend<HashMap<String, FeToyParameter>> for HashMap<String, ToyParameter> {
    type OutputType = HashMap<String, FeToyParameter>;

    fn to_frontend(&self) -> Self::OutputType {
        let mut frontend_parameter_map = HashMap::new();

        for (p, tp) in self {
            frontend_parameter_map.insert(
                p.to_owned(),
                FeToyParameter {
                    parameter: p.clone(),
                    processing_mode: tp.processing_mode.to_frontend(),
                    stroker_motion: tp.stroker_motion,
                },
            );
        }

        frontend_parameter_map
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, Hash, PartialEq, TS)]
pub enum VCFeatureType {
    Vibrator = 0,
    Rotator = 1,
    Linear = 2,
    Oscillate = 3,
    Constrict = 4,
    Inflate = 5,
    Position = 6,
    ScalarRotator = 7,
    // Note: no ScalarRotator in FeVCFeatureType bc conversion is done in vcore
    // Fe and Core feature types have different number of values
}
impl Eq for VCFeatureType {}

impl PartialEq<FeVCFeatureType> for VCFeatureType {
    fn eq(&self, other: &FeVCFeatureType) -> bool {
        *self as u32 == *other as u32
    }
}

impl VCFeatureType {
    #[allow(unused)] // Until need to mutate feature type which will probably never happen
    pub fn from_fe(&mut self, fe_feature_type: FeVCFeatureType) {
        match fe_feature_type {
            FeVCFeatureType::Constrict => *self = Self::Constrict,
            FeVCFeatureType::Inflate => *self = Self::Inflate,
            FeVCFeatureType::Linear => *self = Self::Linear,
            FeVCFeatureType::Oscillate => *self = Self::Oscillate,
            FeVCFeatureType::Position => *self = Self::Position,
            FeVCFeatureType::Rotator => *self = Self::Rotator,
            FeVCFeatureType::Vibrator => *self = Self::Vibrator,
        }
    }

    fn to_fe(&self) -> FeVCFeatureType {
        match self {
            VCFeatureType::Constrict => FeVCFeatureType::Constrict,
            VCFeatureType::Inflate => FeVCFeatureType::Inflate,
            VCFeatureType::Linear => FeVCFeatureType::Linear,
            VCFeatureType::Oscillate => FeVCFeatureType::Oscillate,
            VCFeatureType::Position => FeVCFeatureType::Position,
            VCFeatureType::Rotator => FeVCFeatureType::Rotator,
            VCFeatureType::ScalarRotator => FeVCFeatureType::Rotator,
            VCFeatureType::Vibrator => FeVCFeatureType::Vibrator,
        }
    }
}

/*
    Parse configs of toy names and populate toys on ToyAdd
    If no config put toy to Auto params
*/

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Copy, TS)]
pub struct LevelTweaks {
    pub minimum_level: f64,
    pub maximum_level: f64,
    pub idle_level: f64,
    pub smooth_rate: f64,
    pub linear_position_speed: u32,
    /// Rate mode's wind-down speed (shown as "Wind-down"). Higher stops sooner.
    pub rate_tune: f64,
    /// Rate mode's sensitivity. Missing from toy configs saved before it
    /// existed, so it defaults to 1.
    #[serde(default = "default_rate_sensitivity")]
    pub rate_sensitivity: f64,
    pub constant_level: f64,
}

fn default_rate_sensitivity() -> f64 {
    1.0
}

impl Default for LevelTweaks {
    fn default() -> Self {
        LevelTweaks {
            minimum_level: 0.,
            maximum_level: 1.,
            idle_level: 0.,
            smooth_rate: 2.,
            linear_position_speed: 100,
            rate_tune: 0.4,
            rate_sensitivity: default_rate_sensitivity(),
            constant_level: 0.5,
        }
    }
}

impl LevelTweaks {
    pub fn from_fe(&mut self, fe_lt: FeLevelTweaks) {
        self.idle_level = fe_lt.idle_level;
        self.maximum_level = fe_lt.maximum_level;
        self.minimum_level = fe_lt.minimum_level;
        self.smooth_rate = fe_lt.smooth_rate;
        self.linear_position_speed = fe_lt.linear_position_speed;
        self.rate_tune = fe_lt.rate_tune;
        self.rate_sensitivity = fe_lt.rate_sensitivity;
        self.constant_level = fe_lt.constant_level
    }

    pub fn to_fe(&self) -> FeLevelTweaks {
        FeLevelTweaks {
            minimum_level: self.minimum_level,
            maximum_level: self.maximum_level,
            idle_level: self.idle_level,
            smooth_rate: self.smooth_rate,
            linear_position_speed: self.linear_position_speed,
            rate_tune: self.rate_tune,
            rate_sensitivity: self.rate_sensitivity,
            constant_level: self.constant_level,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, TS, Default)]
pub struct VCToyFeatures {
    pub features: Vec<VCToyFeature>,
}

impl fmt::Display for VCToyFeatures {
    #[allow(unused_must_use)]
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "")
    }
}

impl VCToyFeatures {
    pub fn new() -> Self {
        VCToyFeatures {
            features: Vec::new(),
        }
    }

    pub fn get_feature_linear_count(&self) -> usize {
        let mut count = 0;
        for f in self.features.iter() {
            match f.feature_type {
                VCFeatureType::Linear => count += 1,
                _ => {}
            }
        }
        count
    }

    pub fn get_feature_rotator_count(&self) -> usize {
        let mut count = 0;
        for f in self.features.iter() {
            match f.feature_type {
                VCFeatureType::Rotator => count += 1,
                _ => {}
            }
        }
        count
    }

    pub fn get_feature_scalar_count(&self) -> usize {
        let mut count = 0;
        for f in self.features.iter() {
            match f.feature_type {
                VCFeatureType::Constrict => count += 1,
                VCFeatureType::Inflate => count += 1,
                VCFeatureType::Oscillate => count += 1,
                VCFeatureType::Position => count += 1,
                VCFeatureType::Vibrator => count += 1,
                VCFeatureType::ScalarRotator => count += 1,
                _ => {}
            }
        }
        count
    }

    /*
    pub fn from_fe(&mut self, fe_feature: FeVCToyFeature) -> bool {
        let mut success = false;
        self.features.iter_mut().for_each(|f| {
            info!(
                "Checking Loaded: [{}: {:?}] - Fe: [{}: {:?}]",
                f.feature_index, f.feature_type, fe_feature.feature_index, fe_feature.feature_type
            );
            // Check that the index and type are the same
            // Note that here there is an OR for when the feature type is a ScalarRotator
            // May be a good idea in the future to create Scalar types and then convert the names in the frontend.
            if f.feature_index == fe_feature.feature_index
                && (f.feature_type == fe_feature.feature_type
                    || f.feature_type == VCFeatureType::ScalarRotator
                        && fe_feature.feature_type == FeVCFeatureType::Rotator)
            {
                info!(
                    "FE Object and Loaded Object are Eq: {}: {:?}",
                    f.feature_index, f.feature_type
                );
                f.from_fe(fe_feature.clone());
                success = true;
            }
        });
        success
    }*/

    /*
    pub fn to_fe(&self) -> Vec<FeVCToyFeature> {
        let mut fe_features = Vec::new();

        self.features.iter().for_each(|f| {
            fe_features.push(FeVCToyFeature {
                feature_enabled: f.feature_enabled,
                feature_type: f.feature_type.to_fe(),
                osc_parameters: f.osc_parameters.to_frontend(),
                penetration_system: f.penetration_system,
                feature_index: f.feature_index,
                flip_input_float: f.flip_input_float,
                feature_levels: f.feature_levels.to_fe(),
                smooth_enabled: f.smooth_enabled,
                rate_enabled: f.rate_enabled,
            });
        });

        fe_features
    }*/
}

impl ToFrontend<Vec<FeVCToyFeature>> for Vec<VCToyFeature> {
    type OutputType = Vec<FeVCToyFeature>;
    fn to_frontend(&self) -> Self::OutputType {
        let mut fe_features = Vec::new();

        // Stroker parts aren't shown: the stroker's page covers that motor
        self.iter().filter(|f| !f.stroker_part).for_each(|f| {
            fe_features.push(FeVCToyFeature {
                feature_enabled: f.feature_enabled,
                feature_type: f.feature_type.to_fe(),
                osc_parameters: f.osc_parameters.to_frontend(),
                penetration_system: f.penetration_system.to_frontend(),
                feature_index: f.feature_index,
                flip_input_float: f.flip_input_float,
                feature_levels: f.feature_levels.to_fe(),
                smooth_enabled: f.smooth_enabled,
                rate_enabled: f.rate_enabled,
                stroker: f.stroker,
            });
        });
        fe_features
    }
}

impl FromFrontend<FeVCToyFeature> for VCToyFeatures {
    type OutputType = bool;

    fn from_frontend(&mut self, frontend_feature: FeVCToyFeature) -> Self::OutputType {
        let mut success = false;
        self.features.iter_mut().for_each(|f| {
            info!(
                "Checking Loaded: [{}: {:?}] - Fe: [{}: {:?}]",
                f.feature_index,
                f.feature_type,
                frontend_feature.feature_index,
                frontend_feature.feature_type
            );
            // Check that the index and type are the same
            // Note that here there is an OR for when the feature type is a ScalarRotator
            // May be a good idea in the future to create Scalar types and then convert the names in the frontend.
            if f.feature_index == frontend_feature.feature_index
                && (f.feature_type == frontend_feature.feature_type
                    || f.feature_type == VCFeatureType::ScalarRotator
                        && frontend_feature.feature_type == FeVCFeatureType::Rotator)
            {
                info!(
                    "FE Object and Loaded Object are Eq: {}: {:?}",
                    f.feature_index, f.feature_type
                );
                f.from_frontend(frontend_feature.clone());
                success = true;
            }
        });
        success
    }
}
