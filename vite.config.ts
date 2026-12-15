import react from "@vitejs/plugin-react-swc";
import fs from "fs";
import path from "path";
import { defineConfig, searchForWorkspaceRoot } from "vite";

// What this build adds to the app (src/extensions/types.ts): none, unless
// HEDON_EXTENSIONS names a module whose default export is AppExtensions.
// That module can import the app's own code through "@/" and "@bindings/".
// HEDON_EXTENSIONS_FALLBACK names the module loaded instead when the native
// side asks for it (Extensions::fallback_frontend); none if unset.
const extensions = process.env.HEDON_EXTENSIONS
  ? path.resolve(process.env.HEDON_EXTENSIONS)
  : null;
const fallback = process.env.HEDON_EXTENSIONS_FALLBACK
  ? path.resolve(process.env.HEDON_EXTENSIONS_FALLBACK)
  : null;
const none = path.resolve(import.meta.dirname, "./src/extensions/none.ts");

// The project a module belongs to: the nearest folder above it with a
// package.json. Its own node_modules (libraries only it uses, and their
// stylesheets) are served from there.
function projectOf(file: string): string {
  let dir = path.dirname(file);
  while (!fs.existsSync(path.join(dir, "package.json"))) {
    const up = path.dirname(dir);
    if (up === dir) return path.dirname(file);
    dir = up;
  }
  return dir;
}

export default defineConfig({
  plugins: [react()],
  resolve: {
    // One copy of React, even for libraries an extensions module brings
    // from its own folder
    dedupe: ["react", "react-dom"],
    alias: {
      "@extensions-fallback": fallback ?? none,
      "@extensions": extensions ?? none,
      "@bindings": path.resolve(import.meta.dirname, "./src-tauri/bindings"),
      "@": path.resolve(import.meta.dirname, "./src"),
    },
  },
  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  // prevent vite from obscuring rust errors
  clearScreen: false,
  // tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    // The extensions module may live outside this folder, in a project
    // with its own libraries
    fs: extensions
      ? {
          allow: [
            searchForWorkspaceRoot(process.cwd()),
            projectOf(extensions),
            ...(fallback ? [projectOf(fallback)] : []),
          ],
        }
      : undefined,
  },
  // to make use of `TAURI_DEBUG` and other env variables
  // https://tauri.studio/v1/api/config#buildconfig.beforedevcommand
  envPrefix: ["VITE_", "TAURI_"],
  build: {
    // Tauri supports es2021
    target: process.env.TAURI_PLATFORM == "windows" ? "chrome105" : "safari13",
    // don't minify for debug builds
    minify: !process.env.TAURI_DEBUG ? "esbuild" : false,
    // produce sourcemaps for debug builds
    sourcemap: !!process.env.TAURI_DEBUG,
  },
});
