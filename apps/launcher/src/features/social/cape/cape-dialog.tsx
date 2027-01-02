// The cape picker (CREW-CAPE): the player's own figure from behind, wearing what is pointed at in the
// list, in the crew's colours as the game draws it. "Özelleştirme" changes a design that takes other
// colours (cape-editor.tsx). "Kendi Görseliniz" (Studio's switch) turns a PNG
// into a cape on this computer, shows it on the figure and sends it to the staff; once approved it is
// one of the choices.
import {
  ArrowCounterClockwise,
  DiceFive,
  Hourglass,
  ImageSquare,
  Info,
  Prohibit,
} from "@phosphor-icons/react";
import {
  Button,
  cn,
  Dialog,
  MORE_BELOW_MASK,
  PixelBrackets,
  Segmented,
  Skeleton,
  toast,
  useMoreBelow,
} from "@pl/ui";
import { useQuery } from "@tanstack/react-query";
import { RadioGroup } from "radix-ui";
import { lazy, Suspense, useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { capeFront } from "@/features/skins/skin-art";
import type { SkinTurn } from "@/features/skins/skin-viewer";
import {
  type CapeChoice,
  type CapeCustom,
  type CapeLook,
  type CrewCape,
  capesApi,
} from "@/lib/api/capes-api";
import type { SocialTeam } from "@/lib/api/social-types";
import { attempt } from "../actions";
import { CapeEditor, useDrawn } from "./cape-editor";
import {
  choiceOf,
  choiceValue,
  MAX_FILE_BYTES,
  NO_CAPE,
  OWN_CAPE,
  sameChoice,
  shuffled,
} from "./model";
import { useOwnSkin } from "./own-skin";

const SkinViewer3D = lazy(() => import("@/features/skins/skin-viewer"));

type Page = "designs" | "edit" | "own";

interface PickerProps {
  team: SocialTeam;
  look: CapeLook;
  cape: CrewCape;
  onCape: (cape: CrewCape) => void;
}

export function CapeDialog({
  open,
  onOpenChange,
  ...picker
}: PickerProps & { open: boolean; onOpenChange: (open: boolean) => void }) {
  const { t } = useTranslation();
  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={t("crewCape.title")}
      closeLabel={t("common.close")}
      width={820}
    >
      <Picker {...picker} onDone={() => onOpenChange(false)} />
    </Dialog>
  );
}

function Picker({ team, look, cape, onCape, onDone }: PickerProps & { onDone: () => void }) {
  const { t } = useTranslation();
  const worn = cape.cape?.kind === "design" ? cape.cape : null;
  const [page, setPage] = useState<Page>(worn?.custom ? "edit" : "designs");
  const [value, setValue] = useState(() => choiceValue(cape.cape));
  /** What the editor shows: a design and the crew's changes on it. */
  const [edited, setEdited] = useState<number | null>(worn?.id ?? null);
  const [custom, setCustom] = useState<CapeCustom>(worn?.custom ?? {});
  /** A file the player picked, as the cape it makes; not sent yet. */
  const [draft, setDraft] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [moreBelow, list] = useMoreBelow();
  const { data: designs, isError } = useQuery({
    queryKey: ["crew-cape-designs", look],
    queryFn: () => capesApi.designs(look),
    staleTime: 5 * 60_000,
    retry: 1,
    refetchOnWindowFocus: false,
  });

  const editable = useMemo(() => (designs ?? []).filter((design) => design.editable), [designs]);
  const base = editable.find((design) => design.id === edited) ?? editable[0];
  const editing = page === "edit" && base !== undefined;
  const drawn = useDrawn(editing ? base : undefined, look, custom);

  const shown = useMemo(() => {
    if (page === "own") return draft ?? cape.sent?.picture ?? cape.own;
    if (page === "edit") return drawn?.cape ?? cape.picture;
    if (value === NO_CAPE) return null;
    if (value === OWN_CAPE) return cape.own;
    // A design the crew wears and Studio has switched off since is not in the list.
    return (
      designs?.find((design) => choiceValue({ kind: "design", id: design.id }) === value)
        ?.picture ?? cape.picture
    );
  }, [page, draft, value, designs, cape, drawn]);

  const turnTo = (next: Page) => {
    // The editor goes on with the design picked in the list.
    const picked = choiceOf(value);
    if (next === "edit" && picked?.kind === "design") setEdited(picked.id);
    setPage(next);
  };
  const choice: CapeChoice | null = editing
    ? { kind: "design", id: base.id, ...(Object.keys(custom).length > 0 ? { custom } : {}) }
    : choiceOf(value);

  const run = async (work: () => Promise<CrewCape>): Promise<boolean> => {
    setBusy(true);
    const next = await attempt(work);
    setBusy(false);
    if (next) onCape(next);
    return next !== undefined;
  };
  const same = sameChoice(choice, cape.cape);
  const apply = async () => {
    if (!(await run(() => capesApi.choose(team.id, look, choice)))) return;
    toast.success(choice ? t("crewCape.applied") : t("crewCape.removed"));
    onDone();
  };

  return (
    // The figure and the lists beside it (less the tabs and the buttons) grow with the window.
    <div className="flex flex-col gap-5 pb-1 [--list:calc(var(--pane)-90px)] [--pane:clamp(340px,calc(100vh-290px),500px)] sm:flex-row">
      <Figure cape={shown} view={page === "edit" ? "edit" : shown} />
      <div className="flex min-w-0 flex-1 flex-col">
        {cape.custom || editable.length > 0 || page === "edit" ? (
          <Segmented<Page>
            className="mb-4 self-start"
            value={page}
            onValueChange={turnTo}
            label={t("crewCape.pages")}
            options={[
              { value: "designs", label: t("crewCape.designs") },
              { value: "edit", label: t("crewCape.editor.title") },
              ...(cape.custom ? [{ value: "own" as const, label: t("crewCape.own.title") }] : []),
            ]}
          />
        ) : null}
        {page === "own" ? (
          <OwnDesign
            cape={cape}
            draft={draft}
            onDraft={setDraft}
            busy={busy}
            run={run}
            team={team}
            look={look}
          />
        ) : (
          <>
            {editing ? (
              <CapeEditor
                designs={editable}
                design={base}
                onDesign={setEdited}
                custom={custom}
                onCustom={setCustom}
                look={look}
                drawn={drawn}
              />
            ) : designs ? (
              <RadioGroup.Root
                value={value}
                onValueChange={setValue}
                disabled={busy}
                aria-label={t("crewCape.designs")}
                ref={list}
                className={cn(
                  "-m-1 grid max-h-(--list) grid-cols-[repeat(auto-fill,minmax(82px,1fr))] gap-2.5 overflow-y-auto p-1",
                  moreBelow && MORE_BELOW_MASK,
                )}
              >
                <Tile value={NO_CAPE} label={t("crewCape.none")} selected={value === NO_CAPE} />
                {cape.own ? (
                  <Tile
                    value={OWN_CAPE}
                    label={t("crewCape.own.name")}
                    picture={cape.own}
                    selected={value === OWN_CAPE}
                  />
                ) : null}
                {designs.map((design) => {
                  const own = choiceValue({ kind: "design", id: design.id });
                  return (
                    <Tile
                      key={design.id}
                      value={own}
                      label={design.name}
                      picture={design.picture}
                      selected={value === own}
                    />
                  );
                })}
              </RadioGroup.Root>
            ) : isError ? (
              <p className="text-[13px] leading-snug text-ash-300">{t("crewCape.unread")}</p>
            ) : (
              <div aria-hidden className="grid grid-cols-5 gap-2.5">
                {SKELETONS.map((key) => (
                  <Skeleton key={key} className="h-[124px]" />
                ))}
              </div>
            )}
            <div className="mt-auto flex items-center gap-2 pt-4">
              {editing ? (
                <>
                  <Button
                    size="sm"
                    variant="ghost"
                    className="-ml-3"
                    icon={<DiceFive size={15} />}
                    onClick={() => setCustom(shuffled(base))}
                  >
                    {t("teams.look.shuffle")}
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    icon={<ArrowCounterClockwise size={15} />}
                    disabled={Object.keys(custom).length === 0}
                    onClick={() => setCustom({})}
                  >
                    {t("crewCape.editor.reset")}
                  </Button>
                </>
              ) : null}
              {same && choice ? (
                <p className="ml-auto flex h-8 items-center text-[13px] text-ash-300">
                  {t("crewCape.inUse")}
                </p>
              ) : (
                <Button
                  size="sm"
                  variant={choice || same ? "primary" : "secondary"}
                  className="ml-auto"
                  disabled={busy || same}
                  onClick={() => void apply()}
                >
                  {choice || same ? t("crewCape.apply") : t("crewCape.remove")}
                </Button>
              )}
            </div>
          </>
        )}
      </div>
    </div>
  );
}

const SKELETONS = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j"];

function Tile({
  value,
  label,
  picture,
  selected,
}: {
  value: string;
  label: string;
  picture?: string;
  selected: boolean;
}) {
  return (
    <RadioGroup.Item
      value={value}
      className={cn(
        "relative flex cursor-pointer flex-col items-center gap-2 rounded-[var(--radius-panel)] px-1.5 pt-2.5 pb-2 transition-colors",
        "focus-visible:ring-2 focus-visible:ring-gold-300 focus-visible:outline-none disabled:cursor-default",
        selected
          ? "bg-gold-500/12 ring-1 ring-gold-400/50"
          : "bg-obsidian-950/35 ring-1 ring-white/7 hover:bg-white/5 hover:ring-white/15",
      )}
    >
      {selected ? <PixelBrackets size={8} /> : null}
      <span
        aria-hidden
        className="flex h-[80px] w-[50px] items-center justify-center rounded-[3px] bg-obsidian-950/70"
        style={picture ? capeFront(picture) : undefined}
      >
        {picture ? null : <Prohibit size={22} className="text-ash-400" />}
      </span>
      <span
        className={cn(
          "line-clamp-2 w-full text-center text-[12px] leading-[16px] font-medium break-words",
          selected ? "text-gold-200" : "text-bone-100",
        )}
      >
        {label}
      </span>
    </RadioGroup.Item>
  );
}

/**
 * The player's figure from behind in `cape`; without 3D, the cape itself. It turns its back again with
 * each `view`: in the editor it stays as the player turned it.
 */
function Figure({ cape, view }: { cape: string | null; view: string | null }) {
  const { t } = useTranslation();
  const skin = useOwnSkin();
  const [flat, setFlat] = useState(false);
  const [turn, setTurn] = useState<SkinTurn | null>(null);
  useEffect(() => {
    void view;
    setTurn({ side: "back", key: Date.now() });
  }, [view]);
  return (
    <div
      role="img"
      aria-label={t("crewCape.figure")}
      className="relative h-[300px] w-full shrink-0 overflow-hidden rounded-[var(--radius-panel)] bg-obsidian-950/45 ring-1 ring-white/6 sm:h-(--pane) sm:w-[236px]"
    >
      <div
        aria-hidden
        className="pointer-events-none absolute inset-x-8 bottom-7 h-12 rounded-[50%] bg-[radial-gradient(closest-side,color-mix(in_oklab,var(--color-bone-100)_12%,transparent),transparent)]"
      />
      {flat ? (
        cape ? (
          <span
            className="absolute inset-0 m-auto aspect-[10/16] h-[240px] rounded-[4px]"
            style={capeFront(cape)}
          />
        ) : null
      ) : (
        <Suspense fallback={null}>
          <SkinViewer3D
            className="absolute inset-0"
            skin={skin.picture}
            variant={skin.variant}
            cape={cape}
            turn={turn}
            onUnsupported={() => setFlat(true)}
          />
        </Suspense>
      )}
    </div>
  );
}

/** "Kendi Görseliniz": a PNG as the crew's cape, once the staff approves it. */
function OwnDesign({
  team,
  look,
  cape,
  draft,
  onDraft,
  busy,
  run,
}: {
  team: SocialTeam;
  look: CapeLook;
  cape: CrewCape;
  draft: string | null;
  onDraft: (picture: string | null) => void;
  busy: boolean;
  run: (work: () => Promise<CrewCape>) => Promise<boolean>;
}) {
  const { t } = useTranslation();
  const input = useRef<HTMLInputElement>(null);
  // Taking the approved design away asks once: using it again needs another approval.
  const [asking, setAsking] = useState(false);
  const read = async (file: File | undefined) => {
    if (!file) return;
    if (file.size > MAX_FILE_BYTES) {
      toast.error(t("crewCape.own.tooLarge"));
      return;
    }
    const picture = await attempt(() => capesApi.read(file));
    if (picture) onDraft(picture);
  };
  const send = async () => {
    if (!draft) return;
    if (!(await run(() => capesApi.send(team.id, look, draft)))) return;
    onDraft(null);
    toast.success(t("crewCape.own.sentDone"));
  };
  const drop = () => {
    setAsking(false);
    void run(() => capesApi.drop(team.id, look));
  };
  const waiting = !draft && cape.sent?.state === "waiting";
  const refused = !draft && cape.sent?.state === "refused" ? cape.sent : null;
  const pick = () => input.current?.click();
  const Icon = waiting ? Hourglass : refused || asking ? Info : ImageSquare;
  const lines: string[] = asking
    ? [t("crewCape.own.removeAsk")]
    : waiting
      ? [t("crewCape.own.waiting"), t("crewCape.own.review")]
      : draft
        ? [t("crewCape.own.review")]
        : refused
          ? [
              refused.reason
                ? t("crewCape.own.refusedWhy", { reason: refused.reason })
                : t("crewCape.own.refused"),
              t("crewCape.own.help"),
            ]
          : cape.own
            ? [t("crewCape.own.approved"), t("crewCape.own.help")]
            : [t("crewCape.own.help"), t("crewCape.own.review")];
  return (
    <div className="flex flex-1 flex-col items-center justify-center gap-4 rounded-[var(--radius-panel)] bg-obsidian-950/35 px-6 py-8 text-center ring-1 ring-white/7">
      <Icon aria-hidden size={30} className="text-ash-400" />
      <div className="max-w-[44ch] space-y-1.5 text-[13.5px] leading-normal text-ash-300">
        {lines.map((line, index) => (
          <p key={line} className={index === 0 ? "text-bone-100" : undefined}>
            {line}
          </p>
        ))}
      </div>
      <input
        ref={input}
        type="file"
        accept="image/png"
        className="sr-only"
        tabIndex={-1}
        aria-hidden
        onChange={(event) => {
          void read(event.target.files?.[0]);
          // The same file again counts as a pick.
          event.target.value = "";
        }}
      />
      <div className="flex flex-wrap justify-center gap-2">
        {asking ? (
          <>
            <Button size="sm" variant="ghost" onClick={() => setAsking(false)}>
              {t("social.actions.cancel")}
            </Button>
            <Button size="sm" variant="danger" disabled={busy} onClick={drop}>
              {t("crewCape.own.remove")}
            </Button>
          </>
        ) : waiting ? (
          <Button size="sm" variant="secondary" disabled={busy} onClick={drop}>
            {t("crewCape.own.takeBack")}
          </Button>
        ) : draft ? (
          <>
            <Button size="sm" variant="ghost" disabled={busy} onClick={pick}>
              {t("crewCape.own.another")}
            </Button>
            <Button size="sm" variant="primary" disabled={busy} onClick={() => void send()}>
              {t("crewCape.own.send")}
            </Button>
          </>
        ) : (
          <>
            {cape.own ? (
              <Button size="sm" variant="ghost" disabled={busy} onClick={() => setAsking(true)}>
                {t("crewCape.own.remove")}
              </Button>
            ) : null}
            <Button size="sm" variant="secondary" disabled={busy} onClick={pick}>
              {cape.own || refused ? t("crewCape.own.another") : t("crewCape.own.choose")}
            </Button>
          </>
        )}
      </div>
    </div>
  );
}
