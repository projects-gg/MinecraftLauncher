import { Switch } from "@pl/ui";
import { useQuery } from "@tanstack/react-query";
import { useTranslation } from "react-i18next";
import { usePlayInstance } from "@/features/settings/graphics-section";
import { Row, SwapLine } from "@/features/settings/row";
import { api, type InstanceSummary } from "@/lib/api";
import { usePrefs } from "@/stores/prefs";
import { fastPackStateQuery } from "./api";
import { fastPackLine, fastPackRow, packMemoryRow } from "./line";

/** Before the instance list is read. */
const NO_INSTANCES: InstanceSummary[] = [];

/**
 * Settings → Genel "Hızlı kaynak paketi yükleme" (FASTPACK, on by default): the official pack's
 * fast-pack mods (quick-pack) on the versions Studio lists them for, shown while the signed
 * config's `features.fastPacks` is on. Its one place: no mod list shows the mods. The line under
 * it says what it does; for the install Play opens (the command bar's rule) where it does
 * nothing, the reason takes the line's place and the switch is held off and dimmed (the stored
 * preference stays for the installs where it works). The view is the command bar's, read from
 * the cache, and only asked once the install list is read: before that it would answer for no
 * install and show a wrong first frame. Under it, "Sunucuların Kaynak Paketleri Hatırlansın"
 * (PACK-MEMORY, on by default) works only through it: wherever it does nothing, the one under it is
 * held off and dimmed too, and its line changes in place to say why: that it works while the switch
 * above is on, or, where the install holds that one, its reason word for word (`SwapLine`: nothing
 * below moves; every line it swaps fits on one line, so the row keeps the others' height).
 */
const MEMORY_LINE = { help: 0, off: 1, held: 2 } as const;

export function FastPackRow() {
  const { t } = useTranslation();
  const on = usePrefs((s) => s.fastPacks);
  const remember = usePrefs((s) => s.packMemory);
  const set = usePrefs((s) => s.set);
  const { data: instances } = useQuery({
    queryKey: ["instances"],
    queryFn: () => api.instances(),
  });
  const { instance: play } = usePlayInstance(instances ?? NO_INSTANCES);
  const { data: view } = useQuery({
    ...fastPackStateQuery(play?.id ?? null),
    enabled: instances !== undefined,
  });
  if (!view?.shown) return null;
  const row = fastPackRow(on, fastPackLine(view), play?.mcVersion);
  const memory = packMemoryRow(row, remember);
  return (
    <>
      <Row title={t("fastPack.setting")} help={t(row.help, { version: row.version })}>
        <Switch
          checked={row.checked}
          onCheckedChange={(v) => set("fastPacks", v)}
          label={t("fastPack.setting")}
          hideLabel
          disabled={row.disabled}
        />
      </Row>
      <Row
        title={t("fastPack.remember")}
        help={
          <SwapLine
            lines={[
              t("fastPack.rememberHelp"),
              t("fastPack.rememberOff"),
              t(row.help, { version: row.version }),
            ]}
            active={MEMORY_LINE[memory.line]}
          />
        }
      >
        <Switch
          checked={memory.checked}
          onCheckedChange={(v) => set("packMemory", v)}
          label={t("fastPack.remember")}
          hideLabel
          disabled={memory.disabled}
        />
      </Row>
    </>
  );
}
