// `capesApi` (CREW-CAPE, "Ekip Pelerini" and Premium Club): the app's commands, or the browser preview's
// mock. Kept out of `api` like the other optional features.
import { isTauri } from "../platform";
import { mockCapes } from "./capes-mock";
import { tauriCapes } from "./capes-tauri";
import type { CapesApi } from "./capes-types";

export const capesApi: CapesApi = isTauri() ? tauriCapes : mockCapes;

export * from "./capes-types";
