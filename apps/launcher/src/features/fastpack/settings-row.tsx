import { enter, leave, Switch } from "@pl/ui";
import { useQuery } from "@tanstack/react-query";
import { AnimatePresence, motion } from "motion/react";
import { useTranslation } from "react-i18next";
import { usePlayInstance } from "@/features/settings/graphics-section";
import { Row } from "@/features/settings/row";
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
 * (PACK-MEMORY, on by default) works only through it, so it shows only while this one is on and
 * works for that install: it stands a step in under this switch, comes and goes with it in place (a
 * fade, never a height animation, as the shader row in `graphics-section.tsx`), and its own
 * preference is kept meanwhile. Turned off or held, this row's line says all there is, once.
 */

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
    // One block: the switch, then while it works the one under it a step in (a switch's own fields,
    // design.md: "its fields show only while it is on, a step in"), its line from the step, and one
    // line after both. Each `Row` ends its own wrapper, so it draws no line of its own.
    <div className="border-b border-white/6 last:border-b-0">
      <div>
        <Row
          title={t("fastPack.setting")}
          help={t(row.help, { version: row.version })}
          setting="fast-packs"
        >
          <Switch
            checked={row.checked}
            onCheckedChange={(v) => set("fastPacks", v)}
            label={t("fastPack.setting")}
            hideLabel
            disabled={row.disabled}
          />
        </Row>
      </div>
      <AnimatePresence initial={false}>
        {memory.shown ? (
          <motion.div
            key="packMemory"
            className="ml-5 border-t border-white/6"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1, transition: enter(0.2) }}
            exit={{ opacity: 0, transition: leave(0.14) }}
          >
            <Row
              title={t("fastPack.remember")}
              help={t("fastPack.rememberHelp")}
              setting="pack-memory"
            >
              <Switch
                checked={memory.checked}
                onCheckedChange={(v) => set("packMemory", v)}
                label={t("fastPack.remember")}
                hideLabel
              />
            </Row>
          </motion.div>
        ) : null}
      </AnimatePresence>
    </div>
  );
}
