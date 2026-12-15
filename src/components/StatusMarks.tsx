import type { StatusLight } from "@/extensions/types";
import { cn } from "@/lib/utils";
import type { ReactNode } from "react";

/*
 * How things are going, shown without a coloured dot. Each place picks
 * what fits it: an icon's own colour, a few dots, the Hedon mark's ring
 * turning while something is on its way, a "!" for a problem, a battery
 * bar. All of them are small and quiet, and still with reduced motion.
 */

/** An icon's colour for a light: the theme's while fine, grey while off */
export const LIGHT_ICON: Record<StatusLight, string> = {
  ok: "text-theme-primary",
  partial: "text-theme-warning",
  problem: "text-theme-danger",
  off: "text-theme-muted",
};

/**
 * The same in the status bar, where colour is kept for what needs a look:
 * the text's colour while fine, grey while off or on its way, red a problem
 */
export const QUIET_ICON: Record<StatusLight, string> = {
  ok: "text-theme-text/85",
  partial: "text-theme-muted",
  problem: "text-theme-danger",
  off: "text-theme-muted/60",
};

/**
 * An icon with its light shown on it: the icon's colour, the mark's ring
 * turning around it while partly there (connecting, waiting), and a "!"
 * on a problem. `children` is the icon, sized by its caller.
 */
export function LitIcon({
  light,
  children,
  cutout = "ring-theme-background",
  plain = false,
  quiet = false,
  className,
}: {
  light: StatusLight;
  children: ReactNode;
  /** The ring around the "!" badge: the colour behind the icon */
  cutout?: string;
  /** Only the colour: something beside it shows the rest */
  plain?: boolean;
  /** The status bar's colours (QUIET_ICON) */
  quiet?: boolean;
  className?: string;
}) {
  return (
    <span
      className={cn(
        "relative inline-grid shrink-0 place-items-center transition-colors",
        (quiet ? QUIET_ICON : LIGHT_ICON)[light],
        className,
      )}
    >
      {children}
      {!plain && light === "partial" && <TurningRing />}
      {!plain && light === "problem" && <ProblemBadge cutout={cutout} />}
    </span>
  );
}

/**
 * The Hedon mark's dashed ring, turning slowly around an icon: something is
 * on its way (connecting, waiting for VRChat)
 */
export function TurningRing({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      aria-hidden="true"
      className={cn(
        "status-turning pointer-events-none absolute -inset-[5px] opacity-70",
        className,
      )}
    >
      <circle
        cx="12"
        cy="12"
        r="10.5"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.2"
        strokeLinecap="round"
        strokeDasharray="11.5 5"
      />
    </svg>
  );
}

/** A small "!" on an icon's corner: something needs looking at */
export function ProblemBadge({
  cutout = "ring-theme-background",
}: {
  cutout?: string;
}) {
  return (
    <span
      aria-hidden="true"
      className={cn(
        "absolute -bottom-1 -right-1.5 grid h-[11px] w-[11px] place-items-center rounded-full bg-theme-danger text-[8px] font-black leading-none text-theme-background ring-2",
        cutout,
      )}
    >
      !
    </span>
  );
}

/** Three small dots beside an icon, rising one after the other: waiting */
export function WaitingDots({ className }: { className?: string }) {
  return (
    <span
      aria-hidden="true"
      className={cn(
        "live-dots inline-flex h-2 items-center gap-[2px] text-theme-muted",
        className,
      )}
    >
      {[0, 1, 2].map((i) => (
        <span key={i} className="h-[3px] w-[3px] rounded-full bg-current" />
      ))}
    </span>
  );
}

/** A small chain link beside an icon: connected */
export function LinkedMark({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 12 12"
      aria-hidden="true"
      className={cn("h-3 w-3 text-theme-text/85", className)}
    >
      <g
        fill="none"
        stroke="currentColor"
        strokeWidth="1.4"
        strokeLinecap="round"
      >
        <path d="M5.2 3.6 6.4 2.4a2.3 2.3 0 0 1 3.2 3.2L8.4 6.8" />
        <path d="M6.8 8.4 5.6 9.6a2.3 2.3 0 0 1-3.2-3.2l1.2-1.2" />
        <path d="m4.6 7.4 2.8-2.8" />
      </g>
    </svg>
  );
}

/** A small arrow pointing up: an update is ready */
export function UpdateArrow({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 12 12"
      aria-hidden="true"
      className={cn("h-3 w-3 text-theme-primary", className)}
    >
      <path
        d="M6 10V2.5M2.75 5.5 6 2.25 9.25 5.5"
        fill="none"
        stroke="currentColor"
        strokeWidth="1.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}

/**
 * A battery's level as a short bar: its length the charge, its colour
 * from the theme's danger (empty) to its success (full)
 */
export function BatteryBar({
  level,
  color,
  className,
}: {
  /** 0 to 1 */
  level: number;
  /** The fill's colour for this level */
  color: string;
  className?: string;
}) {
  return (
    <span
      aria-hidden="true"
      className={cn(
        "block h-[3px] w-4 overflow-hidden rounded-full bg-theme-border/70",
        className,
      )}
    >
      <span
        className="block h-full rounded-full transition-[width] duration-500"
        style={{
          width: `${Math.max(8, Math.round(level * 100))}%`,
          background: color,
        }}
      />
    </span>
  );
}
