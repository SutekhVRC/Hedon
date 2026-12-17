import * as SwitchPrimitive from "@radix-ui/react-switch";
import { SwitchProps } from "@radix-ui/react-switch";
import { type CSSProperties } from "react";

/*
 * The app's on/off switch: a key like the app's buttons, saying ON or OFF,
 * its lamp line lit when on. Alone it's a rounded key; inside a KeyBar it
 * becomes one part of the bar (square, joined by the bar's dark line).
 * Sized in em (the size sets the font size), so one drawing serves every
 * size. Styles in index.css.
 */

/** The colour it lights when on */
const themeColors = {
  // Default switch: the accent
  "white-cyan": "var(--theme-primary)",
  // On/off for the whole app: green
  "red-green": "var(--theme-success)",
};

/**
 * Font sizes in px, for a key 1.25em tall: 28px, the height of the app's
 * other keys and fields, so it sits level with them and fits a KeyBar.
 * small is the same now; large is a big one.
 */
const sizes = {
  small: 22.4,
  medium: 22.4,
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
      className="hedon-switch relative shrink-0 cursor-pointer disabled:cursor-not-allowed disabled:opacity-50"
    >
      <span className="sw-face" aria-hidden="true">
        {props.checked ? "ON" : "OFF"}
        <span className="sw-lamp" />
      </span>
    </SwitchPrimitive.Root>
  );
}
