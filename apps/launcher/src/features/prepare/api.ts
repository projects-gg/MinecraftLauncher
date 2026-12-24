import { commands, type PrepareStatusView } from "@/bindings";
import { listen } from "@/lib/api/listen";
import { isTauri } from "@/lib/platform";
import { mockPrepare } from "./mock";

/** Background preparation in the launcher (`src-tauri/src/prepare.rs`). */
export interface PrepareApi {
  /**
   * The setting and the instance the command bar shows, with its version ("mc/loader/version"):
   * called whenever one of them changes.
   */
  configure(enabled: boolean, instanceId: string | null, version: string | null): Promise<void>;
  /**
   * The pointer or the keyboard reached OYNA: the launcher does what a launch of the instance does
   * first, a moment early (`src-tauri/src/ahead.rs`). Changes nothing and tells nothing.
   */
  ahead(instanceId: string): void;
  /** What to show now (after the page loaded or came back on screen). */
  status(): Promise<PrepareStatusView>;
  /** Status changes. Returns an unsubscribe function. */
  onStatus(listener: (status: PrepareStatusView) => void): () => void;
}

const tauriPrepare: PrepareApi = {
  configure: (enabled, instanceId, version) =>
    commands.prepareConfigure(enabled, instanceId, version),
  ahead: (instanceId) => void commands.launchAhead(instanceId).catch(() => {}),
  status: () => commands.prepareStatus(),
  onStatus(listener) {
    const unlisten = listen<PrepareStatusView>("prepare-status", (event) =>
      listener(event.payload),
    );
    return () => {
      void unlisten.then((off) => off());
    };
  },
};

export const prepareApi: PrepareApi = isTauri() ? tauriPrepare : mockPrepare;
