import { tipAttrs } from "@/components/HoverTips";
import { FlipInputIcon } from "@/components/icons";
import { type LiveValues } from "@/hooks/useLiveValues";
import { cn } from "@/lib/utils";
import type { FeFeatureCheck } from "@bindings/FeFeatureCheck";
import { FeLevelTweaks } from "@bindings/FeLevelTweaks";
import type { FeVCToyFeature } from "@bindings/FeVCToyFeature";
import { DebouncedFunc, debounce } from "lodash";
import { ChevronRight } from "lucide-react";
import { Dispatch, SetStateAction, createContext, useContext } from "react";
import { type FeatureSlotProps } from "../extensions";

/* What every part of a motor's settings shares: the toy, the motor, and how to change and save it. */

export type FeatureFormContextProps = {
  feature: FeVCToyFeature;
  setToyFeature: Dispatch<SetStateAction<FeVCToyFeature>>;
  debouncedAlter: DebouncedFunc<(f: FeVCToyFeature) => void>;
  handleFeatureAlter: (f: FeVCToyFeature) => void;
  handleBool: (checked: boolean, name: keyof FeVCToyFeature) => void;
  handleLevels: (key: keyof FeLevelTweaks, value: number) => void;
  commitLevels: (levels: Partial<FeLevelTweaks>) => void;
  /** What the settings miss on the current avatar; null while unknown */
  check: FeFeatureCheck | null;
  live: LiveValues;
};

export const FeatureFormContext = createContext<FeatureFormContextProps>({
  feature: {} as FeVCToyFeature,
  setToyFeature: () => null,
  debouncedAlter: debounce(() => null, 1000),
  handleFeatureAlter: () => null,
  handleBool: () => null,
  handleLevels: () => null,
  commitLevels: () => null,
  check: null,
  live: { params: new Map(), motors: new Map() },
});

export const useFeatureFormContext = () => {
  const context = useContext(FeatureFormContext);
  if (!context) {
    throw new Error("useFeatureFormContext not within context provider");
  }
  return context;
};

/** What an extension's slot in this form is given (FeatureFormSlots) */
export function useSlotProps(): FeatureSlotProps {
  const { feature, setToyFeature, handleFeatureAlter, check } =
    useFeatureFormContext();
  function setPenetration(
    update: Partial<FeVCToyFeature["penetration_system"]>,
  ) {
    setToyFeature((f) => {
      const newF: FeVCToyFeature = {
        ...f,
        penetration_system: { ...f.penetration_system, ...update },
      };
      handleFeatureAlter(newF);
      return newF;
    });
  }
  return {
    feature,
    check,
    setSystem: (system) => setPenetration({ pen_system_type: system }),
    setInputFilter: (tags) => setPenetration({ pen_system_input_filter: tags }),
  };
}

/** Linear features are strokers: they get the stroker page */
export function isStroker(feature: FeVCToyFeature) {
  return feature.feature_type === "Linear";
}

/** Opens and closes the advanced rows */
export function MoreButton({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  return (
    <button
      type="button"
      onClick={() => onOpenChange(!open)}
      aria-expanded={open}
      className="group -mx-2.5 flex w-[calc(100%+1.25rem)] items-center gap-2 rounded-md px-2.5 py-2 text-left text-[13px] text-theme-muted transition-colors hover:text-theme-text"
    >
      <ChevronRight
        className={cn(
          "h-4 w-4 transition-transform duration-200",
          open && "rotate-90",
        )}
      />
      More
    </button>
  );
}

/** Marks a level setting while the input is flipped */
export function FlippedMarker({ flipped }: { flipped: boolean }) {
  if (!flipped) return null;
  return (
    <span
      className="text-theme-muted"
      {...tipAttrs("Input is flipped")}
      aria-label="Input is flipped"
    >
      <FlipInputIcon className="h-3.5 w-3.5" />
    </span>
  );
}
