import * as SwitchPrimitive from "@radix-ui/react-switch";
import { SwitchProps } from "@radix-ui/react-switch";
import { type CSSProperties } from "react";

/*
 * The app's on/off switch: a flat raised key like the app's buttons, saying
 * ON or OFF, its lamp line lit when on. Sized in em (the size sets the font
 * size), so one drawing serves every size. Styles in index.css.
 */

/** The colour it lights when on */
const themeColors = {
  // Default switch: the accent
  "white-cyan": "var(--theme-primary)",
  // On/off for the whole app: green
  "red-green": "var(--theme-success)",
};

/** Font sizes in px */
const sizes = {
  small: 16,
  medium: 24,
  large: 40,
};

export default function Switch(
  props: SwitchProps & {
    theme?: keyof typeof themeColors;
    size?: keyof typeof sizes;
  },
) {
  const { theme, size, ...rest } = props;
  return (
    <SwitchPrimitive.Root
      {...rest}
      style={
        {
          fontSize: sizes[size ?? "medium"],
          "--sw-on": themeColors[theme ?? "white-cyan"],
        } as CSSProperties
      }
      className="hedon-switch relative inline-flex shrink-0 cursor-pointer focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-theme-primary/70 disabled:cursor-not-allowed disabled:opacity-50"
    >
      <span className="sw-label" aria-hidden="true">
        {props.checked ? "ON" : "OFF"}
      </span>
      <span className="sw-lamp" />
    </SwitchPrimitive.Root>
  );
}
