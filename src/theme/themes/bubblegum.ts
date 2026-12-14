import { Candy } from "lucide-react";
import { defineTheme } from "../defineTheme";

// The light theme: hot pink and lilac on soft pale pink with dark plum text,
// cat ears, and bows, hearts and sparkles
export default defineTheme({
  id: "bubblegum",
  name: "Bubblegum",
  scheme: "light",
  colors: {
    background: "#fffafc",
    surface: "#fff0f6",
    raised: "#ffe3ef",
    border: "#b8407c",
    text: "#2a0820",
    muted: "#6a2a57",
    primary: "#d6186f",
    secondary: "#8338d0",
    success: "#0e7a51",
    danger: "#c0122f",
    info: "#1f56b8",
    warning: "#a56200",
    onAccent: "#ffffff",
  },
  logo: {
    // Plum name, lilac rings, a pink dot: set by hand, as the shared
    // gradient shades toward the background and would wash out on pale pink
    stops: [
      { brightness: 0, color: "#2a0820" },
      { brightness: 0.1, color: "#2a0820" },
      { brightness: 0.18, color: "#7a35c0" },
      { brightness: 0.29, color: "#9a4fe0" },
      { brightness: 0.36, color: "#b81f68" },
      { brightness: 0.45, color: "#d0257a" },
      { brightness: 0.56, color: "#e0297f" },
      { brightness: 0.68, color: "#ec5498" },
      { brightness: 0.97, color: "#f7a8cc" },
      { brightness: 1, color: "#fbc4dd" },
    ],
    glow: null,
  },
  text: {
    scanButton: "Look for toys",
    scanning: "Searching",
  },
  decorations: {
    ears: "cat",
    pattern: "bubblegum",
    icon: Candy,
    shadows: "glow",
  },
});
