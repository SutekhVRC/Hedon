import { tipAttrs } from "@/components/HoverTips";
import { DiagnosticsIcon, SettingsIcon, ToysIcon } from "@/components/icons";
import { UpdateArrow } from "@/components/StatusMarks";
import Wordmark, { LogoMark } from "@/components/Wordmark";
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
import { ChevronLeft } from "lucide-react";
import { type ComponentType } from "react";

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
          className={cn(
            "group grid shrink-0 place-items-center text-theme-primary",
            LOGO_ROW[ownFrame ? "own" : "system"],
          )}
        >
          {/* Turns while hovered, and stops where it is when left */}
          <LogoMark
            mark={appExtensions.logoMark}
            className="h-8 w-8 animate-[spin_4s_linear_infinite] [animation-play-state:paused] group-hover:[animation-play-state:running] group-focus-visible:[animation-play-state:running] motion-reduce:animate-none"
          />
        </button>
      ) : (
        // Drags the window in Hedon's own frame (around the logo's button)
        <div
          data-tauri-drag-region="deep"
          className={cn(
            "flex shrink-0 items-center justify-center px-3",
            LOGO_ROW[ownFrame ? "own" : "system"],
          )}
        >
          {/* The logo collapses the sidebar (the mark expands it again); a
            chevron shows beside it on hover */}
          <button
            type="button"
            onClick={onToggleCollapsed}
            aria-label="Collapse sidebar"
            aria-expanded
            {...tipAttrs("Collapse sidebar", { side: "right" })}
            className="group relative flex min-w-0 items-center rounded-lg"
          >
            <Wordmark
              badge={appExtensions.logoBadge}
              mark={appExtensions.logoMark}
              className="h-10 min-w-0"
            />
            <ChevronLeft
              aria-hidden
              className="absolute -left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-theme-muted opacity-0 transition-all group-hover:-left-4 group-hover:opacity-100 group-focus-visible:opacity-100"
            />
          </button>
        </div>
      )}

      <div className="scrollbar flex min-h-0 flex-1 select-none flex-col overflow-y-auto overflow-x-hidden pb-1.5 pt-3">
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
      </div>
    </nav>
  );
}

/**
 * The logo's row, level with the page title beside it: under the window
 * keys' row (h-7) in Hedon's own frame, under the page's top padding (p-4)
 * in the system's; the title's icon is h-9. The rows start under it after
 * pt-3, level with a page's list and body (under the title's pb-3).
 */
const LOGO_ROW = { own: "h-16 pt-7", system: "h-[3.25rem] pt-4" };

/** The classes of a sidebar row: the selected one has a short bar */
function rowClass(selected: boolean, collapsed: boolean) {
  return cn(
    // 44px, as a page list's rows (sideRowClass). The chosen one: a short
    // bar at its left and its words in the theme's colour (unlike a list's)
    "group relative flex h-11 w-full shrink-0 items-center text-left text-base transition-colors",
    collapsed ? "justify-center" : "gap-2 pl-3 pr-3.5",
    selected
      ? "font-semibold text-theme-primary before:absolute before:inset-y-3 before:left-0 before:w-[3px] before:rounded-r-full before:bg-theme-primary"
      : "text-theme-text hover:bg-theme-text/[0.04]",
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
            collapsed ? "h-5 w-5" : "h-[18px] w-[18px]",
            // Grey while idle, accent and all; the theme's colour when chosen
            selected
              ? "text-theme-primary"
              : "text-theme-muted opacity-75 [--icon-accent:var(--theme-muted)] group-hover:opacity-100",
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
