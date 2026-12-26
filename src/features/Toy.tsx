import { tipAttrs } from "@/components/HoverTips";
import { ToySettingsIcon } from "@/components/icons";
import { SettingsSection } from "@/components/SettingsPage";
import {
  Popover,
  PopoverContent,
  PopoverTrigger,
} from "@/components/ui/popover";
import { useCoreEventContext } from "@/context/CoreEvents";
import { motorId, useLiveValues } from "@/hooks/useLiveValues";
import KeyBar from "@/layout/KeyBar";
import { copyText } from "@/lib/clipboard";
import { errorText } from "@/lib/errors";
import { mix } from "@/theme/color";
import ThemeIcon from "@/theme/ThemeIcon";
import { useTheme } from "@/theme/ThemeProvider";
import type { FeToyEvent } from "@bindings/FeToyEvent";
import { FeVCToy } from "@bindings/FeVCToy";
import { FeVCToyFeature } from "@bindings/FeVCToyFeature";
import { ToyPower } from "@bindings/ToyPower";
import { listen } from "@tauri-apps/api/event";
import {
  BatteryFull,
  BatteryLow,
  BatteryMedium,
  BatteryWarning,
  Copy,
  Hourglass,
  MoreHorizontal,
  Plug,
  Trash2,
  WifiOff,
} from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { LISTEN, OSC } from "../data/constants";
import { appExtensions } from "../extensions";
import IconButton, {
  menuItem,
  menuItemDanger,
  menuPanel,
} from "../layout/IconButton";
import { cn } from "../lib/utils";
import FeatureForm from "./FeatureForm";
import { featureIcons, featureLabel } from "./featureMeta";
import FeatureTest from "./FeatureTest";
import ToySettings from "./ToySettings";

/*
 * A toy's page. The title bar: the toy's icon with its connection light,
 * its name, battery and (in apps built on Hedon) which settings it
 * uses; on the right, Test, Toy settings, and the rare actions behind ⋯.
 * Under it the motors as tabs, each with its on/off light, its parameter
 * count and a line showing its level live. Then the selected motor's
 * settings as rows, like Settings.
 */

/** How long Delete waits for the confirming second click */
const CONFIRM_TIMEOUT_MS = 4000;

export default function Toy({
  toy,
  onRemove,
  list,
}: {
  toy: FeVCToy;
  onRemove: (toy: FeVCToy) => Promise<void>;
  /** The page's list of toys, under the title on the left (ToysPage) */
  list?: ReactNode;
}) {
  const [selectedFeatureIndex, setSelectedFeatureIndex] = useState(0);
  const ToyHeaderSlot = appExtensions.ToyHeader;
  const ToySettingsRowsSlot = appExtensions.ToySettingsRows;
  const live = useLiveValues();
  // The forms keep their own copy of the settings while open: when the
  // backend loads them again (e.g. after an avatar change), start the forms
  // over with the new ones
  const [reloads, setReloads] = useState(0);
  useEffect(() => {
    const unlisten = listen<FeToyEvent>(LISTEN.TOY_EVENT, (event) => {
      if (event.payload.kind === "Reloaded") setReloads((n) => n + 1);
    });
    return () => {
      unlisten.then((u) => u());
    };
  }, []);

  const { config } = useCoreEventContext();
  // The Settings "advanced" switches decide what starts open
  const [toySettingsOpen, setToySettingsOpen] = useState(
    () => config?.show_toy_advanced ?? false,
  );
  const [advancedOpen, setAdvancedOpen] = useState(
    () => config?.show_feature_advanced ?? false,
  );
  // The page's scrolling body; opening Toy settings from elsewhere (an
  // extension's key) brings it into view at the top
  const bodyRef = useRef<HTMLDivElement>(null);
  const openSettings = () => {
    setToySettingsOpen(true);
    bodyRef.current?.scrollTo({ top: 0, behavior: "smooth" });
  };

  const clampedIndex =
    toy.features.length === 0
      ? 0
      : Math.min(selectedFeatureIndex, toy.features.length - 1);

  useEffect(() => {
    // The toy can go offline and come back different
    if (selectedFeatureIndex >= toy.features.length) setSelectedFeatureIndex(0);
  }, [toy, selectedFeatureIndex]);

  function toyFeatureKey(t: FeVCToy, f: FeVCToyFeature) {
    return `${t.toy_name} ${t.sub_id} ${f.feature_type} ${f.feature_index}`;
  }

  const shortName = toy.toy_name.replace(/^Lovense /, "");
  // Where the selected motor's on switch goes, at the end of the tabs (the
  // form puts it there, as it keeps the motor's settings)
  const [switchSlot, setSwitchSlot] = useState<HTMLDivElement | null>(null);
  const selected = toy.features[clampedIndex];
  // The toy's strongest motor right now, for its tile
  const output = toy.toy_connected
    ? Math.max(
        0,
        ...toy.features.map((f) => live.motors.get(motorId(toy, f)) ?? 0),
      )
    : 0;

  return (
    <div className="flex h-full w-full min-w-0 flex-col text-left text-sm">
      <div className="flex shrink-0 items-center gap-3 pb-3">
        {/* Connected: the tile fills from the bottom with what the toy is
            doing, and its icon shakes a little while it runs. Offline: a
            dashed outline, grey */}
        <div
          className={cn(
            "relative grid h-9 w-9 shrink-0 place-items-center overflow-hidden rounded-lg transition-colors",
            toy.toy_connected
              ? "bg-theme-primary/15 text-theme-primary"
              : "border border-dashed border-theme-border text-theme-muted",
          )}
          {...tipAttrs(toy.toy_connected ? "Connected" : "Offline")}
        >
          <span
            aria-hidden="true"
            className="absolute inset-x-0 bottom-0 bg-theme-primary/25 transition-[height] duration-150 ease-out"
            style={{ height: `${Math.round(output * 100)}%` }}
          />
          <ThemeIcon
            className={cn("relative h-5 w-5", output > 0.02 && "toy-buzz")}
          />
        </div>
        <h1
          className="min-w-0 truncate text-xl font-bold text-theme-text"
          {...(shortName !== toy.toy_name ? tipAttrs(toy.toy_name) : {})}
        >
          {shortName}
        </h1>
        <Battery power={toy.toy_power} />
      </div>

      <div className="flex min-h-0 flex-1">
        {list}
        <div className="flex min-h-0 min-w-0 flex-1 flex-col">
          <div className="flex shrink-0 items-center gap-3 pb-2">
            <div
              role="tablist"
              aria-label="Motors"
              data-tour="motors"
              className="no-scrollbar flex min-w-0 flex-1 select-none gap-1 overflow-x-auto overflow-y-hidden"
            >
              {toy.features.map((feature, i) => (
                <FeatureTab
                  key={toyFeatureKey(toy, feature)}
                  feature={feature}
                  label={featureLabel(toy.features, i)}
                  level={live.motors.get(motorId(toy, feature))}
                  selected={i == clampedIndex}
                  onClick={() => setSelectedFeatureIndex(i)}
                />
              ))}
            </div>
            {/* On the tabs' line: the selected motor's switch and test, then
            the toy's settings and more */}
            <div className="flex shrink-0 items-center pr-4">
              <KeyBar>
                {/* The motor's switch, the bar's first part (FeatureForm puts
                it here) */}
                <div ref={setSwitchSlot} className="flex empty:hidden" />
                {selected && (
                  <FeatureTest
                    toy={toy}
                    feature={selected}
                    label={featureLabel(toy.features, clampedIndex)}
                  />
                )}
                {ToyHeaderSlot && (
                  <ToyHeaderSlot toy={toy} openSettings={openSettings} />
                )}
                {/* Worded, unlike the others: it was hard to find */}
                <IconButton
                  tone="key"
                  size="sm"
                  className="flex w-auto gap-1.5 pl-2 pr-2.5 text-sm"
                  tip="Toy settings"
                  hint="OSC battery, anatomy, update rate"
                  pressed={toySettingsOpen}
                  onClick={() => setToySettingsOpen((o) => !o)}
                >
                  <ToySettingsIcon className="h-4 w-4" />
                  Settings
                </IconButton>
                <MoreMenu key={toy.toy_name} toy={toy} onRemove={onRemove} />
              </KeyBar>
            </div>
          </div>

          {/* Sunk a little below the title and tabs, where a line was */}
          <div
            ref={bodyRef}
            className="page-sunk scrollbar min-h-0 flex-1 overflow-y-auto pr-4 [--sunk-l:0.625rem] [--sunk-r:1rem]"
          >
            {/* Up a pixel: the scroller's top edge hides the first line */}
            <div className="-mt-px pl-2.5">
              {toySettingsOpen && (
                <SettingsSection
                  id="toy"
                  title="Toy settings"
                  Icon={ToySettingsIcon}
                  body={
                    <>
                      <ToySettings toy={toy} key={reloads} />
                      {ToySettingsRowsSlot && (
                        <ToySettingsRowsSlot
                          toy={toy}
                          openSettings={openSettings}
                        />
                      )}
                    </>
                  }
                />
              )}
              {selected ? (
                <FeatureForm
                  toy={toy}
                  selectedIndex={clampedIndex}
                  live={live}
                  switchSlot={switchSlot}
                  advancedOpen={advancedOpen}
                  onAdvancedOpenChange={setAdvancedOpen}
                  key={`${toyFeatureKey(toy, selected)} ${reloads}`}
                />
              ) : (
                <div className="py-10 text-center text-theme-muted">
                  This toy has no motors Hedon can drive.
                </div>
              )}
              <div className="h-6" />
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}

/** The battery as an icon, its colour going from green to red as it drains */
function Battery({ power }: { power: ToyPower }) {
  const { colors } = useTheme().theme;
  let tip: string;
  let Icon = Plug;
  let color: string | undefined;
  if (power === "NoBattery") {
    tip = "No battery";
  } else if (power === "Offline") {
    tip = "Offline";
    Icon = WifiOff;
  } else if (power === "Pending") {
    tip = "Reading the battery…";
    Icon = Hourglass;
  } else {
    const b = power.Battery;
    tip = `Battery ${Math.round(b * 100)}%`;
    color = mix(colors.danger, colors.success, b);
    Icon =
      b <= 0.1
        ? BatteryWarning
        : b <= 0.4
          ? BatteryLow
          : b <= 0.7
            ? BatteryMedium
            : BatteryFull;
  }
  return (
    <span
      className="shrink-0 text-theme-muted"
      style={color ? { color } : undefined}
      aria-label={tip}
      {...tipAttrs(tip)}
    >
      <Icon className="h-5 w-5" />
    </span>
  );
}

/**
 * The rare actions: copy the toy's OSC battery address, and (while it's
 * offline) delete it, with a second click to confirm.
 */
function MoreMenu({
  toy,
  onRemove,
}: {
  toy: FeVCToy;
  onRemove: (toy: FeVCToy) => Promise<void>;
}) {
  const [open, setOpen] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [removing, setRemoving] = useState(false);

  useEffect(() => {
    if (!confirming) return;
    const t = setTimeout(() => setConfirming(false), CONFIRM_TIMEOUT_MS);
    return () => clearTimeout(t);
  }, [confirming]);

  const address = `${OSC.DATA_PREFIX}${toy.toy_name.replaceAll(" ", "_").toLowerCase()}/${toy.sub_id}/battery`;

  async function copy() {
    setOpen(false);
    try {
      await copyText(address);
      toast.info(`Copied to clipboard\n${address}`);
    } catch (e) {
      toast.error(`Couldn't copy\n${errorText(e)}`);
    }
  }

  async function remove() {
    if (!confirming) {
      setConfirming(true);
      return;
    }
    setConfirming(false);
    setRemoving(true);
    await onRemove(toy);
    setRemoving(false);
    setOpen(false);
  }

  return (
    <Popover
      open={open}
      onOpenChange={(o) => {
        setOpen(o);
        if (!o) setConfirming(false);
      }}
    >
      <PopoverTrigger asChild>
        <IconButton
          tip={open ? undefined : "More"}
          aria-label="More"
          open={open}
          tone="key"
          size="sm"
          className={cn("w-8", open && "bg-theme-primary/15")}
        >
          <MoreHorizontal className="h-4 w-4" />
        </IconButton>
      </PopoverTrigger>
      <PopoverContent
        align="end"
        sideOffset={6}
        className={cn("w-60", menuPanel)}
      >
        <button
          type="button"
          onClick={copy}
          className={menuItem}
          {...tipAttrs(address)}
        >
          <Copy className="h-4 w-4 text-theme-muted" />
          Copy its OSC battery address
        </button>
        {/* The tip on a wrapper, so it still shows while the button is
            disabled */}
        <div
          {...tipAttrs(
            toy.toy_connected
              ? "Only offline toys can be deleted. Turn it off or disconnect it first."
              : "Forget this toy and delete its saved settings. It comes back with default settings if it connects again.",
          )}
        >
          <button
            type="button"
            onClick={remove}
            disabled={toy.toy_connected || removing}
            className={cn(
              menuItem,
              menuItemDanger,
              confirming && "bg-theme-danger/15",
            )}
          >
            <Trash2 className="h-4 w-4" />
            {confirming ? "Click again to delete" : "Delete toy"}
          </button>
        </div>
      </PopoverContent>
    </Popover>
  );
}

/** A motor's tab: its icon with an on/off light, a count, and its level */
function FeatureTab({
  feature,
  label,
  level,
  selected,
  onClick,
}: {
  feature: FeVCToyFeature;
  label: string;
  /** What the motor was really sent, 0 to 1, while Hedon runs */
  level: number | undefined;
  selected: boolean;
  onClick: () => void;
}) {
  const Icon = featureIcons[feature.feature_type];
  const params = feature.osc_parameters.length;
  const on = feature.feature_enabled;
  return (
    <button
      type="button"
      role="tab"
      aria-selected={selected}
      onClick={onClick}
      {...tipAttrs(
        `${on ? "On" : "Off"}, ${params} ${params === 1 ? "parameter" : "parameters"}${
          level !== undefined ? `, at ${Math.round(level * 100)}%` : ""
        }`,
        { title: label },
      )}
      className={cn(
        "relative flex shrink-0 items-center gap-2 whitespace-nowrap px-3 pb-2.5 pt-2 text-sm transition-colors",
        selected ? "text-theme-text" : "text-theme-muted hover:text-theme-text",
      )}
    >
      {/* On: the icon in the theme's colour; off: faded */}
      <Icon
        className={cn(
          "h-4 w-4 shrink-0",
          on ? "text-theme-primary" : "opacity-45",
        )}
      />
      {label}
      <span className="text-xs tabular-nums text-theme-muted">{params}</span>
      {/* Its level, live; the selected tab's track lights up */}
      <span
        className={cn(
          "absolute inset-x-3 bottom-[5px] h-[2px] overflow-hidden rounded-full transition-colors",
          selected ? "bg-theme-primary/40" : "bg-theme-border/40",
        )}
      >
        <span
          className="block h-full rounded-full bg-theme-primary transition-[width] duration-100"
          style={{ width: `${(level ?? 0) * 100}%` }}
        />
      </span>
    </button>
  );
}
