import { Activity } from "lucide-react";
import { defineTheme } from "../defineTheme";
import { logoGradient } from "../logo";

// Electric: blue and violet current on blue-black, bright neon glows and a
// scatter of lightning bolts and sparks
export default defineTheme({
  id: "voltage",
  name: "Voltage",
  colors: {
    background: "#04060e",
    surface: "#0a0f22",
    raised: "#111934",
    border: "#26346a",
    text: "#eef3ff",
    muted: "#8e9cc6",
    primary: "#3fa9ff",
    secondary: "#a46bff",
    success: "#4dffb5",
    danger: "#ff4f7b",
    info: "#7fd8ff",
    warning: "#ffd84d",
    onAccent: "#030614",
  },
  logo: {
    stops: logoGradient({
      outline: "#eef3ff",
      vibe: "#a46bff",
      lips: "#3fa9ff",
      background: "#04060e",
      shade: 0.6,
    }),
  },
  text: {
    scanButton: "Find toys",
    scanning: "Charging up",
  },
  decorations: {
    pattern: "voltage",
    icon: Activity,
    shadows: "neon",
    font: "sans",
  },
});
