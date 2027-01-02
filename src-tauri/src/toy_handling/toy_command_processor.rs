use crate::toy_handling::runtime::toy_output::actuator_for;
use crate::toy_handling::toyops::LevelTweaks;
use crate::toy_handling::toyops::VCFeatureType;
use crate::toy_handling::toyops::VCToyFeature;

use buttplug_client::ButtplugClientDevice;

use hedon_core::{
    modules::{
        buttplug::{device_level, send_to_actuator, LegacyLayout},
        levels::OutputLevels,
        stroker::{self, Motion, POSITION_PORT},
    },
    ModuleInstanceId, PortId, SafetyLayer, Signal, Value,
};
use log::{debug, error as logerr, warn};
use parking_lot::Mutex;
use tokio::{runtime::Runtime, task::JoinHandle};

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};
use std::time::Duration;

/// The level sent to the toy for one value, in the same order as the toy
/// graph and output: Idle Speed and Range, then the master intensity (safety
/// layer), then Flip Input.
#[inline]
pub(crate) fn clamp_and_flip(
    value: f64,
    flip: bool,
    levels: LevelTweaks,
    safety: &SafetyLayer,
) -> f64 {
    let level = OutputLevels {
        min: levels.minimum_level,
        max: levels.maximum_level,
        idle: levels.idle_level,
    }
    .apply(value);
    device_level(safety.limit(level), flip)
}

/// Used by the Test button: sends one level to one feature, after the same
/// steps as the toy graph and output (Idle and Range, master intensity,
/// Flip Input).
pub async fn command_toy(
    dev: Arc<ButtplugClientDevice>,
    layout: LegacyLayout,
    feature: VCToyFeature,
    float_level: f64,
    safety: SafetyLayer,
) {
    let VCToyFeature {
        feature_type,
        feature_index,
        flip_input_float: flip_float,
        feature_levels,
        ..
    } = feature;
    let Some(actuator) = actuator_for(&layout, feature_type, feature_index) else {
        warn!(
            "Test: the toy has no actuator for {:?} {}",
            feature_type, feature_index
        );
        return;
    };
    let level = clamp_and_flip(float_level, flip_float, feature_levels, &safety);
    debug!(
        "Test: sending {} to {:?} {}",
        level, feature_type, feature_index
    );
    let duration = Some(feature_levels.linear_position_speed);
    if let Err(e) = send_to_actuator(&dev, actuator, level, duration).await {
        logerr!("Send to device error: {}", e);
    }
}

/// Stroker tests running now, by toy and stroker index: the level each
/// one strokes at (changed while it runs) and its task.
type StrokeTests = HashMap<(u32, u32), (Arc<Mutex<f64>>, JoinHandle<()>)>;
static STROKE_TESTS: LazyLock<Mutex<StrokeTests>> = LazyLock::new(Default::default);

/// Used by the Test button for strokers: strokes the zone at `level` (as the
/// Stroke motion would for that value) until [`stop_stroke_test`]. Calling
/// it again while running only changes the speed. Commands go through the
/// safety layer like the toy graph's (intensity slows strokes, panic stops
/// them).
pub fn stroke_test(
    rt: &Runtime,
    toy_id: u32,
    dev: Arc<ButtplugClientDevice>,
    layout: LegacyLayout,
    feature: VCToyFeature,
    level: f64,
    safety: SafetyLayer,
) {
    let key = (toy_id, feature.feature_index);
    let mut tests = STROKE_TESTS.lock();
    if let Some((shared, task)) = tests.get(&key) {
        if !task.is_finished() {
            *shared.lock() = level;
            return;
        }
    }
    let Some(actuator) = actuator_for(&layout, VCFeatureType::Linear, feature.feature_index) else {
        warn!("Test: the toy has no stroker {}", feature.feature_index);
        return;
    };
    let shared = Arc::new(Mutex::new(level));
    let reads = shared.clone();
    let task = rt.spawn(async move {
        let target = PortId::new(ModuleInstanceId::new("test"), "stroker");
        let mut motion = stroker::build(Motion::Stroke, feature.stroker.to_core());
        let mut tick = tokio::time::interval(Duration::from_millis(10));
        let mut events = Vec::new();
        loop {
            tick.tick().await;
            // A panic ends the test for good, so a resume doesn't restart it
            if safety.is_panicked() {
                break;
            }
            let value = *reads.lock();
            motion.tick(&[Signal::Float(value)], 0.01, &mut [], &mut events);
            for event in events.drain(..) {
                let (Value::Float(position), Some(ms)) = (event.value, event.duration_ms) else {
                    continue;
                };
                let Some(cmd) = safety.clamp_stroke(target.clone(), position, ms) else {
                    continue;
                };
                motion.command_sent(POSITION_PORT, cmd.duration_ms());
                if let Err(e) =
                    send_to_actuator(&dev, actuator, cmd.level(), cmd.duration_ms()).await
                {
                    logerr!("Send to device error: {}", e);
                }
            }
        }
    });
    tests.insert(key, (shared, task));
}

/// Ends a stroker test started by [`stroke_test`], if one is running.
pub fn stop_stroke_test(toy_id: u32, feature_index: u32) {
    if let Some((_, task)) = STROKE_TESTS.lock().remove(&(toy_id, feature_index)) {
        task.abort();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_button_level_is_range_then_intensity_then_flip() {
        let levels = LevelTweaks {
            maximum_level: 0.8,
            ..Default::default()
        };
        let safety = SafetyLayer::default();

        // Full intensity, no flip: unchanged from before
        assert_eq!(clamp_and_flip(0.5, false, levels, &safety), 0.5);
        // Range caps at 0.8 before the intensity halves it, then flip
        safety.set_intensity(0.5);
        assert!((clamp_and_flip(1.0, false, levels, &safety) - 0.4).abs() < 1e-9);
        assert_eq!(clamp_and_flip(1.0, true, levels, &safety), 0.6);
    }
}
