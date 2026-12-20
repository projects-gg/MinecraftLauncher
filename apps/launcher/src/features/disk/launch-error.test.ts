import { describe, expect, it } from "vitest";
import {
  CONNECTION_DROPPED,
  DISK_FULL,
  DROP_AGAIN_MS,
  droppedAgain,
  LOADER_UNAVAILABLE,
  launchErrorAction,
  launchErrorCode,
  NO_ACCOUNT,
  NO_INTERNET,
  outOfReachAgain,
  PATH_LETTERS,
  SERVICE_UNREACHABLE,
  VERSION_MISSING,
} from "./launch-error";

describe("launchErrorCode", () => {
  it("reads the code from the first line of the details", () => {
    expect(launchErrorCode(`${DISK_FULL}\nnot enough room: 1288490189 bytes needed`)).toBe(
      DISK_FULL,
    );
    expect(launchErrorCode("SURUM-YOK\nMinecraft version 1.99 was not found")).toBe("SURUM-YOK");
    expect(launchErrorCode("SUREC\n")).toBe("SUREC");
    expect(launchErrorCode("AG-YOK")).toBe("AG-YOK");
    // Microsoft's own reason follows the first part as it is.
    expect(launchErrorCode("MSA-invalid_grant\nAADSTS70000: token expired")).toBe(
      "MSA-invalid_grant",
    );
  });

  it("finds no code in other details", () => {
    expect(launchErrorCode("")).toBe("");
    expect(launchErrorCode("I/O error at /data/a.part: (os error 112)")).toBe("");
    expect(launchErrorCode("launch cancelled")).toBe("");
    expect(launchErrorCode("\nDISK-DOLU")).toBe("");
  });
});

describe("launchErrorAction", () => {
  it("offers room for a full disk and the details for the rest", () => {
    expect(launchErrorAction(DISK_FULL)).toBe("makeSpace");
    for (const code of ["DISK", "SUREC", "BULUNAMADI", "OYUN", "PAKET", ""]) {
      expect(launchErrorAction(code)).toBe("copyDetails");
    }
  });

  it("offers a new sign-in for an expired session and an account when there is none", () => {
    expect(launchErrorAction("MSA-invalid_grant")).toBe("signIn");
    expect(launchErrorAction("MSA-NOREFRESH")).toBe("signIn");
    expect(launchErrorAction("KC-YOK")).toBe("signIn");
    expect(launchErrorAction(NO_ACCOUNT)).toBe("addAccount");
  });

  it("offers to move a data folder Java cannot read (CRASH-DIAG)", () => {
    expect(launchErrorCode(`${PATH_LETTERS}\nthe data folder's path has letters`)).toBe(
      PATH_LETTERS,
    );
    expect(launchErrorAction(PATH_LETTERS)).toBe("moveData");
  });

  it("goes on with the same launch after a connection that dropped (NET-HEAL)", () => {
    expect(launchErrorCode(`${CONNECTION_DROPPED}\n3 of 40 downloads failed`)).toBe(
      CONNECTION_DROPPED,
    );
    expect(launchErrorAction(CONNECTION_DROPPED)).toBe("continue");
    // No internet at all still gets the troubleshooter's way (its toast's own button).
    expect(launchErrorAction("AG-YOK")).toBe("copyDetails");
  });

  it("tries again when a server is out of reach while the internet works (NET-OFFLINE)", () => {
    expect(launchErrorCode(`${SERVICE_UNREACHABLE}\nversion manifest fetch failed`)).toBe(
      SERVICE_UNREACHABLE,
    );
    expect(launchErrorAction(SERVICE_UNREACHABLE)).toBe("retry");
  });

  it("says more when the same server is still out of reach soon after (NET-OFFLINE)", () => {
    const now = 5_000_000;
    const told = (code: string, ago: number) => ({ code, at: now - ago });
    expect(outOfReachAgain(SERVICE_UNREACHABLE, now, null)).toBe(false);
    expect(outOfReachAgain(SERVICE_UNREACHABLE, now, told(SERVICE_UNREACHABLE, 30_000))).toBe(true);
    expect(outOfReachAgain(NO_INTERNET, now, told(NO_INTERNET, 30_000))).toBe(true);
    // Another trouble, or the same one long ago, starts over.
    expect(outOfReachAgain(NO_INTERNET, now, told(SERVICE_UNREACHABLE, 30_000))).toBe(false);
    expect(
      outOfReachAgain(SERVICE_UNREACHABLE, now, told(SERVICE_UNREACHABLE, DROP_AGAIN_MS)),
    ).toBe(false);
    expect(outOfReachAgain(CONNECTION_DROPPED, now, told(CONNECTION_DROPPED, 30_000))).toBe(false);
  });

  it("offers the troubleshooter when the connection drops again soon (NET-HEAL)", () => {
    const now = 5_000_000;
    expect(droppedAgain(now, null)).toBe(false);
    expect(droppedAgain(now, now - 60_000)).toBe(true);
    expect(droppedAgain(now, now - DROP_AGAIN_MS)).toBe(false);
    // A clock that went back is not "soon".
    expect(droppedAgain(now, now + 5)).toBe(false);
  });

  it("offers another version for one that is not to be had (VER-MISS)", () => {
    expect(VERSION_MISSING).toBe("SURUM-YOK");
    expect(launchErrorAction(VERSION_MISSING)).toBe("pickVersion");
    expect(launchErrorAction(LOADER_UNAVAILABLE)).toBe("pickVersion");
  });
});
