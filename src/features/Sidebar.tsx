import { tipAttrs } from "@/components/HoverTips";
import {
  CollapseIcon,
  DiagnosticsIcon,
  ExpandIcon,
  SettingsIcon,
  ToysIcon,
} from "@/components/icons";
import { UpdateArrow } from "@/components/StatusMarks";
import Wordmark, { LogoMark } from "@/components/Wordmark";
import { useCoreEventContext } from "@/context/CoreEvents";
import { PANIC_HOTKEY } from "@/data/constants";
import {
  appExtensions,
  type ExtensionItem,
  type ExtensionPage,
  type ExtensionPageStatus,
  type NoteTone,
} from "@/extensions";
import { cn } from "@/lib/utils";
import { useWindowFrame } from "@/lib/windowFrame";
import type { FeVCToy } from "@bindings/FeVCToy";
import { type ComponentType, useState } from "react";

type SidebarProps = {
  toys: FeVCToy[];
  /** The Toys page is open */
  toysSelected: boolean;
  onOpenToys: () => void;
  configSelected: boolean;
  onToggleConfig: () => void;
  diagnosticsSelected: boolean;
  onToggleDiagnostics: () => void;
  /** Pages extensions add (src/extensions): rows in the sections, device
   * pages right after Toys (see ExtensionPage.placement) */
  extensionPages: ExtensionPage[];
  /** The extension page open, and which of its items (null: the page) */
  selectedExtension: { id: string; item: string | null } | null;
  onToggleExtensionPage: (id: string, item?: string | null) => void;
  canUpdate: boolean;
  version: string;
  /** Icon-only narrow bar instead of the full sidebar */
  collapsed: boolean;
  onToggleCollapsed: () => void;
};

/*
 * The left column, one plain surface: the logo, then the sections from the
 * top (Toys, device pages added by extensions, the other pages,
 * Diagnostics), Settings and Collapse at the foot, and under them the main
 * controls carved into it (power and stop), by the status bar. Each
 * section's own list (the toys, a device page's devices) is on its page. The
 * community links are on the status bar.
 * State is said by lights, icons and motion; words are in hover tips.
 * Collapses into a narrow icon column; the tips then carry the names.
 */
export default function Sidebar({
  toys,
  toysSelected,
  onOpenToys,
  configSelected,
  onToggleConfig,
  diagnosticsSelected,
  onToggleDiagnostics,
  extensionPages,
  selectedExtension,
  onToggleExtensionPage,
  canUpdate,
  collapsed,
  onToggleCollapsed,
}: SidebarProps) {
  const navPages = extensionPages.filter(
    (p) => (p.placement ?? "nav") === "nav",
  );
  const devicePages = extensionPages.filter((p) => p.placement === "devices");
  const connected = toys.filter((t) => t.toy_connected).length;
  const tipSide = collapsed ? "right" : undefined;
  // Round at the top only inside the system's frame, as the panel is
  const ownFrame = useWindowFrame() === "hedon";

  return (
    <nav
      aria-label="Hedon"
      className={cn(
        "theme-panel-layer flex min-h-0 min-w-0 flex-col",
        !ownFrame && "rounded-tl-[9px]",
      )}
    >
      {collapsed ? (
        // The app icon's mark doubles as the expand button
        <button
          type="button"
          onClick={onToggleCollapsed}
          aria-label="Expand sidebar"
          aria-expanded={false}
          {...tipAttrs("Expand sidebar", { side: "right" })}
          className="group grid h-14 shrink-0 place-items-center text-theme-primary"
        >
          {/* Turns while hovered, and stops where it is when left */}
          <LogoMark
            mark={appExtensions.logoMark}
            className="h-8 w-8 animate-[spin_4s_linear_infinite] [animation-play-state:paused] group-hover:[animation-play-state:running] group-focus-visible:[animation-play-state:running] motion-reduce:animate-none"
          />
        </button>
      ) : (
        // Drags the window in Hedon's own frame
        <div
          data-tauri-drag-region="deep"
          className="flex h-14 shrink-0 items-center justify-center px-3"
        >
          <Wordmark
            badge={appExtensions.logoBadge}
            mark={appExtensions.logoMark}
            className="h-10 min-w-0"
          />
        </div>
      )}

      <div className="scrollbar flex min-h-0 flex-1 select-none flex-col overflow-y-auto overflow-x-hidden py-1.5">
        <NavRow
          label="Toys"
          tour="toys"
          tip={collapsed ? `${connected} connected` : undefined}
          Icon={ToysIcon}
          count={toys.length > 0 ? connected : undefined}
          collapsed={collapsed}
          tipSide={tipSide}
          selected={toysSelected}
          onClick={onOpenToys}
        />
        {devicePages.map((page) => (
          <DevicePageRow
            key={page.id}
            page={page}
            collapsed={collapsed}
            tipSide={tipSide}
            selected={selectedExtension?.id == page.id}
            onClick={() => onToggleExtensionPage(page.id)}
          />
        ))}
        {navPages.map((page) => (
          <NavRow
            key={page.id}
            label={page.label}
            Icon={page.Icon}
            tour={`page-${page.id}`}
            collapsed={collapsed}
            tipSide={tipSide}
            selected={selectedExtension?.id == page.id}
            onClick={() => onToggleExtensionPage(page.id)}
          />
        ))}
        <NavRow
          label="Diagnostics"
          tip="Live values from VRChat"
          Icon={DiagnosticsIcon}
          collapsed={collapsed}
          tipSide={tipSide}
          selected={diagnosticsSelected}
          onClick={onToggleDiagnostics}
        />
      </div>

      <div className="shrink-0 pt-1.5">
        <NavRow
          label="Settings"
          tour="settings"
          tip={canUpdate ? "An update is ready" : undefined}
          Icon={SettingsIcon}
          collapsed={collapsed}
          tipSide={tipSide}
          selected={configSelected}
          onClick={onToggleConfig}
          light={canUpdate}
        />
        {/* Collapsing and expanding, apart from the pages */}
        <button
          type="button"
          onClick={onToggleCollapsed}
          aria-label={collapsed ? "Expand sidebar" : "Collapse sidebar"}
          aria-expanded={!collapsed}
          {...(collapsed ? tipAttrs("Expand sidebar", { side: "right" }) : {})}
          className={cn(
            "flex w-full items-center border-l-2 border-transparent text-left text-[15px] text-theme-muted transition-colors hover:bg-theme-text/[0.04] hover:text-theme-text",
            collapsed ? "h-9 justify-center" : "gap-2 py-1 pl-3 pr-3.5",
          )}
        >
          {collapsed ? (
            <ExpandIcon className="h-5 w-5" />
          ) : (
            <>
              <CollapseIcon className="h-4 w-4 shrink-0" />
              <span className="min-w-0 flex-1 truncate">Collapse</span>
            </>
          )}
        </button>
      </div>

      {/* At the foot, by the status bar */}
      <ControlBand stacked={collapsed} />
    </nav>
  );
}

/**
 * Power and stop, as one darker band across the sidebar's foot (styles in
 * index.css, .control-band). Power: a ring that sweeps round and glows
 * green while on; part of it turns, amber, while reconnecting. Stop: a
 * square in a red ring; pressed, a ripple, then it glows red with ▶ until
 * resumed, and power can't be pressed meanwhile.
 */
function ControlBand({ stacked }: { stacked: boolean }) {
  const {
    isEnabled,
    isReconnecting,
    toggleIsEnabled,
    isPanicked,
    panicStop,
    resumeFromPanic,
  } = useCoreEventContext();
  const [pressed, setPressed] = useState(0);
  const side = stacked ? "right" : "bottom";
  const powerTip = isReconnecting
    ? "Reconnecting…"
    : isPanicked
      ? "Resume the toys first"
      : isEnabled
        ? "Hedon is on: click to turn off"
        : "Hedon is off: click to turn on";
  const stopTip = isPanicked
    ? "All toys are stopped: click to resume"
    : `Stop all toys (${PANIC_HOTKEY})`;

  return (
    <div className={cn("control-band", stacked && "is-stacked")}>
      <button
        type="button"
        onClick={toggleIsEnabled}
        disabled={isReconnecting || isPanicked}
        aria-busy={isReconnecting}
        aria-pressed={isEnabled}
        aria-label={isEnabled ? "Turn Hedon off" : "Turn Hedon on"}
        data-tour="power"
        {...tipAttrs(powerTip, { side })}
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
        {!stacked && (
          <span className="band-label">
            {isReconnecting ? "Connecting" : isEnabled ? "On" : "Off"}
          </span>
        )}
      </button>
      <span aria-hidden="true" className="band-gap" />
      <button
        type="button"
        onClick={() => {
          setPressed((n) => n + 1);
          if (isPanicked) resumeFromPanic();
          else panicStop();
        }}
        aria-label={isPanicked ? "Resume toys" : "Stop all toys"}
        data-tour="stop"
        aria-pressed={isPanicked}
        {...tipAttrs(stopTip, { side })}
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
      </button>
    </div>
  );
}

/** The classes of a sidebar row: selected rows get a line on their left */
function rowClass(selected: boolean, collapsed: boolean) {
  return cn(
    "group flex w-full shrink-0 items-center border-l-2 text-left text-[15px] transition-colors",
    collapsed ? "h-11 justify-center" : "gap-2 py-1.5 pl-3 pr-3.5",
    selected
      ? "border-theme-primary bg-theme-primary/10 text-theme-text"
      : "border-transparent text-theme-text hover:bg-theme-text/[0.04]",
  );
}

/** A page without items */
function useNoItems(): ExtensionItem[] {
  return [];
}

/** A page without a state on its row */
function useNoStatus(): ExtensionPageStatus {
  return {};
}

const DOT_TONE: Record<NoteTone, string> = {
  success: "bg-theme-success",
  warning: "bg-theme-warning",
  danger: "bg-theme-danger",
};

/**
 * A device page's section (e.g. Smart lights): its group name, how many items
 * it has, and its state as the tip, with a dot while it needs a look
 */
function DevicePageRow({
  page,
  collapsed,
  tipSide,
  selected,
  onClick,
}: {
  page: ExtensionPage;
  collapsed: boolean;
  tipSide?: "right";
  selected: boolean;
  onClick: () => void;
}) {
  const items = (page.useItems ?? useNoItems)();
  const status = (page.useStatus ?? useNoStatus)();
  const label = page.group ?? page.label;
  return (
    <NavRow
      label={label}
      tip={status.note ? `${page.label}: ${status.note}` : undefined}
      Icon={page.ItemIcon ?? page.Icon}
      tour={`page-${page.id}`}
      count={page.useItems ? items.length : undefined}
      dot={
        status.noteTone && status.noteTone !== "success"
          ? status.noteTone
          : undefined
      }
      collapsed={collapsed}
      tipSide={tipSide}
      selected={selected}
      onClick={onClick}
    />
  );
}

/** A section: Toys, a device page, another page, Diagnostics or Settings */
function NavRow({
  label,
  tip,
  Icon,
  collapsed,
  tipSide,
  selected,
  onClick,
  light,
  tour,
  count,
  dot,
}: {
  label: string;
  tip?: string;
  Icon: ComponentType<{ className?: string }>;
  /** Its mark for the first-start tour */
  tour?: string;
  collapsed: boolean;
  tipSide?: "right";
  selected: boolean;
  onClick: () => void;
  /** A small arrow on its icon: an update is ready */
  light?: boolean;
  /** How many it has (toys connected, a device page's items), at its end */
  count?: number;
  /** A dot on its icon in this tone: it needs a look */
  dot?: NoteTone;
}) {
  return (
    <button
      onClick={onClick}
      aria-pressed={selected}
      aria-label={label}
      data-tour={tour}
      {...(collapsed || tip
        ? tipAttrs(tip ?? label, {
            title: collapsed && tip ? label : undefined,
            side: tipSide,
          })
        : {})}
      className={rowClass(selected, collapsed)}
    >
      <span className="relative shrink-0">
        <Icon
          className={cn(
            collapsed ? "h-5 w-5" : "h-4 w-4",
            selected ? "text-theme-primary" : "text-theme-secondary",
          )}
        />
        {light && (
          <UpdateArrow className="absolute -right-2 -top-1.5 h-2.5 w-2.5" />
        )}
        {dot && (
          <span
            className={cn(
              "absolute -right-1 -top-1 h-2 w-2 rounded-full ring-2 ring-theme-background",
              DOT_TONE[dot],
            )}
          />
        )}
      </span>
      {!collapsed && <span className="min-w-0 flex-1 truncate">{label}</span>}
      {!collapsed && count != null && (
        <span className="shrink-0 text-[11px] font-bold tabular-nums text-theme-muted">
          {count}
        </span>
      )}
    </button>
  );
}
