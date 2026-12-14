import { loadExtensions } from "./extensions";

/*
 * The extensions are settled first: several modules read them as they load,
 * so the app is imported only after (boot.tsx renders it).
 */
void loadExtensions().then(() => import("./boot"));
