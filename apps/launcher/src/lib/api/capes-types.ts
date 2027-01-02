// Crew capes and Premium Club's sale (CREW-CAPE): the crew page's "Ekip Pelerini". The service's README
// ("Crew capes", "Premium Club") is the contract; pl-social reads it (capes.rs), the app's commands put
// the crew's colour and emblem on (commands/capes.rs). Pictures here are data URLs of finished 64x32
// cape textures.

/**
 * What a crew changed on a design (the cape editor; `pl_cape::Custom`). A colour is a crew colour's
 * key or six hex digits; what is left out follows the design or the crew.
 */
export interface CapeCustom {
  /** The cloth. */
  color?: string;
  /** The design's light parts. */
  second?: string;
  /** The trim and the border. */
  trim?: string;
  border?: string;
  /** The cut of the hem, and the cloth below it. */
  hem?: string;
  hemColor?: string;
  emblem?: string;
  emblemColor?: string;
  /** Where the emblem goes; `none`: nowhere. */
  spot?: string;
}

/** What a crew wears: a design of Studio's list, maybe changed, or the crew's own. */
export type CapeChoice = { kind: "design"; id: number; custom?: CapeCustom } | { kind: "own" };

/** The crew's colour and emblem: designs are shown in them. */
export interface CapeLook {
  color: string;
  emblem: string;
}

/** The design the crew sent last, while it waits or after it was refused. */
export interface SentCape {
  state: "waiting" | "refused";
  picture: string;
  /** Refused: why, in the staff's words. */
  reason: string | null;
}

export interface CrewCape {
  cape: CapeChoice | null;
  /** What the crew wears; null without a cape. */
  picture: string | null;
  /** The design's name; null for the crew's own. */
  name: string | null;
  /** The player chooses it (the leader, a moderator). */
  may: boolean;
  /** The leader or a moderator is in Premium Club. */
  entitled: boolean;
  /** The player wears it. */
  worn: boolean;
  /** The player's linked game account. */
  gameName: string | null;
  /** Crews may send a design of their own. */
  custom: boolean;
  /** The crew's own approved design. */
  own: string | null;
  sent: SentCape | null;
}

/** A design the crew may pick, in its colours. */
export interface CapeDesign {
  id: number;
  name: string;
  picture: string;
  /** The crew may change it (the cape editor). */
  editable: boolean;
  /** It has light parts for a second colour, and a trim. */
  twoTone: boolean;
  /** What its cloth and its light part look like in the crew's colour (CSS). */
  cloth: string;
  light: string;
  trimmed: boolean;
  /** Where its emblem goes: `none`, `top`, `center` or `low`. */
  spot: string;
}

/** Premium Club for this player. */
export interface PremiumClub {
  member: boolean;
  /** In kurus; null while it is not on sale. */
  priceKurus: number | null;
  /** The account has the Discord account the membership goes to. */
  discord: boolean;
  /** A payment page is open. */
  paying: boolean;
}

export interface CapesApi {
  crew(teamId: string, look: CapeLook): Promise<CrewCape>;
  designs(look: CapeLook): Promise<CapeDesign[]>;
  /** A design with each of these changes; null where it cannot be drawn. */
  draw(design: number, look: CapeLook, customs: CapeCustom[]): Promise<Array<string | null>>;
  /** null takes the cape off for everyone. */
  choose(teamId: string, look: CapeLook, cape: CapeChoice | null): Promise<CrewCape>;
  wear(teamId: string, look: CapeLook, on: boolean): Promise<CrewCape>;
  /** A picture file as the cape it makes; nothing is sent. */
  read(file: Blob): Promise<string>;
  /** Sends what `read` made to the staff. */
  send(teamId: string, look: CapeLook, picture: string): Promise<CrewCape>;
  /** Takes back the design sent last, else the approved one. */
  drop(teamId: string, look: CapeLook): Promise<CrewCape>;
  club(): Promise<PremiumClub>;
  /** Opens the payment page in the browser. */
  buyClub(): Promise<void>;
}
