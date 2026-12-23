import { cn } from "@/lib/utils";
import {
  forwardRef,
  useLayoutEffect,
  useRef,
  type ButtonHTMLAttributes,
  type ReactNode,
} from "react";

/*
 * A page's own list down its left side (Settings' sections, Toys): rows
 * as tall as the app's sidebar's, so every list reads the same. The
 * chosen row is raised, as a key; small headings in capitals group rows;
 * tools sit in a footer, under a line unless it's a bar.
 *
 * No box: the frame's colour fades from the sidebar into the page across
 * it, from the top of the window down (.side-list-fade in index.css), and
 * the page title's line starts where it ends.
 */

/** The column: rows scroll, the footer stays */
export function SideList({
  label,
  footer,
  footerLine = true,
  narrow,
  className,
  children,
}: {
  label: string;
  footer?: ReactNode;
  /** The line over the footer (off for a footer that's a bar of its own) */
  footerLine?: boolean;
  /** Icons only (e.g. a narrow window) */
  narrow?: boolean;
  className?: string;
  children: ReactNode;
}) {
  const ref = useRef<HTMLElement>(null);
  // How far the fade reaches up (to the top of the main column), and where
  // the page title's line starts (past the list)
  useLayoutEffect(() => {
    const nav = ref.current;
    const column = nav?.closest<HTMLElement>("[data-main-column]");
    const page = nav?.closest<HTMLElement>("[data-page]");
    if (!nav || !column || !page) return;
    const place = () => {
      const n = nav.getBoundingClientRect();
      nav.style.setProperty(
        "--reach",
        `${n.top - column.getBoundingClientRect().top}px`,
      );
      column.style.setProperty(
        "--side-list-right",
        `${Math.max(0, n.right - page.getBoundingClientRect().left)}px`,
      );
    };
    place();
    const sizes = new ResizeObserver(place);
    sizes.observe(column);
    sizes.observe(nav);
    return () => {
      sizes.disconnect();
      column.style.removeProperty("--side-list-right");
    };
  }, []);

  return (
    // Out past the page's padding (App's p-4) to the sidebar and the status
    // bar, so the fade starts right at the sidebar
    <nav
      ref={ref}
      aria-label={label}
      className={cn(
        "side-list-fade -mb-4 -ml-4 flex shrink-0 flex-col text-left",
        narrow ? "w-12" : "w-52",
        className,
      )}
    >
      <div className="scrollbar min-h-0 flex-1 overflow-y-auto pb-2">
        {children}
      </div>
      {footer && (
        <div
          className={cn(
            "flex items-center gap-1 px-1.5 py-1",
            footerLine && "border-t border-theme-border/60",
          )}
        >
          {footer}
        </div>
      )}
    </nav>
  );
}

/** Small capitals over a group of rows */
export function SideListHeading({ children }: { children: ReactNode }) {
  return (
    // One height everywhere, so a list's rows start at the same place on
    // every page
    <div className="flex h-8 shrink-0 items-end px-3 pb-1.5 text-xs font-bold uppercase leading-none tracking-[0.08em] text-theme-muted">
      {children}
    </div>
  );
}

/** The classes of a row (for rows that hold more than one button) */
export function sideRowClass(selected: boolean, className?: string) {
  return cn(
    // 44px with its margin, as the sidebar's rows. The chosen one is raised,
    // as a chosen part of a switch is (the sidebar's has a bar instead)
    "mx-1.5 my-0.5 flex h-10 w-[calc(100%-0.75rem)] shrink-0 items-center gap-2 rounded-lg text-sm text-theme-text transition-colors",
    selected ? "bg-theme-raised" : "hover:bg-theme-text/[0.04]",
    className,
  );
}

/** A row: an icon or light, a name, then `end` */
export const SideListItem = forwardRef<
  HTMLButtonElement,
  {
    selected: boolean;
    onClick: () => void;
    icon?: ReactNode;
    label: ReactNode;
    end?: ReactNode;
    /** Icons only */
    narrow?: boolean;
    dim?: boolean;
    /** Icons only while the window is narrow (under 1100px) */
    iconsWhenNarrow?: boolean;
  } & Omit<ButtonHTMLAttributes<HTMLButtonElement>, "onClick">
>(function SideListItem(
  {
    selected,
    onClick,
    icon,
    label,
    end,
    narrow,
    dim,
    iconsWhenNarrow,
    className,
    ...rest
  },
  ref,
) {
  return (
    <button
      ref={ref}
      type="button"
      onClick={onClick}
      aria-current={selected ? "true" : undefined}
      {...rest}
      className={sideRowClass(
        selected,
        cn(
          "text-left",
          narrow ? "justify-center" : "pl-2.5 pr-2.5",
          iconsWhenNarrow &&
            "justify-center pl-0 pr-0 [@media(min-width:1100px)]:justify-start [@media(min-width:1100px)]:pl-2.5 [@media(min-width:1100px)]:pr-2.5",
          dim && "text-theme-muted",
          className,
        ),
      )}
    >
      {icon && (
        <span
          className={cn(
            // Grey while idle, accent and all; the theme's colour when chosen
            "grid shrink-0 place-items-center transition-colors",
            selected
              ? "text-theme-primary"
              : "text-theme-muted opacity-75 [--icon-accent:var(--theme-muted)]",
          )}
        >
          {icon}
        </span>
      )}
      {!narrow && (
        <span
          className={cn(
            "min-w-0 flex-1",
            iconsWhenNarrow && "hidden [@media(min-width:1100px)]:block",
          )}
        >
          <span className="block truncate">{label}</span>
        </span>
      )}
      {!narrow && end}
    </button>
  );
});
