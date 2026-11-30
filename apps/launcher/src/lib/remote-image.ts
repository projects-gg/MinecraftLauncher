// Whether a remote picture has loaded, shared by every place that shows it (UI-POLISH). A face drawn
// as a CSS background (a skin's head) has no error of its own: on a slow or failed load it stayed an
// empty circle for the whole session. So the picture is asked for once here, its outcome is kept for
// the page's life, and a failed one is asked for again later (back online, the window seen again, or
// the next face that needs it after a while), never in a loop.
import { useLayoutEffect, useSyncExternalStore } from "react";

export type RemoteImageStatus = "loading" | "ready" | "failed";

interface Entry {
  status: RemoteImageStatus;
  /** When it settled or started, for the retry's wait. */
  at: number;
}

/** Pictures kept (a friends list holds a few dozen faces). */
const MAX_ENTRIES = 256;
/** A failed picture is asked for again only after this long. */
export const RETRY_AFTER_MS = 30_000;

const entries = new Map<string, Entry>();
const listeners = new Set<() => void>();

function notify(): void {
  for (const listener of listeners) listener();
}

function settle(url: string, entry: Entry): void {
  entries.delete(url);
  entries.set(url, entry);
  while (entries.size > MAX_ENTRIES) {
    const oldest = entries.keys().next().value;
    if (oldest === undefined) break;
    entries.delete(oldest);
  }
  notify();
}

/** Starts loading `url` unless it is loading, loaded, or failed less than a while ago. */
export function loadRemoteImage(url: string, now = Date.now()): void {
  const known = entries.get(url);
  if (known && (known.status !== "failed" || now - known.at < RETRY_AFTER_MS)) return;
  if (typeof Image !== "function") return;
  const image = new Image();
  image.decoding = "async";
  image.referrerPolicy = "no-referrer";
  image.src = url;
  // Already in the browser's memory: ready in the same frame, no letter shown first.
  if (image.complete && image.naturalWidth > 0) {
    settle(url, { status: "ready", at: now });
    return;
  }
  settle(url, { status: "loading", at: now });
  image.decode().then(
    () => settle(url, { status: "ready", at: Date.now() }),
    () => settle(url, { status: "failed", at: Date.now() }),
  );
}

/** Asks again for every picture that failed a while ago (the network or the window came back). */
export function retryFailedImages(now = Date.now()): void {
  for (const [url, entry] of [...entries]) {
    if (entry.status === "failed" && now - entry.at >= RETRY_AFTER_MS) loadRemoteImage(url, now);
  }
}

let watching = false;

function subscribe(listener: () => void): () => void {
  if (!watching && typeof window !== "undefined") {
    watching = true;
    window.addEventListener("online", () => retryFailedImages());
    document.addEventListener("visibilitychange", () => {
      if (!document.hidden) retryFailedImages();
    });
  }
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** The status of `url` (loading until asked), loading it when a component first needs it. */
export function useRemoteImage(url: string | undefined): RemoteImageStatus {
  const status = useSyncExternalStore(
    subscribe,
    () => (url ? entries.get(url)?.status : undefined) ?? "loading",
    () => "loading" as const,
  );
  // Before paint: a picture the browser already holds shows at once, without the letter first.
  useLayoutEffect(() => {
    if (url) loadRemoteImage(url);
  }, [url]);
  return status;
}

/** Tests only: forget every picture. */
export function resetRemoteImages(): void {
  entries.clear();
}
