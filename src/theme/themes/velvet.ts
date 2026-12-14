import { Gem } from "lucide-react";
import { defineTheme } from "../defineTheme";
import { logoGradient } from "../logo";

// Luxurious: deep wine velvet with warm gold, serif type, soft glows, and
// roses, hearts and glints of gold
export default defineTheme({
  id: "velvet",
  name: "Velvet",
  colors: {
    background: "#12060b",
    surface: "#1e0a13",
    raised: "#2b0f1c",
    border: "#5a2340",
    text: "#fbefe6",
    muted: "#c39fa6",
    primary: "#f0c05a",
    secondary: "#d9507a",
    success: "#9fdcaa",
    danger: "#ff6b4a",
    info: "#a9c4ff",
    warning: "#ffa94d",
    onAccent: "#1a0710",
  },
  logo: {
    // Cream name, wine rings, a gold dot
    stops: logoGradient({
      outline: "#fbefe6",
      vibe: "#d9507a",
      lips: "#f0c05a",
      background: "#12060b",
      shade: 0.6,
    }),
  },
  text: {
    scanButton: "Look for toys",
    scanning: "Searching",
  },
  decorations: {
    pattern: "velvet",
    icon: Gem,
    shadows: "glow",
    font: "serif",
  },
});
