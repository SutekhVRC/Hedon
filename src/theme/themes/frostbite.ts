import { Snowflake } from "lucide-react";
import { defineTheme } from "../defineTheme";
import { logoGradient } from "../logo";

// Cold and clinical: ice cyan and frosted white on deep navy, sharp corners,
// neon glows and drifting snowflakes
export default defineTheme({
  id: "frostbite",
  name: "Frostbite",
  colors: {
    background: "#040a12",
    surface: "#08121f",
    raised: "#0e1b2d",
    border: "#24405e",
    text: "#effaff",
    muted: "#8fb0c8",
    primary: "#5ee7ff",
    secondary: "#dff4ff",
    success: "#7dffa8",
    danger: "#ff5f86",
    info: "#9ab8ff",
    warning: "#ffd166",
    onAccent: "#03101a",
  },
  logo: {
    stops: logoGradient({
      outline: "#effaff",
      vibe: "#9fc4dc",
      lips: "#5ee7ff",
      background: "#040a12",
      shade: 0.5,
    }),
  },
  text: {
    scanButton: "Find toys",
    scanning: "Scanning",
  },
  decorations: {
    pattern: "frost",
    icon: Snowflake,
    corners: "sharp",
    shadows: "neon",
    font: "sans",
  },
});
