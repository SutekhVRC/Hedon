import { errorText } from "@/lib/errors";
import { FeVCToyFeature } from "@bindings/FeVCToyFeature";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { INVOKE } from "../data/constants";
import { useUpdateEffect } from "./useUpdateEffect";

export default function useSimulate(
  toyId: number | null,
  feature: FeVCToyFeature,
) {
  const [simulateEnabled, setSimulateEnabled] = useState(false);
  const [level, setLevel] = useState(0.5);
  // The toy's details come again whenever anything about it changes (its
  // battery, a setting), each time as a new object. Only a different toy or
  // motor starts the test over; the rest reads the newest details.
  const latest = useRef(feature);
  latest.current = feature;
  const idle = feature.feature_levels.idle_level;

  function toggleSimulate() {
    setSimulateEnabled((b) => !b);
  }

  function simulateOnValueChange(e: number) {
    setLevel(e);
  }

  function simulateOnValueCommit() {
    if (latest.current.feature_levels.idle_level == 0) {
      invokeSimulation(level);
    }
  }

  useEffect(() => {
    setSimulateEnabled(false);
    setLevel(0.5);
    // Stopping goes to this motor, even once another one is showing
    const shown = latest.current;
    return () => {
      if (shown.feature_levels.idle_level == 0) {
        invokeSimulation(0, true, shown);
      }
    };
  }, [toyId, feature.feature_index, feature.feature_type, idle > 0]);

  useUpdateEffect(() => {
    if (latest.current.feature_levels.idle_level == 0) {
      if (simulateEnabled) invokeSimulation(level);
      else invokeSimulation(0, true);
    }
  }, [simulateEnabled, level]);

  async function invokeSimulation(
    floatLevel: number,
    isEnableDisable: boolean = false,
    target: FeVCToyFeature = latest.current,
  ) {
    if (toyId == null) return;
    try {
      await invoke(INVOKE.SIMULATE_TOY_FEATURE, {
        toyId,
        featureIndex: target.feature_index,
        featureType: target.feature_type,
        floatLevel,
        stop: isEnableDisable,
      });
    } catch (e) {
      toast.error(`Couldn't run the test\n${errorText(e)}`);
    }
  }

  if (toyId == null || idle > 0)
    return {
      simulateEnabled: null,
      simulateLevel: null,
      toggleSimulate: () => null,
      simulateOnValueChange: () => null,
      simulateOnValueCommit: () => null,
    };
  else
    return {
      simulateEnabled,
      simulateLevel: level,
      toggleSimulate,
      simulateOnValueChange,
      simulateOnValueCommit,
    };
}
