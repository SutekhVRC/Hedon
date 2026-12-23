import { useCoreEventContext } from "@/context/CoreEvents";
import { PANIC_HOTKEY } from "@/data/constants";
import { appExtensions } from "@/extensions";
import type { TourStep, WalkStep, Walkthrough } from "@/extensions/types";
import {
  CONNECT_TOY,
  FIX_VRCHAT,
  OWN_PARAMETER,
  SET_UP_SPS,
  USE_INTIFACE,
} from "@/features/walkthroughs";
import Button from "@/layout/Button";
import KeyBar from "@/layout/KeyBar";
import { cn } from "@/lib/utils";
import { Check, ChevronRight } from "lucide-react";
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
 *
 * A stop can offer walkthroughs (walkthroughs.ts): the same card and
 * arrow, but the app stays usable, and each step waits for the user to do
 * it before going on.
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
    target: "toys",
    title: "Find your toys",
    text: "Your toys are here, with Look for toys under their list to search over Bluetooth or Intiface. Click a toy for its settings.",
    walkthroughs: [CONNECT_TOY, USE_INTIFACE, SET_UP_SPS, OWN_PARAMETER],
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
    walkthroughs: [FIX_VRCHAT],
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
/** The status bar's height, kept clear by a walkthrough's card at the foot */
const STATUS_BAR = 40;

type Rect = { top: number; left: number; width: number; height: number };

type Walking = {
  walkthrough: Walkthrough;
  steps: WalkStep[];
  at: number;
  /** The tour's stop it was started from, to go back to */
  from: number | null;
};

const TourContext = createContext<{
  start: () => void;
  walk: (walkthrough: Walkthrough) => void;
}>({
  start: () => undefined,
  walk: () => undefined,
});

/** Starts the tour, or a walkthrough, from anywhere in the app */
export function useTour() {
  return useContext(TourContext);
}

export function TourProvider({ children }: { children: ReactNode }) {
  const { config, saveConfig } = useCoreEventContext();
  const [step, setStep] = useState<number | null>(null);
  const [walking, setWalking] = useState<Walking | null>(null);
  // Only the config Hedon starts with decides: a reset or a later save
  // doesn't start it again
  const decided = useRef(false);
  useEffect(() => {
    if (!config || decided.current) return;
    decided.current = true;
    if (!config.tour_seen) setStep(0);
  }, [config]);

  const start = useCallback(() => {
    setWalking(null);
    setStep(0);
  }, []);
  const walkFrom = useCallback(
    (walkthrough: Walkthrough, from: number | null) => {
      setStep(null);
      setWalking({ walkthrough, steps: walkthrough.steps(), at: 0, from });
    },
    [],
  );
  const walk = useCallback(
    (walkthrough: Walkthrough) => walkFrom(walkthrough, null),
    [walkFrom],
  );
  const close = () => {
    setStep(null);
    setWalking(null);
    if (config && !config.tour_seen) void saveConfig({ tour_seen: true });
  };

  return (
    <TourContext.Provider value={{ start, walk }}>
      {children}
      {step != null &&
        createPortal(
          <Tour
            step={step}
            onStep={setStep}
            onWalk={(w) => walkFrom(w, step)}
            onClose={close}
          />,
          document.body,
        )}
      {walking &&
        createPortal(
          <Walk
            walking={walking}
            onStep={(at) => setWalking((w) => w && { ...w, at })}
            onWalk={(w) => walkFrom(w, walking.from)}
            onBack={
              walking.from == null
                ? undefined
                : () => {
                    setStep(walking.from);
                    setWalking(null);
                  }
            }
            onClose={close}
          />,
          document.body,
        )}
    </TourContext.Provider>
  );
}

function Tour({
  step,
  onStep,
  onWalk,
  onClose,
}: {
  step: number;
  onStep: (step: number) => void;
  onWalk: (walkthrough: Walkthrough) => void;
  onClose: () => void;
}) {
  const stop = TOUR[step];
  const last = step === TOUR.length - 1;
  const next = useRef<HTMLButtonElement>(null);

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

  return (
    <Guide
      stop={stop}
      stepKey={`tour-${step}`}
      blocking
      body={<WalkList walkthroughs={stop.walkthroughs} onWalk={onWalk} />}
      footer={
        <>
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
        </>
      }
    />
  );
}

/** Walkthroughs to start, as rows under "Hold my hand" */
function WalkList({
  walkthroughs,
  onWalk,
}: {
  walkthroughs?: Walkthrough[];
  onWalk: (walkthrough: Walkthrough) => void;
}) {
  if (!walkthroughs?.length) return null;
  return (
    <div className="flex flex-col gap-1">
      <div className="text-xs text-theme-muted">Hold my hand</div>
      {walkthroughs.map((w) => (
        <button
          key={w.id}
          type="button"
          onClick={() => onWalk(w)}
          className="group flex h-9 items-center gap-2 rounded-lg bg-theme-surface px-3 text-left transition-colors hover:bg-theme-primary/15"
        >
          <span className="flex-1">{w.label}</span>
          <ChevronRight className="h-4 w-4 text-theme-muted transition-transform group-hover:translate-x-0.5 group-hover:text-theme-primary" />
        </button>
      ))}
    </div>
  );
}

/** How long a done step shows its tick before the next */
const DONE_PAUSE = 700;

/**
 * A walkthrough: the app stays usable, and each step goes on by itself
 * once it's done (one done already is passed over)
 */
function Walk({
  walking,
  onStep,
  onWalk,
  onBack,
  onClose,
}: {
  walking: Walking;
  onStep: (at: number) => void;
  onWalk: (walkthrough: Walkthrough) => void;
  onBack?: () => void;
  onClose: () => void;
}) {
  const { steps, at } = walking;
  const step = steps[at];
  const last = at === steps.length - 1;
  // Read as the step shows (a last step can say how it went)
  const read = (s: string | (() => string)) =>
    typeof s === "function" ? s() : s;
  const stop = { ...step, title: read(step.title), text: read(step.text) };
  const [done, setDone] = useState(false);

  useEffect(() => {
    setDone(false);
    if (!last && stop.skip?.()) {
      onStep(at + 1);
      return;
    }
    const check = stop.done;
    if (!check) return;
    if (check()) {
      if (!last) onStep(at + 1);
      return;
    }
    let frame = 0;
    let timer = 0;
    const look = () => {
      if (check()) {
        setDone(true);
        timer = window.setTimeout(() => onStep(at + 1), DONE_PAUSE);
        return;
      }
      frame = requestAnimationFrame(look);
    };
    frame = requestAnimationFrame(look);
    return () => {
      cancelAnimationFrame(frame);
      clearTimeout(timer);
    };
    // A step's own check, once per step
  }, [walking.walkthrough.id, at]);

  // Escape stops it only from its own card: elsewhere it closes the app's
  // pop-ups (a select's list, Test's panel), which the steps use
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const onCard =
        e.target instanceof Element && e.target.closest(".tour-card");
      if (e.key === "Escape" && onCard) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <Guide
      stop={stop}
      stepKey={`${walking.walkthrough.id}-${at}`}
      eyebrow={walking.walkthrough.label}
      body={
        <WalkList
          walkthroughs={last ? walking.walkthrough.next : step.offers}
          onWalk={onWalk}
        />
      }
      title={
        done ? (
          <span className="flex items-center gap-1.5">
            <Check className="h-4 w-4 text-theme-success" />
            {stop.title}
          </span>
        ) : undefined
      }
      footer={
        <>
          {!last && (
            <span className="text-xs tabular-nums text-theme-muted">
              {at + 1} of {steps.length}
            </span>
          )}
          <span className="flex-1" />
          <KeyBar>
            {last ? (
              <>
                {onBack && (
                  <Button variant="secondary" size="sm" onClick={onBack}>
                    Back to the tour
                  </Button>
                )}
                <Button size="sm" onClick={onClose}>
                  Done
                </Button>
              </>
            ) : (
              <>
                <Button variant="secondary" size="sm" onClick={onClose}>
                  Stop
                </Button>
                <Button
                  variant={stop.done ? "secondary" : "primary"}
                  size="sm"
                  onClick={() => onStep(at + 1)}
                >
                  {stop.done ? "Skip" : "Next"}
                </Button>
              </>
            )}
          </KeyBar>
        </>
      }
    />
  );
}

/**
 * A stop's card beside its control, with an arrow to it. Blocking covers
 * the window so nothing underneath takes a click (the tour); otherwise the
 * app stays usable around the card (a walkthrough)
 */
function Guide({
  stop,
  stepKey,
  blocking = false,
  title,
  eyebrow,
  body,
  footer,
}: {
  stop: {
    id: string;
    target?: string;
    aim?: string;
    title: string;
    text: string;
  };
  /** Changes at each step, so the card and arrow play in again */
  stepKey: string;
  blocking?: boolean;
  /** In place of the stop's title (e.g. with a tick) */
  title?: ReactNode;
  /** A small line over the title (the walkthrough's name) */
  eyebrow?: ReactNode;
  body?: ReactNode;
  footer: ReactNode;
}) {
  const lit = useTargetRect(stop.target, stop.aim);
  const card = useRef<HTMLDivElement>(null);
  const [cardHeight, setCardHeight] = useState(160);
  useWindowSize();

  useLayoutEffect(() => {
    if (card.current) setCardHeight(card.current.offsetHeight);
  }, [stepKey]);

  const style = arrowStyle(stop.id);
  const place = placeCard(lit, cardHeight, style.reach, !blocking);
  const arrow = lit && arrowPath(lit, place, cardHeight, style);

  return (
    // Dimmed only for the stops without a control, so a lit one stays bright.
    // A walkthrough's card sits under pop-ups (z-50: Test's panel, a
    // select's list), so one opened from the lit control isn't hidden
    <div
      className={cn(
        "fixed inset-0",
        blocking ? "z-[70]" : "pointer-events-none z-[45]",
        blocking && !lit && "bg-black/50",
      )}
    >
      {arrow && (
        <svg
          key={`arrow-${stepKey}`}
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
        key={`card-${stepKey}`}
        ref={card}
        role="dialog"
        aria-modal={blocking}
        aria-labelledby="tour-title"
        aria-describedby="tour-text"
        className="tour-card pointer-events-auto fixed flex flex-col gap-2 rounded-xl bg-theme-raised p-4 text-sm text-theme-text shadow-theme-tooltip"
        style={{ width: CARD_WIDTH, top: place.top, left: place.left }}
      >
        {eyebrow && (
          <div className="-mb-1 text-xs text-theme-muted">{eyebrow}</div>
        )}
        <div id="tour-title" className="font-semibold">
          {title ?? stop.title}
        </div>
        <p id="tour-text" className="leading-relaxed text-theme-muted">
          {stop.text}
        </p>
        {body}
        <div className="mt-1 flex items-center gap-2">{footer}</div>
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
function useTargetRect(target: string | undefined, aim?: string): Rect | null {
  const [rect, setRect] = useState<Rect | null>(null);
  useLayoutEffect(() => {
    if (!target) {
      setRect(null);
      return;
    }
    let frame = 0;
    // A control out of view or near the window's edge (a long toy list, a
    // Settings row) is scrolled towards the middle once, when it's first
    // there (it can appear during a walkthrough's step)
    let shown = false;
    const show = (el: HTMLElement) => {
      shown = true;
      const r = el.getBoundingClientRect();
      const room = 96;
      const near = r.top < room || r.bottom > window.innerHeight - room;
      // Only inside something that scrolls: the status bar's controls are
      // always at the edge, and the window itself mustn't move
      const box = near ? scroller(el) : null;
      if (box) {
        // That one only (scrollIntoView would nudge every ancestor too)
        const b = box.getBoundingClientRect();
        box.scrollBy({ top: r.top + r.height / 2 - (b.top + b.height / 2) });
      }
    };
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
      if (el && !shown) show(el);
      light(el);
      // The part aimed at, if there's one
      const r = (
        (aim && el?.querySelector<HTMLElement>(aim)) ||
        el
      )?.getBoundingClientRect();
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
  }, [target, aim]);
  return rect;
}

/** The nearest ancestor of `el` that scrolls up and down, if any */
function scroller(el: HTMLElement): HTMLElement | null {
  for (let p = el.parentElement; p; p = p.parentElement) {
    const overflow = getComputedStyle(p).overflowY;
    if (
      (overflow === "auto" || overflow === "scroll") &&
      p.scrollHeight > p.clientHeight
    )
      return p;
  }
  return null;
}

type Side = "right" | "above" | "below" | "middle";
type Place = { top: number; left: number; side: Side };

/**
 * The card's place: beside the control where there's room (the
 * sidebar's), else above it (the status bar's), else below. Without one, in
 * the middle, or for a walkthrough (`aside`) at the foot of the main panel,
 * above the status bar and clear of what's being set up. Always inside
 * the window.
 */
function placeCard(
  lit: Rect | null,
  height: number,
  reach: number,
  aside = false,
): Place {
  const w = window.innerWidth;
  const h = window.innerHeight;
  const keep = (value: number, size: number, room: number) =>
    Math.max(EDGE, Math.min(value, room - size - EDGE));
  if (!lit && aside) {
    // Centred under the main panel (beside the sidebar), as notifications
    // take the bottom right corner
    const main = document
      .querySelector("[data-main-column]")
      ?.getBoundingClientRect();
    const middle = main ? main.left + main.width / 2 : w / 2;
    return {
      top: keep(h - height - STATUS_BAR - EDGE, height, h),
      left: keep(middle - CARD_WIDTH / 2, CARD_WIDTH, w),
      side: "middle",
    };
  }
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
