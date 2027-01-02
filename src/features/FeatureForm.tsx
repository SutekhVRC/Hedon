import AvatarStatus from "@/components/AvatarStatus";
import { tipAttrs } from "@/components/HoverTips";
import { ParametersIcon, ToysIcon } from "@/components/icons";
import { SettingsSection } from "@/components/SettingsPage";
import { useFeatureCheck } from "@/context/AvatarCatalog";
import { motorId, type LiveValues } from "@/hooks/useLiveValues";
import Switch from "@/layout/Switch";
import { FeLevelTweaks } from "@bindings/FeLevelTweaks";
import { FeVCToy } from "@bindings/FeVCToy";
import type { FeVCToyFeature } from "@bindings/FeVCToyFeature";
import { debounce } from "lodash";
import { useCallback, useState } from "react";
import { createPortal } from "react-dom";
import { handleFeatureAlter as handleToyFeatureAlter } from "../hooks/useToys";

import {
  FeatureFormContext,
  MoreButton,
  isStroker,
} from "./FeatureFormContext";
import { InputFilter, InputProcessor, Parameters } from "./FeatureInputs";
import {
  Constant,
  FlipInput,
  Idle,
  Range,
  Rate,
  Smooth,
} from "./FeatureTuning";
import { StrokerOutput } from "./StrokerOutput";

type ToyFeatureFormProps = {
  toy: FeVCToy;
  selectedIndex: number;
  /** Live parameter values and motor levels */
  live: LiveValues;
  /** Where its on switch goes (the end of the toy page's motor tabs) */
  switchSlot: HTMLElement | null;
  /** Whether the advanced rows are shown (kept by the toy page) */
  advancedOpen: boolean;
  onAdvancedOpenChange: (open: boolean) => void;
};

export default function FeatureForm({
  toy,
  selectedIndex,
  live,
  switchSlot,
  advancedOpen,
  onAdvancedOpenChange,
}: ToyFeatureFormProps) {
  const [feature, setToyFeature] = useState(
    toy.features[selectedIndex] ?? toy.features[0],
  );

  // Only need debounce for input fields, levels work with onValueCommit
  // Fast debounce because otherwise we'd have to merge with other updates
  const debouncedAlter = useCallback(
    debounce((f) => handleFeatureAlter(f), 100),
    [],
  );

  function handleFeatureAlter(feature: FeVCToyFeature) {
    handleToyFeatureAlter(toy, feature);
  }

  function handleBool(checked: boolean, name: keyof FeVCToyFeature) {
    setToyFeature((f) => {
      const newF = { ...f, [name]: checked } as FeVCToyFeature;
      handleFeatureAlter(newF);
      return newF;
    });
  }

  function handleLevels(key: keyof FeLevelTweaks, value: number) {
    setToyFeature((feature) => {
      return {
        ...feature,
        feature_levels: { ...feature.feature_levels, [key]: value },
      };
    });
  }

  // Set levels and send them to the backend in one go (used by typed values)
  function commitLevels(newLevels: Partial<FeLevelTweaks>) {
    setToyFeature((f) => {
      const newF = {
        ...f,
        feature_levels: { ...f.feature_levels, ...newLevels },
      };
      handleFeatureAlter(newF);
      return newF;
    });
  }

  const tweakSliders = feature.osc_parameters.reduce(
    (seenModes, oscParam) => {
      seenModes.add(oscParam.processing_mode);
      return seenModes;
    },
    new Set<string>([feature.penetration_system.pen_system_processing_mode]),
  );

  const check = useFeatureCheck(feature);

  return (
    <FeatureFormContext.Provider
      value={{
        feature,
        setToyFeature,
        debouncedAlter,
        handleFeatureAlter,
        handleBool,
        handleLevels,
        commitLevels,
        check,
        live,
      }}
    >
      {switchSlot &&
        createPortal(
          <label
            className="flex cursor-pointer items-center"
            {...tipAttrs(
              feature.feature_enabled
                ? "On: this motor follows its settings"
                : "Off: this motor stays still",
            )}
          >
            <Switch
              aria-label="Motor on"
              checked={feature.feature_enabled}
              onCheckedChange={(checked) =>
                handleBool(checked, "feature_enabled")
              }
            />
          </label>,
          switchSlot,
        )}
      <SettingsSection
        id="input"
        title="Input"
        Icon={ParametersIcon}
        aside={<AvatarStatus />}
        body={
          <>
            <Parameters />
            <InputProcessor />
            <InputFilter />
          </>
        }
      />
      <SettingsSection
        id="output"
        title="Output"
        Icon={ToysIcon}
        body={
          isStroker(feature) ? (
            <StrokerOutput
              position={live.motors.get(motorId(toy, feature))}
              advancedOpen={advancedOpen}
              onAdvancedOpenChange={onAdvancedOpenChange}
            />
          ) : (
            <>
              <Range />
              <MoreButton
                open={advancedOpen}
                onOpenChange={onAdvancedOpenChange}
              />
              {advancedOpen && (
                <>
                  <Idle />
                  <FlipInput />
                  {tweakSliders.has("Smooth") && <Smooth />}
                  {tweakSliders.has("Rate") && <Rate />}
                  {tweakSliders.has("Constant") && <Constant />}
                </>
              )}
            </>
          )
        }
      />
    </FeatureFormContext.Provider>
  );
}
