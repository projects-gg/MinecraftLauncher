// The app's side of `capesApi` (CREW-CAPE): commands/capes.rs. A failed command rejects with a
// `SocialCommandError` (`message` in the player's language).
import {
  type CmdError,
  commands,
  type CrewCapePage as WireCape,
  type CapeName as WireName,
} from "@/bindings";
import { currentLanguage } from "@/lib/i18n";
import type { CapeChoice, CapesApi, CrewCape } from "./capes-types";
import { SocialCommandError } from "./social-tauri";

type Res<T> = { status: "ok"; data: T } | { status: "error"; error: CmdError };

async function ok<T>(promise: Promise<Res<T>>): Promise<T> {
  const result = await promise;
  if (result.status === "error") throw new SocialCommandError(result.error);
  return result.data;
}

const PNG = "data:image/png;base64,";

const named = (name: WireName) => (currentLanguage() === "tr" ? name.tr : name.en);

/** The crew's choice; what it left to the design is left out. */
function choiceOf(wire: WireCape["cape"]): CapeChoice | null {
  if (wire?.kind !== "design" || !wire.custom) return wire as CapeChoice | null;
  const set = Object.entries(wire.custom).filter(([, value]) => value != null);
  return { kind: "design", id: wire.id, custom: Object.fromEntries(set) };
}

function capeOf(wire: WireCape): CrewCape {
  const { sent } = wire;
  return {
    cape: choiceOf(wire.cape),
    picture: wire.picture === null ? null : PNG + wire.picture,
    name: wire.name ? named(wire.name) : null,
    may: wire.may,
    entitled: wire.entitled,
    worn: wire.worn,
    gameName: wire.gameName,
    custom: wire.custom,
    own: wire.own === null ? null : PNG + wire.own,
    sent: sent
      ? {
          state: sent.state === "refused" ? "refused" : "waiting",
          picture: PNG + sent.png,
          reason: sent.reason ?? null,
        }
      : null,
  };
}

/** A file's bytes as base64, for a command. */
function base64(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result).split(",")[1] ?? "");
    reader.onerror = () => reject(reader.error ?? new Error("the file could not be read"));
    reader.readAsDataURL(file);
  });
}

export const tauriCapes: CapesApi = {
  crew: async (teamId, look) => capeOf(await ok(commands.crewCape(teamId, look))),
  designs: async (look) =>
    (await ok(commands.crewCapeDesigns(look))).map((design) => ({
      id: design.id,
      name: named(design.name),
      picture: PNG + design.picture,
      editable: design.editable,
      twoTone: design.twoTone,
      cloth: design.cloth,
      light: design.light,
      trimmed: design.trimmed,
      spot: design.spot,
    })),
  draw: async (design, look, customs) =>
    (await ok(commands.crewCapeDraw(design, look, customs))).map((art) =>
      art === null ? null : PNG + art,
    ),
  choose: async (teamId, look, cape) =>
    capeOf(await ok(commands.crewCapeChoose(teamId, look, cape))),
  wear: async (teamId, look, on) => capeOf(await ok(commands.crewCapeWear(teamId, look, on))),
  read: async (file) => PNG + (await ok(commands.crewCapeRead(await base64(file)))),
  send: async (teamId, look, picture) =>
    capeOf(await ok(commands.crewCapeSend(teamId, look, picture.slice(PNG.length)))),
  drop: async (teamId, look) => capeOf(await ok(commands.crewCapeDrop(teamId, look))),
  async club() {
    const club = await ok(commands.premiumClub());
    return {
      member: club.member ?? false,
      priceKurus: club.sale?.priceKurus ?? null,
      discord: club.discord ?? false,
      paying: Boolean(club.order),
    };
  },
  buyClub: async () => {
    await ok(commands.premiumClubBuy());
  },
};
