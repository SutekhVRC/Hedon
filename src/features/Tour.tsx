import { useCoreEventContext } from "@/context/CoreEvents";
import { PANIC_HOTKEY } from "@/data/constants";
import { appExtensions } from "@/extensions";
import type { TourStep } from "@/extensions/types";
import Button from "@/layout/Button";
import KeyBar from "@/layout/KeyBar";
import { cn } from "@/lib/utils";
import {
  createContext,
  type CSSProperties,
  ReactNode,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
} from "react";
import { createPortal } from "react-dom";

/*
 * The first-start tour: one control at a time, a card beside it saying what
 * it's for, and an arrow from the card to it. It shows once, on a new config
 * (tour_seen in Config.json; one saved before the tour existed counts as
 * seen), and again from Settings > General or the getting-started screen.
 *
 * A stop finds its control by its data-tour mark. If the control isn't
 * there (or isn't showing), its card sits in the middle instead. An app
 * built on Hedon adds its own stops (AppExtensions.tourSteps) before the
 * last one.
 */

const OPENING: TourStep = {
  id: "welcome",
  title: "Welcome to Hedon",
  text: "A quick look around. It takes about a minute, and you can skip it any time.",
};

const STOPS: TourStep[] = [
  {
    id: "power",
    target: "power",
    title: "Turn Hedon on",
    text: "While it's on, Hedon listens to VRChat and drives your toys.",
  },
  {
    id: "find-toys",
    target: "find-toys",
    title: "Find your toys",
    text: "Searches for toys over Bluetooth or Intiface. Found toys are listed above it, and clicking one opens its settings.",
  },
  {
    id: "stop",
    target: "stop",
    title: "Stop everything",
    text: `Stops every toy at once, and a second click resumes them. ${PANIC_HOTKEY} and the tray menu do the same.`,
  },
  {
    id: "status",
    target: "status",
    title: "See how it's going",
    text: "Whether VRChat's data is arriving and how your toys are doing. Click an icon for more.",
  },
  {
    id: "settings",
    target: "settings",
    title: "Settings",
    text: "Your VRChat connection, themes and more. Hover a setting for its book icon, which opens that part of the guide.",
  },
];

const CLOSING: TourStep = {
  id: "done",
  title: "You're all set",
  text: "Turn Hedon on and find a toy to get started. You can take this tour again from Settings > General.",
};

const TOUR: TourStep[] = [
  OPENING,
  ...STOPS,
  ...(appExtensions.tourSteps ?? []),
  CLOSING,
];

/** Room between the control and its card, where the arrow goes: each stop
 * gets its own within this range (see arrowStyle) */
const REACH = [52, 84] as const;
/** Room kept from the window's edges */
const EDGE = 14;
const CARD_WIDTH = 288;

type Rect = { top: number; left: number; width: number; height: number };

const TourContext = createContext<{ start: () => void }>({
  start: () => undefined,
});

/** Starts the tour from anywhere in the app */
export function useTour() {
  return useContext(TourContext);
}

export function TourProvider({ children }: { children: ReactNode }) {
  const { config, saveConfig } = useCoreEventContext();
  const [step, setStep] = useState<number | null>(null);
  // Only the config Hedon starts with decides: a reset or a later save
  // doesn't start it again
  const decided = useRef(false);
  useEffect(() => {
    if (!config || decided.current) return;
    decided.current = true;
    if (!config.tour_seen) setStep(0);
  }, [config]);

  const start = useCallback(() => setStep(0), []);
  const close = () => {
    setStep(null);
    if (config && !config.tour_seen) void saveConfig({ tour_seen: true });
  };

  return (
    <TourContext.Provider value={{ start }}>
      {children}
      {step != null &&
        createPortal(
          <Tour step={step} onStep={setStep} onClose={close} />,
          document.body,
        )}
    </TourContext.Provider>
  );
}

function Tour({
  step,
  onStep,
  onClose,
}: {
  step: number;
  onStep: (step: number) => void;
  onClose: () => void;
}) {
  const stop = TOUR[step];
  const last = step === TOUR.length - 1;
  const lit = useTargetRect(stop.target);
  const card = useRef<HTMLDivElement>(null);
  const next = useRef<HTMLButtonElement>(null);
  const [cardHeight, setCardHeight] = useState(160);
  useWindowSize();

  useLayoutEffect(() => {
    if (card.current) setCardHeight(card.current.offsetHeight);
  }, [step]);

  // Next takes the focus at each stop, so Enter goes on
  useEffect(() => next.current?.focus(), [step]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      else if (e.key === "ArrowRight" && !last) onStep(step + 1);
      else if (e.key === "ArrowLeft" && step > 0) onStep(step - 1);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [step, last, onStep, onClose]);

  const style = arrowStyle(stop.id);
  const place = placeCard(lit, cardHeight, style.reach);
  const arrow = lit && arrowPath(lit, place, cardHeight, style);

  return (
    // Covers the window, so nothing underneath takes a click meanwhile.
    // Dimmed only for the stops without a control, so a lit one stays bright
    <div className={cn("fixed inset-0 z-[70]", !lit && "bg-black/50")}>
      {arrow && (
        <svg
          key={`arrow-${step}`}
          aria-hidden
          className="tour-arrow pointer-events-none fixed inset-0 h-full w-full overflow-visible"
          style={
            {
              "--nx": `${arrow.nudge.x}px`,
              "--ny": `${arrow.nudge.y}px`,
            } as CSSProperties
          }
        >
          <g className="tour-arrow-nudge">
            <path className="tour-arrow-line" d={arrow.line} pathLength={1} />
            <path className="tour-arrow-head" d={arrow.head} />
          </g>
        </svg>
      )}
      <div
        key={`card-${step}`}
        ref={card}
        role="dialog"
        aria-modal="true"
        aria-labelledby="tour-title"
        aria-describedby="tour-text"
        className="tour-card fixed flex flex-col gap-2 rounded-xl border border-theme-border bg-theme-raised p-4 text-sm text-theme-text shadow-theme-tooltip"
        style={{ width: CARD_WIDTH, top: place.top, left: place.left }}
      >
        <div id="tour-title" className="font-semibold">
          {stop.title}
        </div>
        <p id="tour-text" className="leading-relaxed text-theme-muted">
          {stop.text}
        </p>
        <div className="mt-1 flex items-center gap-2">
          <span className="text-xs tabular-nums text-theme-muted">
            {step + 1} of {TOUR.length}
          </span>
          <span className="flex-1" />
          <KeyBar>
            {!last && (
              <Button variant="secondary" size="sm" onClick={onClose}>
                Skip
              </Button>
            )}
            {step > 0 && (
              <Button
                variant="secondary"
                size="sm"
                onClick={() => onStep(step - 1)}
              >
                Back
              </Button>
            )}
            <Button
              ref={next}
              size="sm"
              onClick={() => (last ? onClose() : onStep(step + 1))}
            >
              {last ? "Done" : "Next"}
            </Button>
          </KeyBar>
        </div>
      </div>
    </div>
  );
}

/** Renders again when the window is resized, so the card stays inside it */
function useWindowSize() {
  const [, setSize] = useState(0);
  useEffect(() => {
    const onResize = () => setSize((n) => n + 1);
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);
}

/**
 * Where the control marked `target` is in the window, followed while it
 * moves (the sidebar collapsing, the window resizing); null without one, or
 * while it isn't showing. The control is lit meanwhile
 */
function useTargetRect(target: string | undefined): Rect | null {
  const [rect, setRect] = useState<Rect | null>(null);
  useLayoutEffect(() => {
    if (!target) {
      setRect(null);
      return;
    }
    // A control below the fold (a long toy list) is brought into view once
    document
      .querySelector(`[data-tour="${target}"]`)
      ?.scrollIntoView({ block: "nearest" });
    let frame = 0;
    let previous = "";
    // The control is lit while pointed at (data-tour-lit, in index.css). An
    // attribute React doesn't own, so the control's own renders keep it
    let litEl: HTMLElement | null = null;
    const light = (el: HTMLElement | null) => {
      if (el === litEl) return;
      litEl?.removeAttribute("data-tour-lit");
      el?.setAttribute("data-tour-lit", "");
      litEl = el;
    };
    const look = () => {
      const el = document.querySelector<HTMLElement>(`[data-tour="${target}"]`);
      light(el);
      const r = el?.getBoundingClientRect();
      const next =
        r && r.width > 0 && r.height > 0
          ? { top: r.top, left: r.left, width: r.width, height: r.height }
          : null;
      const key = JSON.stringify(next);
      if (key !== previous) {
        previous = key;
        setRect(next);
      }
      frame = requestAnimationFrame(look);
    };
    look();
    return () => {
      cancelAnimationFrame(frame);
      light(null);
    };
  }, [target]);
  return rect;
}

type Side = "right" | "above" | "below" | "middle";
type Place = { top: number; left: number; side: Side };

/**
 * The card's place: beside the control where there's room (the
 * sidebar's), else above it (the status bar's), else below; in the middle
 * without one. Always inside the window.
 */
function placeCard(lit: Rect | null, height: number, reach: number): Place {
  const w = window.innerWidth;
  const h = window.innerHeight;
  const keep = (value: number, size: number, room: number) =>
    Math.max(EDGE, Math.min(value, room - size - EDGE));
  if (!lit)
    return {
      top: keep((h - height) / 2, height, h),
      left: keep((w - CARD_WIDTH) / 2, CARD_WIDTH, w),
      side: "middle",
    };
  const right = lit.left + lit.width + reach;
  // Near the bottom (the status bar), the card goes above instead, so it
  // doesn't sit over the rest of the bar
  const low = lit.top > h * 0.75;
  if (!low && w - right >= CARD_WIDTH + EDGE)
    return {
      top: keep(lit.top + lit.height / 2 - height / 2, height, h),
      left: right,
      side: "right",
    };
  const above = lit.top - reach - height;
  return above >= EDGE
    ? { top: above, left: keep(lit.left, CARD_WIDTH, w), side: "above" }
    : {
        top: keep(lit.top + lit.height + reach, height, h),
        left: keep(lit.left, CARD_WIDTH, w),
        side: "below",
      };
}

type ArrowStyle = {
  /** Room between the control and the card */
  reach: number;
  /** How far each half of the curve bends off the straight line, as a
   * share of its length, and to which side: the same sign is one arc,
   * opposite signs an S */
  bendStart: number;
  bendEnd: number;
  /** How far onto the control the tip lands, 0 (its edge) to 1 */
  onto: number;
};

/**
 * Each stop's own arrow, from its id: the same every time it shows, but
 * not the same as the next stop's
 */
function arrowStyle(id: string): ArrowStyle {
  let seed = 2166136261;
  for (const ch of id) seed = Math.imul(seed ^ ch.charCodeAt(0), 16777619);
  const next = () => {
    seed = Math.imul(seed ^ (seed >>> 15), 2246822507);
    seed = Math.imul(seed ^ (seed >>> 13), 3266489909);
    return ((seed ^= seed >>> 16) >>> 0) / 4294967296;
  };
  const between = (lo: number, hi: number) => lo + (hi - lo) * next();
  const side = next() < 0.5 ? -1 : 1;
  // Mostly one arc; now and then an S
  const s = next() < 0.3 ? -side : side;
  return {
    reach: between(REACH[0], REACH[1]),
    bendStart: side * between(0.16, 0.32),
    bendEnd: s * between(0.1, 0.22),
    onto: between(0.3, 0.55),
  };
}

/**
 * A curved arrow from the card's edge onto the control, and the small way
 * it nudges towards it
 */
function arrowPath(lit: Rect, place: Place, height: number, style: ArrowStyle) {
  const within = (v: number, lo: number, hi: number) =>
    Math.max(lo, Math.min(v, hi));
  let s: [number, number];
  let e: [number, number];
  if (place.side === "right") {
    const midY = lit.top + lit.height / 2;
    s = [place.left - 8, within(midY, place.top + 24, place.top + height - 24)];
    // Onto the control from its right edge, no further than 40px for a long
    // row, where its words are
    e = [lit.left + lit.width - Math.min(lit.width * style.onto, 40), midY];
  } else {
    const x = within(
      lit.left + lit.width / 2,
      place.left + 28,
      place.left + CARD_WIDTH - 28,
    );
    const up = place.side === "below";
    s = [x, up ? place.top - 8 : place.top + height + 8];
    const ex = within(
      x + style.bendEnd * 60,
      lit.left + 12,
      lit.left + lit.width - 12,
    );
    const into = lit.height * style.onto;
    e = [ex, up ? lit.top + lit.height - into : lit.top + into];
  }
  // Control points a third and two thirds along, pushed off the line
  const dx = e[0] - s[0];
  const dy = e[1] - s[1];
  const len = Math.hypot(dx, dy) || 1;
  const [px, py] = [-dy / len, dx / len];
  const c1 = [
    s[0] + dx / 3 + px * style.bendStart * len,
    s[1] + dy / 3 + py * style.bendStart * len,
  ];
  const c2 = [
    s[0] + (dx * 2) / 3 + px * style.bendEnd * len,
    s[1] + (dy * 2) / 3 + py * style.bendEnd * len,
  ];
  const angle = Math.atan2(e[1] - c2[1], e[0] - c2[0]);
  const wing = (turn: number) =>
    `${e[0] - 11 * Math.cos(angle + turn)} ${e[1] - 11 * Math.sin(angle + turn)}`;
  return {
    line: `M ${s[0]} ${s[1]} C ${c1[0]} ${c1[1]} ${c2[0]} ${c2[1]} ${e[0]} ${e[1]}`,
    head: `M ${wing(0.55)} L ${e[0]} ${e[1]} L ${wing(-0.55)}`,
    nudge: { x: 4 * Math.cos(angle), y: 4 * Math.sin(angle) },
  };
}

/** For the getting-started screen: starts the tour */
export function TourLink({ className }: { className?: string }) {
  const { start } = useTour();
  return (
    <button
      type="button"
      onClick={start}
      className={cn(
        "text-xs text-theme-muted underline-offset-2 hover:text-theme-text hover:underline",
        className,
      )}
    >
      Take a quick tour
    </button>
  );
}
