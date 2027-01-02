import { Segments } from "@/components/Controls";
import { tipAttrs } from "@/components/HoverTips";
import {
  InputFilterIcon,
  ParametersIcon,
  ProcessorIcon,
  SmoothingIcon,
} from "@/components/icons";
import { SettingsRow } from "@/components/SettingsPage";
import SetupWarning from "@/components/SetupWarning";
import { FreeTextOptions } from "@/components/ui/FreeTextOptions";
import { useAvatarCatalog } from "@/context/AvatarCatalog";
import { useCoreEventContext } from "@/context/CoreEvents";
import { ProcessingModes, StrokerMotions } from "@/data/stringArrayTypes";
import IconButton from "@/layout/IconButton";
import { Select } from "@/layout/Select";
import { FeProcessingMode } from "@bindings/FeProcessingMode";
import type { FeVCToyFeature } from "@bindings/FeVCToyFeature";
import type { StrokerMotion } from "@bindings/StrokerMotion";
import { Check, Info, Plus, X } from "lucide-react";
import { useState } from "react";
import { toast } from "sonner";
import { OSC, TOOLTIP } from "../data/constants";
import { appExtensions } from "../extensions";
import ParameterField, { isPlaceholder, parameterName } from "./ParameterField";

import {
  isStroker,
  useFeatureFormContext,
  useSlotProps,
} from "./FeatureFormContext";

/* A motor's inputs: the input processor (SPS, TPS), its parameters and the input filter. */

/** The enable switches newer SPS avatars have (src-tauri osc/sps_switch.rs) */
const SPS_SWITCHES = ["OGB/Enabled", "OGB_ENABLED"];

/**
 * While Hedon is on and this feature uses SPS, Hedon keeps the
 * avatar's SPS haptics switch on (newer SPS avatars send nothing without
 * it). Says so when the current avatar has one, naming it.
 */
function SpsSwitchNote({ feature }: { feature: FeVCToyFeature }) {
  const { isEnabled } = useCoreEventContext();
  const { catalog } = useAvatarCatalog();
  if (
    !isEnabled ||
    !feature.feature_enabled ||
    feature.penetration_system.pen_system_type !== "Sps" ||
    catalog.status !== "Ready"
  )
    return null;
  const on = SPS_SWITCHES.filter((name) =>
    catalog.parameters.some((p) => p.address === `/avatar/parameters/${name}`),
  );
  if (on.length === 0) return null;
  return (
    <div className="mt-1.5 flex items-start gap-1.5 text-xs text-theme-muted">
      <Check className="mt-px h-3.5 w-3.5 shrink-0 text-theme-success" />
      <span>
        This avatar&apos;s SPS haptics are on: Hedon keeps{" "}
        {on.map((name, i) => (
          <span key={name}>
            {i > 0 && " and "}
            <code>{name}</code>
          </span>
        ))}{" "}
        on while it&apos;s listening.
      </span>
    </div>
  );
}

export function InputProcessor() {
  const { feature, setToyFeature, handleFeatureAlter, check } =
    useFeatureFormContext();
  const slotProps = useSlotProps();
  const ProcessorSlot = appExtensions.featureForm?.Processor;

  function handleInputProcessor<
    K extends "pen_system_type" | "pen_system_processing_mode",
  >(key: K, value: FeVCToyFeature["penetration_system"][K]) {
    setToyFeature((f) => {
      const newF = {
        ...f,
        penetration_system: {
          ...f.penetration_system,
          [key]: value,
        },
      };
      handleFeatureAlter(newF);
      return newF;
    });
  }

  const system = feature.penetration_system.pen_system_type;
  return (
    <>
      <SettingsRow
        icon={ProcessorIcon}
        label="Processor"
        tip={TOOLTIP.InputProcessor}
        keywords="sps tps penetration"
        below={
          <>
            {check?.system_missing === "Sps" && (
              <SetupWarning className="mb-1.5">
                Your current avatar has no SPS zones, so this processor
                won&apos;t react. Choose the system your avatar uses.
              </SetupWarning>
            )}
            {check?.system_missing === "Tps" && (
              <SetupWarning className="mb-1.5">
                Your current avatar has no TPS parameters, so this processor
                won&apos;t react. Choose the system your avatar uses.
              </SetupWarning>
            )}
            <SpsSwitchNote feature={feature} />
            {ProcessorSlot && <ProcessorSlot {...slotProps} />}
          </>
        }
      >
        {/* Marked for the SPS walkthrough, which waits for SPS here */}
        <div data-tour="processor" data-value={system} className="flex">
          <Segments
            label="Processor"
            value={system}
            onChange={(v) => handleInputProcessor("pen_system_type", v)}
            options={[
              { value: "None", label: "None", tip: "No processor" },
              { value: "Sps", label: "SPS", tip: "SPS (VRCFury)" },
              { value: "Tps", label: "TPS", tip: "TPS (Dynamic Penetration)" },
            ]}
          />
        </div>
      </SettingsRow>
      {system !== "None" && isStroker(feature) && (
        <SettingsRow
          icon={SmoothingIcon}
          label="Processor mode"
          tip="How depth moves the stroker. Follow goes where it is, Rhythm plays strokes in time with it, Stroke strokes faster the deeper."
        >
          <div data-tour="processor-mode" className="flex">
            <Select
              name="processor_motion"
              className="w-auto min-w-[7.5rem]"
              value={feature.stroker.processor_motion}
              onValueChange={(v) =>
                setToyFeature((f) => {
                  const newF = {
                    ...f,
                    stroker: { ...f.stroker, processor_motion: v },
                  };
                  handleFeatureAlter(newF);
                  return newF;
                })
              }
              options={StrokerMotions}
            />
          </div>
        </SettingsRow>
      )}
      {system !== "None" && !isStroker(feature) && (
        <SettingsRow
          icon={SmoothingIcon}
          label="Processor mode"
          tip="How the processor's value becomes a level, as for a parameter."
        >
          <div data-tour="processor-mode" className="flex">
            <Select
              name="pen_system_processing_mode"
              className="w-auto min-w-[7.5rem]"
              value={feature.penetration_system.pen_system_processing_mode}
              onValueChange={(v) =>
                handleInputProcessor("pen_system_processing_mode", v)
              }
              options={ProcessingModes}
            />
          </div>
        </SettingsRow>
      )}
    </>
  );
}

/** A parameter row's mode menu: quiet until the row is under the pointer */
const PARAM_MODE_CLASS =
  "h-7 bg-transparent py-0 text-[13px] text-theme-muted shadow-none group-hover/param:bg-theme-text/[0.05] group-hover/param:text-theme-text group-hover/param:shadow-[inset_0_-1px_0_rgb(var(--theme-border))]";

export function Parameters() {
  const {
    feature,
    setToyFeature,
    handleFeatureAlter,
    debouncedAlter,
    check,
    live,
  } = useFeatureFormContext();
  const { catalog } = useAvatarCatalog();
  // The row whose name is being changed
  const [renaming, setRenaming] = useState<number | null>(null);
  // Warnings wait until the field is left, so typing isn't nagged
  const [editingRow, setEditingRow] = useState<number | null>(null);

  function removeParam(parameter: string) {
    setToyFeature((f) => {
      const newF = {
        ...f,
        osc_parameters: f.osc_parameters.filter(
          (param) => param.parameter != parameter,
        ),
      };
      handleFeatureAlter(newF);
      return newF;
    });
  }

  // The parameter being added, typed so far (just the name)
  const [draft, setDraft] = useState("");

  /** Adds a parameter, picked or typed, unless it's there already */
  function addParam(address: string) {
    if (!parameterName(address).trim()) return;
    if (feature.osc_parameters.some((p) => p.parameter === address)) {
      toast.error(`${parameterName(address)} is already added`);
      return;
    }
    setToyFeature((f) => {
      const newF = {
        ...f,
        osc_parameters: [
          ...f.osc_parameters,
          {
            parameter: address,
            processing_mode: "Raw" as const,
            ...(isStroker(f) && { stroker_motion: "Follow" as const }),
          },
        ],
      };
      handleFeatureAlter(newF);
      return newF;
    });
    setDraft("");
  }

  /** Sets a parameter's address; picks apply at once, typing is debounced */
  function setParam(address: string, paramIndex: number, typed: boolean) {
    setToyFeature((f) => {
      const newParams = [...f.osc_parameters];
      newParams[paramIndex] = { ...newParams[paramIndex], parameter: address };
      const newF = { ...f, osc_parameters: newParams };
      if (typed) debouncedAlter(newF);
      else handleFeatureAlter(newF);
      return newF;
    });
  }

  function handleOscParamMode(mode: FeProcessingMode, paramIndex: number) {
    setToyFeature((f) => {
      const newParams = [...f.osc_parameters];
      newParams[paramIndex] = {
        ...newParams[paramIndex],
        processing_mode: mode,
      };
      const newF = {
        ...f,
        osc_parameters: newParams,
      };
      handleFeatureAlter(newF);
      return newF;
    });
  }

  function handleStrokerMotion(motion: StrokerMotion, paramIndex: number) {
    setToyFeature((f) => {
      const newParams = [...f.osc_parameters];
      newParams[paramIndex] = {
        ...newParams[paramIndex],
        stroker_motion: motion,
      };
      const newF = { ...f, osc_parameters: newParams };
      handleFeatureAlter(newF);
      return newF;
    });
  }

  function normalizeOscParameter(p: string) {
    return `${OSC.PARAM_PREFIX}${p.replaceAll(" ", "_")}`;
  }

  /** The hint or warning under a parameter row, if it needs one */
  function rowNote(address: string, paramIndex: number) {
    if (editingRow === paramIndex) return null;
    const missing = check?.missing.find((m) => m.address === address);
    if (missing && isPlaceholder(address)) {
      return catalog.status === "Ready" ? (
        <div className="mt-1.5 text-xs text-theme-muted">
          Pick one of your avatar&apos;s parameters, or type its name.
        </div>
      ) : null;
    }
    if (missing) {
      return (
        <SetupWarning>
          Your current avatar has no parameter named{" "}
          <code>{parameterName(address)}</code>.
          {missing.suggestion && (
            <>
              {" "}
              <button
                type="button"
                className="underline underline-offset-2 hover:text-theme-text"
                onClick={() =>
                  setParam(missing.suggestion as string, paramIndex, false)
                }
              >
                Use <code>{parameterName(missing.suggestion)}</code>
              </button>
            </>
          )}
        </SetupWarning>
      );
    }
    if (check?.unusable.some((u) => u.address === address)) {
      return (
        <SetupWarning>
          <code>{parameterName(address)}</code> is a whole-number (int)
          parameter. Hedon can only use float and bool parameters.
        </SetupWarning>
      );
    }
    const param = catalog.parameters.find((p) => p.address === address);
    if (param?.group === "VrcFury") {
      return (
        <div className="mt-1.5 flex items-start gap-1.5 text-xs text-theme-muted">
          <Info className="mt-px h-3.5 w-3.5 shrink-0" />
          <span>
            Made by VRCFury, so it can change when the avatar is rebuilt. Pick
            it again if the toy stops reacting.
          </span>
        </div>
      );
    }
    return null;
  }

  return (
    <SettingsRow
      icon={ParametersIcon}
      label="Parameters"
      tip="The avatar parameters that drive this motor. The strongest wins."
      keywords="osc avatar"
      below={
        // Rows set in under the label, no line. How many there are is marked
        // for the walkthroughs, which wait for one to be added
        <div
          data-tour="parameters"
          data-count={feature.osc_parameters.length}
          className="mt-1 pl-[30px]"
        >
          {feature.osc_parameters.map((param, paramIndex) => {
            const name = parameterName(param.parameter);
            const kind = catalog.parameters.find(
              (p) => p.address === param.parameter,
            )?.kind;
            const value = live.params.get(param.parameter);
            const editing =
              renaming === paramIndex || isPlaceholder(param.parameter);
            return (
              // Keyed by index on purpose: keying by the parameter name would
              // remount the field on every keystroke and lose focus
              <div key={paramIndex}>
                <div className="group/param grid h-9 grid-cols-[minmax(0,1fr)_6.5rem_7.5rem_1.75rem] items-center gap-3 rounded-md px-2 transition-colors hover:bg-theme-raised/70">
                  {editing ? (
                    <ParameterField
                      className="h-7 py-0"
                      value={param.parameter}
                      usedElsewhere={feature.osc_parameters
                        .filter((_, i) => i !== paramIndex)
                        .map((p) => p.parameter)}
                      autoFocus={renaming === paramIndex}
                      onType={(typed) =>
                        setParam(normalizeOscParameter(typed), paramIndex, true)
                      }
                      onPick={(address) => {
                        setParam(address, paramIndex, false);
                        setRenaming(null);
                      }}
                      onEnter={() => setRenaming(null)}
                      onFocusChange={(focused) => {
                        setEditingRow(focused ? paramIndex : null);
                        if (!focused) setRenaming(null);
                      }}
                    />
                  ) : (
                    <button
                      type="button"
                      onClick={() => setRenaming(paramIndex)}
                      {...tipAttrs(param.parameter, {
                        hint: "Click to change it",
                      })}
                      className="flex min-w-0 items-baseline gap-2 text-left"
                    >
                      <span className="truncate text-[13px] text-theme-text">
                        {name}
                      </span>
                      {kind && (
                        <span className="shrink-0 text-[11px] text-theme-muted">
                          {kind.toLowerCase()}
                        </span>
                      )}
                    </button>
                  )}
                  <LiveValue value={value} />
                  {/* The newest one's is marked for the walkthroughs */}
                  <div
                    data-tour={
                      paramIndex === feature.osc_parameters.length - 1
                        ? "parameter-mode"
                        : undefined
                    }
                    className="grid"
                  >
                    {isStroker(feature) ? (
                      <Select
                        name="osc_parameter_motion"
                        className={PARAM_MODE_CLASS}
                        value={param.stroker_motion ?? "Follow"}
                        onValueChange={(motion) =>
                          handleStrokerMotion(motion, paramIndex)
                        }
                        options={StrokerMotions}
                      />
                    ) : (
                      <Select
                        name="osc_parameter_mode"
                        className={PARAM_MODE_CLASS}
                        value={param.processing_mode}
                        onValueChange={(mode) =>
                          handleOscParamMode(mode, paramIndex)
                        }
                        options={ProcessingModes}
                      />
                    )}
                  </div>
                  <IconButton
                    tone="danger"
                    size="sm"
                    aria-label={`Remove ${name}`}
                    {...tipAttrs("Remove")}
                    className="opacity-0 focus-visible:opacity-100 group-hover/param:opacity-100"
                    onClick={() => removeParam(param.parameter)}
                  >
                    <X className="h-3.5 w-3.5" />
                  </IconButton>
                </div>
                <div className="px-2">
                  {rowNote(param.parameter, paramIndex)}
                </div>
              </div>
            );
          })}
          {/* Adding is the last row */}
          <div data-tour="add-parameter" className="py-1 pr-[2.5rem]">
            <ParameterField
              className="h-8 w-full"
              lead={<Plus className="h-3.5 w-3.5 shrink-0 text-theme-muted" />}
              placeholder={
                feature.osc_parameters.length === 0
                  ? "Add a parameter so VRChat can drive this: type or pick"
                  : "Add a parameter: type or pick from your avatar"
              }
              value={`${OSC.PARAM_PREFIX}${draft}`}
              usedElsewhere={feature.osc_parameters.map((p) => p.parameter)}
              onType={setDraft}
              onPick={addParam}
              onEnter={() => addParam(normalizeOscParameter(draft.trim()))}
            />
          </div>
        </div>
      }
    />
  );
}

/** What VRChat sends for a parameter right now: a slim bar and the number */
export function LiveValue({ value }: { value: number | undefined }) {
  if (value === undefined) {
    return (
      <span
        className="text-[11px] text-theme-muted/60"
        {...tipAttrs("Nothing from VRChat yet")}
      >
        –
      </span>
    );
  }
  const level = Math.min(1, Math.max(0, Math.abs(value)));
  return (
    <span
      className="flex items-center gap-2 text-[11px] tabular-nums text-theme-muted"
      {...tipAttrs("What VRChat sends right now")}
    >
      <span className="h-1 flex-1 overflow-hidden rounded-full bg-theme-border/60">
        <span
          className="block h-full rounded-full bg-theme-primary transition-[width] duration-100"
          style={{ width: `${level * 100}%` }}
        />
      </span>
      {value.toFixed(2)}
    </span>
  );
}

export function InputFilter() {
  const { feature, setToyFeature, handleFeatureAlter, check } =
    useFeatureFormContext();
  const unmatched = check?.unmatched_tags ?? [];
  const slotProps = useSlotProps();
  const FilterSlot = appExtensions.featureForm?.InputFilter;
  const tagSlot = appExtensions.featureForm?.inputFilterTag;

  function handleInputProcessor(items: string[]) {
    setToyFeature((f) => {
      const newF: FeVCToyFeature = {
        ...f,
        penetration_system: {
          ...f.penetration_system,
          pen_system_input_filter: items,
        },
      };
      handleFeatureAlter(newF);
      return newF;
    });
  }
  return (
    <SettingsRow
      icon={InputFilterIcon}
      label="Input filter"
      tip={TOOLTIP.InputFilter}
      keywords="tags zones"
      below={
        <>
          {unmatched.length > 0 && (
            <SetupWarning className="mb-1.5">
              {unmatched.length === 1 ? "This tag matches" : "These tags match"}{" "}
              no zone on your current avatar: {unmatched.join(", ")}. A tag has
              to be part of a zone&apos;s name, like the name of a socket in
              your SPS menu (capitals count).
            </SetupWarning>
          )}
          {FilterSlot && <FilterSlot {...slotProps} />}
        </>
      }
    >
      <div data-tour="input-filter" className="flex justify-end">
        <FreeTextOptions
          className="max-w-[24rem] justify-end"
          values={feature.penetration_system.pen_system_input_filter ?? []}
          onChange={handleInputProcessor}
          placeholder="tag"
          transform={(s) => s.replaceAll(" ", "_")}
          validator={{
            // eslint-disable-next-line no-useless-escape
            re: /^[\w\/]+$/,
            message: "Only alphanumeric characters and slashes allowed",
          }}
          warnValues={unmatched}
          warnTooltip="No zone on your current avatar has this in its name"
          decorate={tagSlot && ((tag) => tagSlot(tag, slotProps))}
        />
      </div>
    </SettingsRow>
  );
}
