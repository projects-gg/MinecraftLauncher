// Settings' pages, in the order of the list. Apart from the page itself (which loads when it opens),
// so Ctrl+K can name a setting's page.
import {
  ArrowsClockwise,
  ChatsCircle,
  Coffee,
  DownloadSimple,
  GameController,
  Gear,
  HardDrives,
  Headset,
  Info,
  Lifebuoy,
  Mountains,
  PaintBrush,
  UserCircle,
  UsersThree,
} from "@phosphor-icons/react";
import type { TFunction } from "i18next";

export const sections = [
  { id: "general", icon: Gear },
  // "Grafik ve FPS": second, where players looking for FPS find it first (HOME1).
  { id: "graphics", icon: Mountains },
  { id: "appearance", icon: PaintBrush },
  { id: "game", icon: GameController },
  { id: "java", icon: Coffee },
  { id: "accounts", icon: UserCircle },
  // Only while the friends feature is on.
  { id: "friends", icon: UsersThree },
  // "Sesli sohbet" (VOICE): only while voice chat is offered (the room panel's gear leads here).
  { id: "voice", icon: Headset },
  { id: "downloads", icon: DownloadSimple },
  { id: "updates", icon: ArrowsClockwise },
  { id: "discord", icon: ChatsCircle },
  { id: "data", icon: HardDrives },
  // "Sorun yardımcısı" (HELP1): at the end, where help sits in most apps, before Hakkında.
  { id: "help", icon: Lifebuoy },
  { id: "about", icon: Info },
] as const;

export type SectionId = (typeof sections)[number]["id"];

/**
 * A section's name: "Grafik ve FPS" and "Sorun yardımcısı" keep their words in their own modules
 * (locales/tr-fps.ts, tr-help.ts).
 */
export function sectionTitle(t: TFunction, id: SectionId): string {
  if (id === "graphics") return t("fps.title");
  if (id === "help") return t("help.title");
  if (id === "voice") return t("voice.settings.title");
  return t(`settings.sections.${id}`);
}
