import { describe, expect, it, vi } from "vitest";
import type { RoomAdvice } from "@/lib/api";

const { advise, toastError } = vi.hoisted(() => ({ advise: vi.fn(), toastError: vi.fn() }));
vi.mock("@/lib/api", () => ({ api: { data: { roomAdvice: advise } } }));
vi.mock("@pl/ui", () => ({ toast: { error: toastError } }));
vi.mock("@/lib/i18n", () => ({ default: { t: (key: string) => key } }));

const { roomToast, showRoomToast } = await import("./room-toast");

const MB = 1024 * 1024;
const GB = 1024 * MB;
const nb = String.fromCharCode(0xa0);

describe("roomToast", () => {
  it("keeps the cleanup when it helps, or when the launcher could not say", () => {
    expect(roomToast({ kind: "cleanup" })).toEqual({ action: "makeSpace" });
    expect(roomToast(null)).toEqual({ action: "makeSpace" });
  });

  it("offers the move with the other disk's room", () => {
    const shown = roomToast({
      kind: "move",
      target: "D:\\ProjectsLauncher",
      drive: "D:",
      freeBytes: 412.6 * GB,
    });
    expect(shown.action).toBe("moveData");
    expect(shown.target).toBe("D:\\ProjectsLauncher");
    expect(shown.line?.key).toBe("disk.room.otherDisk");
    expect(shown.line?.values.drive).toBe("D:");
    expect(shown.line?.values.free).toContain(nb);
  });

  it("says what is missing and opens the storage settings when the launcher cannot make room", () => {
    const shown = roomToast({
      kind: "freeUp",
      shortBytes: 900 * MB,
      cleanup: false,
      storageSettings: true,
    });
    expect(shown.action).toBe("storageSettings");
    expect(shown.line?.key).toBe("disk.room.short");
    expect(shown.line?.values.short).toMatch(/^900\u00a0MB$/);
  });

  it("sends to the cleanup while it still frees a fair part, or where no storage page exists", () => {
    expect(
      roomToast({ kind: "freeUp", shortBytes: 3 * GB, cleanup: true, storageSettings: true })
        .action,
    ).toBe("makeSpace");
    expect(
      roomToast({ kind: "freeUp", shortBytes: GB, cleanup: false, storageSettings: false }).action,
    ).toBe("makeSpace");
  });

  it("moves on to the storage settings when a cleanup that frees a part did not end it", () => {
    const advice = {
      kind: "freeUp",
      shortBytes: 3 * GB,
      cleanup: true,
      storageSettings: true,
    } as const;
    expect(roomToast(advice, true).action).toBe("storageSettings");
    expect(roomToast({ ...advice, storageSettings: false }, true).action).toBe("makeSpace");
    // The cleanup that frees all of it stays the answer.
    expect(roomToast({ kind: "cleanup" }, true).action).toBe("makeSpace");
  });

  it("moves on only once the player went to that cleanup", async () => {
    const advice = {
      kind: "freeUp",
      shortBytes: 3 * GB,
      cleanup: true,
      storageSettings: true,
    } as unknown as RoomAdvice;
    advise.mockResolvedValue(advice);
    const button = async () => {
      await showRoomToast("m", "DISK-DOLU", "id");
      return toastError.mock.calls.at(-1)?.[1].action as { label: string; onClick(): void };
    };
    // Only seen, twice: still the cleanup.
    expect((await button()).label).toBe("disk.makeSpace");
    const offered = await button();
    expect(offered.label).toBe("disk.makeSpace");
    offered.onClick();
    expect((await button()).label).toBe("disk.room.storageSettings");
  });

  it("has no second line when the shortfall is unknown", () => {
    const shown = roomToast({ kind: "freeUp", cleanup: false, storageSettings: true });
    expect(shown).toEqual({ action: "storageSettings", line: undefined });
  });
});
