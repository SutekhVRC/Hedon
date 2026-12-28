import { tipAttrs } from "@/components/HoverTips";
import { useCoreEventContext } from "@/context/CoreEvents";
import { PANIC_HOTKEY } from "@/data/constants";
import { cn } from "@/lib/utils";
import { useState } from "react";

/**
 * Power and stop, two even halves at the status bar's left end, as wide as
 * the open sidebar (styles in index.css, .control-band). Power: a ring
 * that sweeps round, green, while on; part of it turns,
 * amber, while reconnecting. Stop: a square in a red ring; pressed, a
 * ripple, then ▶ until resumed, and power can't be pressed meanwhile.
 */
export default function ControlBand() {
  const {
    isEnabled,
    isReconnecting,
    toggleIsEnabled,
    isPanicked,
    panicStop,
    resumeFromPanic,
  } = useCoreEventContext();
  const [pressed, setPressed] = useState(0);
  const powerTip = isReconnecting
    ? "Reconnecting…"
    : isPanicked
      ? "Resume the toys first"
      : isEnabled
        ? "Hedon is on: click to turn off"
        : "Hedon is off: click to turn on";
  const stopTip = isPanicked
    ? "All toys are stopped: click to resume"
    : `Panic: stop all toys (${PANIC_HOTKEY})`;

  return (
    <div className="control-band">
      <button
        type="button"
        onClick={toggleIsEnabled}
        disabled={isReconnecting || isPanicked}
        aria-busy={isReconnecting}
        aria-pressed={isEnabled}
        aria-label={isEnabled ? "Turn Hedon off" : "Turn Hedon on"}
        data-tour="power"
        {...tipAttrs(powerTip, { side: "top" })}
        className={cn(
          "band-half band-power",
          isEnabled && !isReconnecting && "is-on",
          isReconnecting && "is-busy",
          isPanicked && "is-locked",
        )}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <circle className="ring" cx="12" cy="12" r="11" />
          <circle className="arc" cx="12" cy="12" r="11" />
          <path className="glyph" d="M12 6.5v5.5" />
          <path className="glyph" d="M8.2 8.6a5.2 5.2 0 1 0 7.6 0" />
        </svg>
        <span className="band-label">
          {isReconnecting ? "Connecting" : isEnabled ? "On" : "Off"}
        </span>
      </button>
      <button
        type="button"
        onClick={() => {
          setPressed((n) => n + 1);
          if (isPanicked) resumeFromPanic();
          else panicStop();
        }}
        aria-label={isPanicked ? "Resume toys" : "Panic: stop all toys"}
        data-tour="stop"
        aria-pressed={isPanicked}
        {...tipAttrs(stopTip, { side: "top" })}
        className={cn(
          "band-half band-stop",
          isPanicked && "is-stopped",
          pressed > 0 && "is-pressed",
        )}
      >
        {/* A new ripple for each press */}
        <span key={pressed} className="ripple" />
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <circle className="ring" cx="12" cy="12" r="11" />
          <rect
            className="square"
            x="7.6"
            y="7.6"
            width="8.8"
            height="8.8"
            rx="1.6"
          />
          <path className="resume" d="M10 7.6v8.8l7-4.4z" />
        </svg>
        <span className="band-label">{isPanicked ? "Resume" : "Panic"}</span>
      </button>
    </div>
  );
}
