import type { StatusMark } from "@/components/StatusIcon";
import type { ValueDecoration } from "@/components/ui/FreeTextOptions";
import type { FeFeatureCheck } from "@bindings/FeFeatureCheck";
import type { FeVCToy } from "@bindings/FeVCToy";
import type { FeVCToyFeature } from "@bindings/FeVCToyFeature";
import type { PenetrationSystemType } from "@bindings/PenetrationSystemType";
import type { ComponentType, ReactNode } from "react";
export type { StatusMark, ValueDecoration };

/*
 * What an app built on Hedon can add to its frontend. The Hedon app
 * adds nothing (none.ts). A build can point the `@extensions` import at its
 * own module with the HEDON_EXTENSIONS environment variable (see
 * vite.config.ts); that module's default export is an AppExtensions.
 */

/** One entry listed under a device-list page's own row, e.g. one device */
export type ExtensionItem = {
  /** Unique within its page */
  id: string;
  label: string;
  /** Short state at the end of the row, e.g. "armed" */
  note?: string;
  /** The note's colour; muted if unset */
  noteTone?: NoteTone;
  /** Shown instead of the note, which becomes its tip */
  noteIcon?: ComponentType<{ className?: string }>;
};

/** A row note's colour */
export type NoteTone = "success" | "warning" | "danger";

/** A device-list page's own row's state, e.g. "connected" */
export type ExtensionPageStatus = {
  note?: string;
  noteTone?: NoteTone;
  /** Shown instead of the note, which becomes its tip */
  noteIcon?: ComponentType<{ className?: string }>;
};

/** What an extension's page is given */
export type ExtensionPageProps = {
  /** The item open (an ExtensionItem's id), or null for the page itself */
  item: string | null;
  /** Opens the page itself (null) or one of its items, e.g. one just added */
  open: (item: string | null) => void;
  /**
   * Every toy the app lists: connected ones (with their real sub_id) and
   * saved ones that aren't connected, as in the sidebar
   */
  toys: FeVCToy[];
};

/** A page of its own, opened from the sidebar */
export type ExtensionPage = {
  /** Unique among pages */
  id: string;
  /**
   * Where its button goes: "nav" (the default), a tile in the tools row
   * above Settings, for tools; or "devices", a row in the device list below
   * the toys, for pages about devices.
   */
  placement?: "nav" | "devices";
  /** Button label and tooltip */
  label: string;
  /**
   * A shorter label where space is tight or the rest is said nearby: its
   * tile in the tools row ("nav" pages), e.g. "Stats" for "Session
   * stats"; or its row under its group title ("devices" pages with a
   * group), e.g. "Bridge" under "Smart lights"
   */
  shortLabel?: string;
  Icon: ComponentType<{ className?: string }>;
  Page: ComponentType<ExtensionPageProps>;
  /**
   * For "devices" pages: entries listed under the page's row, each opening
   * the page with that item. A hook: the sidebar calls it on every render.
   */
  useItems?: () => ExtensionItem[];
  /**
   * For "devices" pages with items: each item's icon in the narrow
   * sidebar, as each toy has its own; without one, only the page's icon
   * shows there
   */
  ItemIcon?: ComponentType<{ className?: string }>;
  /** For "devices" pages: a hook giving the state shown on the page's row */
  useStatus?: () => ExtensionPageStatus;
  /**
   * For "devices" pages: a title above its card, like the toys' groups
   * (e.g. "Smart lights"), with the number of items beside it
   */
  group?: string;
};

/** A section in Settings, before Troubleshooting */
export type ExtensionSettingsSection = {
  /** Unique among sections */
  id: string;
  title: string;
  /** Its icon, in the section's heading and the index */
  Icon?: ComponentType<{ className?: string }>;
  /**
   * No longer shown: the status bar's saved icon says when settings save.
   * @deprecated
   */
  hint?: string;
  /**
   * The body, under the section's heading. SettingsRow and SettingsBlock
   * (src/components/SettingsPage.tsx) make it follow Find a setting;
   * other content shows only when the section's name matches.
   */
  Body: ComponentType;
};

/**
 * What a slot in a toy feature's settings is given. The current avatar is
 * in useAvatarCatalog (src/context/AvatarCatalog.tsx).
 */
export type FeatureSlotProps = {
  feature: FeVCToyFeature;
  /** What the feature's settings miss on the current avatar, and which
   * zones each input filter tag matches; null while the avatar isn't known */
  check: FeFeatureCheck | null;
  /** Sets the Processor's system, and saves */
  setSystem: (system: PenetrationSystemType) => void;
  /** Sets the input filter's tags, and saves */
  setInputFilter: (tags: string[]) => void;
};

/** Extra content under rows of a toy feature's settings */
export type FeatureFormSlots = {
  /** Under the Processor row */
  Processor?: ComponentType<FeatureSlotProps>;
  /** Under the Input Filter row */
  InputFilter?: ComponentType<FeatureSlotProps>;
  /** Extra content after an input filter tag's text, and its tooltip */
  inputFilterTag?: (
    tag: string,
    props: FeatureSlotProps,
  ) => ValueDecoration | null | undefined;
};

/** What a slot on a toy's page is given */
export type ToySlotProps = {
  toy: FeVCToy;
  /** Opens the toy's settings (Toy settings, at the top of its page) */
  openSettings: () => void;
};

/**
 * A light in the status bar: green when all's well, amber when partly
 * (something offline, still connecting), red for a problem, grey when off
 */
export type StatusLight = "ok" | "partial" | "problem" | "off";

/** Where a status bar item's panel can send the user */
export type StatusBarNav = {
  /** Opens an app page (an ExtensionPage's id, and optionally an item) */
  openPage: (id: string, item?: string | null) => void;
  /** Opens Settings, at a section if given (its id, e.g. "vrchat") */
  openSettings: (section?: string) => void;
};

/** What a status bar item shows now */
export type StatusBarItemState = {
  Icon: ComponentType<{ className?: string }>;
  light: StatusLight;
  /** Its hover tip: what the light means, in a few words */
  tip: string;
  /** Its panel's heading */
  title: string;
  /** Its panel's lines: a value in words, or a status as an icon */
  rows?: { label: string; value?: string; status?: StatusMark }[];
  /** A small number on the icon, e.g. how many are connected */
  count?: number;
  /**
   * Its own sign of how it's going, beside the icon (e.g. signal bars),
   * in place of the usual ring and "!". The icon still takes the light's
   * colour.
   */
  mark?: ReactNode;
  /** A link at the foot of its panel */
  link?: { label: string; onClick: () => void };
};

/**
 * An icon in the status bar along the bottom of the window, after the
 * app's own (saved, VRChat, toys). `useItem` is a React hook, called in
 * the bar; null hides the item.
 */
export type StatusBarItem = {
  id: string;
  useItem: (nav: StatusBarNav) => StatusBarItemState | null;
};

/** A stop on the first-start tour (src/features/Tour.tsx) */
export type TourStep = {
  /** Unique among the stops */
  id: string;
  /**
   * The data-tour mark of the control it lights. Sidebar pages are marked
   * "page-<page id>". Without one, or while it isn't showing, the card sits
   * in the middle of the window.
   */
  target?: string;
  title: string;
  /** A line or two on what it's for */
  text: string;
  /** Walkthroughs offered on its card, to set something up step by step */
  walkthroughs?: Walkthrough[];
};

/**
 * A walkthrough: one step at a time, each lighting the control to use.
 * Unlike the tour, the app stays usable meanwhile, so the user does each
 * step themselves.
 */
export type Walkthrough = {
  /** Unique among walkthroughs */
  id: string;
  /** Its row on a tour card, e.g. "Connect a toy" */
  label: string;
  /** Made as it starts, so a step can compare with how things were then */
  steps: () => WalkStep[];
  /** Offered on its last card, to go on with */
  next?: Walkthrough[];
};

export type WalkStep = {
  /** Unique within its walkthrough */
  id: string;
  /** The data-tour mark of the control to use (as TourStep's) */
  target?: string;
  /**
   * Where in the target the arrow points, as a selector within it (e.g. one
   * option of a choice: '[data-value="Sps"]'). The whole target is lit
   */
  aim?: string;
  /** Read as the step shows, so it can depend on how things went */
  title: string | (() => string);
  text: string | (() => string);
  /** Other walkthroughs offered on its card (e.g. a way round it) */
  offers?: Walkthrough[];
  /**
   * Whether the step is done, checked every frame (e.g. by what the page
   * shows). It goes on by itself once true, and is passed over if it's
   * true already. Without one, the step has a Next button.
   */
  done?: () => boolean;
  /** Passed over if true as it begins (e.g. a choice with one option) */
  skip?: () => boolean;
};

export type AppExtensions = {
  /** A short word in a badge after the sidebar's wordmark */
  logoBadge?: string;
  /** A colour for the wordmark's mark (its "o") in place of the theme's */
  logoMark?: string;
  pages?: ExtensionPage[];
  /** More icons in the status bar */
  statusItems?: StatusBarItem[];
  settingsSections?: ExtensionSettingsSection[];
  /** More lines in Settings > About, under the name and version */
  About?: ComponentType;
  featureForm?: FeatureFormSlots;
  /**
   * A part of a toy page's key bar (top right), before Toy settings: a
   * key, h-7 on bg-theme-raised, e.g. where the toy's settings are kept
   */
  ToyHeader?: ComponentType<ToySlotProps>;
  /** More rows at the end of a toy page's Toy settings */
  ToySettingsRows?: ComponentType<ToySlotProps>;
  /** More stops on the first-start tour, before its last one */
  tourSteps?: TourStep[];
  /**
   * Stands in front of the whole app until it lets it through, e.g. terms
   * to agree to before first use. It gets the app as `children` and shows
   * them once it's done; the first-start tour waits until then. It fills
   * the window itself (with its own WindowBar in Hedon's own frame).
   */
  Gate?: ComponentType<{ children: ReactNode }>;
};
