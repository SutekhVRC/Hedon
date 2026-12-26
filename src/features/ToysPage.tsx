import { tipAttrs } from "@/components/HoverTips";
import { LookForToysIcon, ToysIcon } from "@/components/icons";
import { SideList, SideListHeading, SideListItem } from "@/components/SideList";
import { StatusIcon, toyPowerStatus } from "@/components/StatusIcon";
import { useCoreEventContext } from "@/context/CoreEvents";
import { toyKey } from "@/hooks/useToys";
import { cn } from "@/lib/utils";
import { useTheme } from "@/theme/ThemeProvider";
import type { FeVCToy } from "@bindings/FeVCToy";
import { useEffect, useState } from "react";
import EmptyState from "./EmptyState";
import Toy from "./Toy";

/*
 * The Toys section: the toys down the left, connected first, with Look for
 * toys at the foot of the list, and the toy picked on the right. With none
 * picked, the getting-started guide (or the mark, once there are toys).
 */
export default function ToysPage({
  toys,
  toy,
  hasOnlineToys,
  onSelect,
  onRemove,
}: {
  toys: FeVCToy[];
  /** The toy open, or null for none */
  toy: FeVCToy | null;
  hasOnlineToys: boolean;
  onSelect: (toy: FeVCToy) => void;
  onRemove: (toy: FeVCToy) => Promise<void>;
}) {
  const list = (
    <ToyList
      toys={toys}
      selected={toy ? toyKey(toy) : null}
      onSelect={onSelect}
    />
  );
  if (toy) return <Toy toy={toy} onRemove={onRemove} list={list} />;
  return (
    <div className="flex h-full w-full min-w-0 flex-col text-left text-sm">
      <div className="flex shrink-0 items-center gap-3 pb-3">
        <div className="grid h-9 w-9 shrink-0 place-items-center rounded-lg bg-theme-primary/15 text-theme-primary">
          <ToysIcon className="h-5 w-5" />
        </div>
        <h1 className="truncate text-xl font-bold text-theme-text">Toys</h1>
      </div>
      <div className="flex min-h-0 flex-1">
        {list}
        <div className="page-sunk flex min-h-0 min-w-0 flex-1">
          <EmptyState found={hasOnlineToys} />
        </div>
      </div>
    </div>
  );
}

/** The toys, connected then saved ones, with Look for toys at the foot */
function ToyList({
  toys,
  selected,
  onSelect,
}: {
  toys: FeVCToy[];
  selected: string | null;
  onSelect: (toy: FeVCToy) => void;
}) {
  const connected = toys.filter((t) => t.toy_connected);
  const saved = toys.filter((t) => !t.toy_connected);
  const row = (t: FeVCToy) => {
    return (
      <SideListItem
        key={toyKey(t)}
        selected={toyKey(t) === selected}
        onClick={() => onSelect(t)}
        dim={!t.toy_connected}
        icon={<StatusIcon {...toyPowerStatus(t.toy_power)} />}
        label={t.toy_name}
      />
    );
  };
  return (
    <SideList label="Toys" footer={<FindToys />} footerLine={false}>
      {/* Marked for the walkthroughs, which wait for a toy to connect */}
      <div data-tour="toy-list" data-connected={connected.length}>
        {connected.length > 0 && <SideListHeading>Connected</SideListHeading>}
        {connected.map(row)}
        {saved.length > 0 && <SideListHeading>Not connected</SideListHeading>}
        {saved.map(row)}
        {toys.length === 0 && (
          <div className="px-3 py-2 text-xs text-theme-muted">No toys yet</div>
        )}
      </div>
    </SideList>
  );
}

/**
 * Seconds left in a scan of `seconds` begun at `startedAt` (null: not
 * scanning, or no limit)
 */
function useScanLeft(startedAt: number | null, seconds: number) {
  const [left, setLeft] = useState<number | null>(null);
  useEffect(() => {
    if (startedAt == null || seconds <= 0) {
      setLeft(null);
      return;
    }
    const end = startedAt + seconds * 1000;
    const tick = () =>
      setLeft(Math.max(0, Math.ceil((end - Date.now()) / 1000)));
    tick();
    const timer = window.setInterval(tick, 500);
    return () => window.clearInterval(timer);
  }, [startedAt, seconds]);
  return left;
}

/**
 * Look for toys: the list's footer, one raised bar as the other lists'.
 * While searching, a spinner, the seconds left and a line along its foot
 * that empties over the scan's length (or pulses when it has none);
 * clicking again stops.
 */
function FindToys() {
  const { isScanning, scanStartedAt, toggleScan, config } =
    useCoreEventContext();
  const seconds = config?.scan_length ?? 30;
  const left = useScanLeft(scanStartedAt, seconds);
  const text = useTheme().theme.text;
  return (
    <button
      type="button"
      onClick={toggleScan}
      aria-label={isScanning ? "Stop searching" : text.scanButton}
      data-tour="find-toys"
      {...(isScanning ? tipAttrs("Click to stop") : {})}
      // Level with the page beside the list, clear of the status bar
      className="relative mb-3 flex h-7 w-full items-center gap-2 overflow-hidden rounded-md bg-theme-raised px-2 text-left text-[13px] text-theme-text transition-colors hover:bg-theme-primary/15"
    >
      {isScanning ? (
        <span className="h-3.5 w-3.5 shrink-0 animate-spin rounded-full border-2 border-theme-primary/30 border-t-theme-primary" />
      ) : (
        <LookForToysIcon className="h-4 w-4 shrink-0 text-theme-primary" />
      )}
      <span className="min-w-0 flex-1 truncate">
        {isScanning ? text.scanning : text.scanButton}
      </span>
      {left != null && (
        <span className="shrink-0 text-xs tabular-nums text-theme-muted">
          {left} s
        </span>
      )}
      {isScanning && (
        <ScanLine
          key={scanStartedAt ?? 0}
          startedAt={scanStartedAt}
          seconds={seconds}
        />
      )}
    </button>
  );
}

/**
 * The line along the scan button's foot, mounted for each scan. Back on
 * the page, it starts as far in as the scan is: worked out once, as
 * changing a running animation's delay moves it on again.
 */
function ScanLine({
  startedAt,
  seconds,
}: {
  startedAt: number | null;
  seconds: number;
}) {
  const [elapsed] = useState(() =>
    startedAt == null ? 0 : Date.now() - startedAt,
  );
  return (
    <span className="absolute inset-x-0 bottom-0 h-0.5 overflow-hidden">
      <span
        className={cn(
          "block h-full rounded-full bg-theme-primary",
          seconds > 0 ? "animate-scan-progress" : "w-full animate-pulse",
        )}
        style={
          seconds > 0
            ? {
                animationDuration: `${seconds}s`,
                animationDelay: `-${elapsed}ms`,
              }
            : {}
        }
      />
    </span>
  );
}
