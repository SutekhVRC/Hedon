import { NumberStepper, RangeSlider } from "@/components/Controls";
import { tipAttrs } from "@/components/HoverTips";
import {
  FlipInputIcon,
  IdleSpeedIcon,
  LinearSpeedIcon,
  RangeIcon,
} from "@/components/icons";
import { SettingsRow } from "@/components/SettingsPage";
import Switch from "@/layout/Switch";
import type { StrokerTweaks } from "@bindings/StrokerTweaks";
import * as SliderPrimitive from "@radix-ui/react-slider";

import { MoreButton, useFeatureFormContext } from "./FeatureFormContext";

/* A stroker's output: its stroke zone and speeds, with the rail. */

/** The stroker's Output section: zone, speed and the rail beside them */
export function StrokerOutput({
  position,
  advancedOpen,
  onAdvancedOpenChange,
}: {
  /** Where the toy was last sent, as the device sees it */
  position: number | undefined;
  advancedOpen: boolean;
  onAdvancedOpenChange: (open: boolean) => void;
}) {
  const { feature, setToyFeature, handleFeatureAlter } =
    useFeatureFormContext();
  const st = feature.stroker;

  /** Follows a drag without saving */
  function preview(update: Partial<StrokerTweaks>) {
    setToyFeature((f) => ({ ...f, stroker: { ...f.stroker, ...update } }));
  }

  /** Sets and saves */
  function commit(update: Partial<StrokerTweaks>) {
    setToyFeature((f) => {
      const newF = { ...f, stroker: { ...f.stroker, ...update } };
      handleFeatureAlter(newF);
      return newF;
    });
  }

  const idleOn = st.idle_position != null;
  return (
    <div className="flex gap-6">
      <div className="min-w-0 flex-1">
        <SettingsRow
          icon={RangeIcon}
          label="Stroke zone"
          tip="How far it strokes: the bottom and top of its movement."
          keywords="range length"
        >
          <RangeSlider
            label="Stroke zone"
            value={[st.bottom, st.top]}
            onChange={([bottom, top]) => preview({ bottom, top })}
            onCommit={([bottom, top]) => commit({ bottom, top })}
          />
        </SettingsRow>
        <SettingsRow
          icon={LinearSpeedIcon}
          label="Stroke speed"
          tip="Strokes a minute. Stroke goes from the slowest to the fastest as the value rises. Follow never moves faster than the fastest."
          keywords="slowest fastest"
        >
          <RangeSlider
            label="Stroke speed"
            min={5}
            max={300}
            step={5}
            scale={1}
            unit="/min"
            unitName="strokes a minute"
            marks={[5, 150, 300]}
            value={[st.slowest, st.fastest]}
            onChange={([slowest, fastest]) => preview({ slowest, fastest })}
            onCommit={([slowest, fastest]) => commit({ slowest, fastest })}
          />
        </SettingsRow>
        <MoreButton open={advancedOpen} onOpenChange={onAdvancedOpenChange} />
        {advancedOpen && (
          <>
            <SettingsRow
              icon={FlipInputIcon}
              label="Swap top and bottom"
              tip="For a toy mounted the other way up."
            >
              <Switch
                size="small"
                aria-label="Swap top and bottom"
                checked={st.swap}
                onCheckedChange={(swap) => commit({ swap })}
              />
            </SettingsRow>
            <SettingsRow
              icon={IdleSpeedIcon}
              label="Idle position"
              tip="Where it goes when nothing drives it, within the zone. Off: it stays where it stopped."
            >
              <div className="flex items-center gap-3">
                {idleOn && (
                  <NumberStepper
                    label="Idle position"
                    value={st.idle_position ?? 0}
                    min={0}
                    max={1}
                    step={0.01}
                    nudge={0.05}
                    scale={100}
                    suffix="%"
                    onCommit={(v) => commit({ idle_position: v })}
                  />
                )}
                <Switch
                  size="small"
                  aria-label="Idle position on"
                  checked={idleOn}
                  onCheckedChange={(on) =>
                    commit({ idle_position: on ? 0 : null })
                  }
                />
              </div>
            </SettingsRow>
          </>
        )}
      </div>
      <StrokeRail
        bottom={st.bottom}
        top={st.top}
        position={
          position === undefined ? undefined : st.swap ? 1 - position : position
        }
        onChange={([bottom, top]) => preview({ bottom, top })}
        onCommit={([bottom, top]) => commit({ bottom, top })}
      />
    </div>
  );
}

/**
 * The stroke zone upright, as the toy moves: drag its two handles to set
 * the zone, and a dot shows where the toy was last sent.
 */
function StrokeRail({
  bottom,
  top,
  position,
  onChange,
  onCommit,
}: {
  bottom: number;
  top: number;
  /** 0 at the bottom, 1 at the top; none while nothing was sent */
  position: number | undefined;
  onChange: (value: [number, number]) => void;
  onCommit: (value: [number, number]) => void;
}) {
  const thumb =
    "block h-2.5 w-9 rounded-full border-2 border-theme-primary bg-theme-text shadow transition-[box-shadow,transform] hover:scale-110 hover:shadow-[0_0_0_4px_rgb(var(--theme-primary)/0.2)] focus:outline-none focus-visible:shadow-[0_0_0_4px_rgb(var(--theme-primary)/0.35)]";
  return (
    <div
      className="flex shrink-0 flex-col items-center gap-2 py-2 text-[10px] font-semibold uppercase tracking-wider text-theme-muted"
      {...tipAttrs("The stroke zone. The dot is where the toy is heading.")}
    >
      <span>Top</span>
      <SliderPrimitive.Root
        orientation="vertical"
        min={0}
        max={1}
        step={0.01}
        minStepsBetweenThumbs={0}
        value={[bottom, top]}
        onValueChange={(v) => onChange([v[0], v[1]])}
        onValueCommit={(v) => onCommit([v[0], v[1]])}
        aria-label="Stroke zone"
        className="relative flex h-44 w-10 cursor-ns-resize touch-none select-none flex-col items-center"
      >
        <SliderPrimitive.Track className="relative w-2.5 grow overflow-hidden rounded-full bg-theme-border">
          <SliderPrimitive.Range className="absolute w-full rounded-full bg-theme-primary/45" />
        </SliderPrimitive.Track>
        {position !== undefined && (
          <span
            aria-hidden
            className="pointer-events-none absolute left-1/2 h-3.5 w-3.5 -translate-x-1/2 translate-y-1/2 rounded-full bg-theme-primary shadow-[0_0_10px_rgb(var(--theme-primary)/0.8)] transition-[bottom] duration-150"
            style={{ bottom: `${Math.min(1, Math.max(0, position)) * 100}%` }}
          />
        )}
        <SliderPrimitive.Thumb
          aria-label="Stroke zone bottom"
          className={thumb}
        />
        <SliderPrimitive.Thumb aria-label="Stroke zone top" className={thumb} />
      </SliderPrimitive.Root>
      <span>Bottom</span>
    </div>
  );
}
