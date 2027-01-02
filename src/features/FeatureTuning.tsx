import { NumberStepper, RangeSlider } from "@/components/Controls";
import {
  ConstantLevelIcon,
  FlipInputIcon,
  IdleSpeedIcon,
  RangeIcon,
  RateSensitivityIcon,
  RateWindDownIcon,
  SmoothingIcon,
} from "@/components/icons";
import { SettingsRow } from "@/components/SettingsPage";
import Switch from "@/layout/Switch";
import { TOOLTIP } from "../data/constants";

import { FlippedMarker, useFeatureFormContext } from "./FeatureFormContext";

/* A motor's tuning: Idle, Range, Flip, and the Smooth, Rate and Constant modes. */

export function Idle() {
  const { feature, commitLevels } = useFeatureFormContext();
  return (
    <SettingsRow
      icon={IdleSpeedIcon}
      label="Idle speed"
      tip={TOOLTIP.Idle}
      extra={<FlippedMarker flipped={feature.flip_input_float} />}
    >
      <NumberStepper
        label="Idle speed"
        value={feature.feature_levels.idle_level}
        min={0}
        max={1}
        step={0.01}
        nudge={0.05}
        scale={100}
        suffix="%"
        onCommit={(v) => commitLevels({ idle_level: v })}
      />
    </SettingsRow>
  );
}

export function Range() {
  const { feature, setToyFeature, commitLevels } = useFeatureFormContext();
  const levels = feature.feature_levels;
  return (
    <SettingsRow
      icon={RangeIcon}
      label="Range"
      tip={TOOLTIP.Range}
      keywords="minimum maximum"
      extra={<FlippedMarker flipped={feature.flip_input_float} />}
    >
      <RangeSlider
        label="Range"
        value={[levels.minimum_level, levels.maximum_level]}
        onChange={([min, max]) =>
          setToyFeature((f) => ({
            ...f,
            feature_levels: {
              ...f.feature_levels,
              minimum_level: min,
              maximum_level: max,
            },
          }))
        }
        onCommit={([min, max]) =>
          commitLevels({ minimum_level: min, maximum_level: max })
        }
      />
    </SettingsRow>
  );
}

export function FlipInput() {
  const { feature, handleBool } = useFeatureFormContext();
  return (
    <SettingsRow
      icon={FlipInputIcon}
      label="Flip input"
      tip={TOOLTIP.FlipInput}
    >
      <Switch
        size="small"
        aria-label="Flip input"
        checked={feature.flip_input_float}
        onCheckedChange={(checked) => handleBool(checked, "flip_input_float")}
      />
    </SettingsRow>
  );
}

export function Smooth() {
  const { feature, commitLevels } = useFeatureFormContext();
  return (
    <SettingsRow icon={SmoothingIcon} label="Smooth level" tip={TOOLTIP.Smooth}>
      <NumberStepper
        label="Smooth level"
        value={feature.feature_levels.smooth_rate}
        min={1}
        max={20}
        step={1}
        onCommit={(v) => commitLevels({ smooth_rate: v })}
      />
    </SettingsRow>
  );
}

export function Rate() {
  const { feature, commitLevels } = useFeatureFormContext();
  const levels = feature.feature_levels;
  return (
    <>
      <SettingsRow
        icon={RateSensitivityIcon}
        label="Rate sensitivity"
        tip={TOOLTIP.RateSensitivity}
      >
        <NumberStepper
          label="Rate sensitivity"
          value={levels.rate_sensitivity}
          min={0.25}
          max={4}
          step={0.05}
          onCommit={(v) => commitLevels({ rate_sensitivity: v })}
        />
      </SettingsRow>
      <SettingsRow
        icon={RateWindDownIcon}
        label="Rate wind-down"
        tip={TOOLTIP.Rate}
      >
        <NumberStepper
          label="Rate wind-down"
          value={levels.rate_tune}
          min={0.1}
          max={2}
          step={0.05}
          onCommit={(v) => commitLevels({ rate_tune: v })}
        />
      </SettingsRow>
    </>
  );
}

export function Constant() {
  const { feature, commitLevels } = useFeatureFormContext();
  return (
    <SettingsRow
      icon={ConstantLevelIcon}
      label="Constant level"
      tip={TOOLTIP.Constant}
    >
      <NumberStepper
        label="Constant level"
        value={feature.feature_levels.constant_level}
        min={0.01}
        max={1}
        step={0.01}
        nudge={0.05}
        scale={100}
        suffix="%"
        onCommit={(v) => commitLevels({ constant_level: v })}
      />
    </SettingsRow>
  );
}
