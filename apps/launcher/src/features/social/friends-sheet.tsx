// The friends panel: a sheet from the right, like the account center. The header carries the
// player's own card and status; pages (list, add, settings) slide in from the side they belong
// to. Signed out it is the opt-in screen; while a saved session is checked, skeletons. With several
// crews (TEAM4) the crew page is "Ekipler" and its bell is the crew's on screen. With chat (CHAT1)
// the list has "Arkadaşlar" and "Mesajlar" (a fresh opening shows the one the player last picked,
// CREW-UI), and a conversation fills the chat page, a friend's or a crew's ("Sohbete Git" on the
// crew page): its messages scroll, the composer stays at the bottom.
import { CaretLeft, GearSix, UserPlus, UsersThree, X } from "@phosphor-icons/react";
import {
  cn,
  EntranceGate,
  focusPanel,
  GatedMotion,
  IconButton,
  ReducedMotionConfig,
  Skeleton,
  scrimMotion,
  sheetMotion,
  sheetOutside,
  useInteractionMotion,
} from "@pl/ui";
import { AnimatePresence, motion } from "motion/react";
import { Dialog } from "radix-ui";
import { useEffect, useRef } from "react";
import { useTranslation } from "react-i18next";
import { AddPage } from "./add-page";
import { ChatHeader, ChatPage } from "./chat/chat-page";
import { crewOf } from "./chat/conversations";
import { CrewChatHeader, CrewChatPage, useChatCrew } from "./chat/crew-chat";
import { ConsentPage } from "./consent-page";
import { CrewNotifyButton } from "./crew-notify";
import { DiscoverPage } from "./discover/discover-page";
import { pressOnce } from "./held-key";
import { useIdentityUi } from "./identity-store";
import { ListTabs } from "./list-tabs";
import { crossfade, pageVariants, useSocialMotion } from "./motion";
import { NameStep } from "./name-step";
import { openPanelMenuFromKey, PanelContextMenu, PanelMenuButton } from "./panel-menu";
import { SocialSettings } from "./settings-page";
import { MeCard } from "./status-menu";
import { type SocialPage, useSocialUi } from "./store";
import { TeamPage, useShownCrewId } from "./team-page";

function HeaderSkeleton() {
  return (
    <div aria-hidden className="flex flex-1 items-center gap-3">
      <Skeleton className="size-10 rounded-[var(--radius-head)]" />
      <div className="space-y-1.5">
        <Skeleton className="h-4 w-28" />
        <Skeleton className="h-3 w-20" />
      </div>
    </div>
  );
}

function Header({ page }: { page: SocialPage | "consent" | "restoring" | "name" }) {
  const { t } = useTranslation();
  const me = useSocialUi((s) => s.view.me);
  const teams = useSocialUi((s) => s.view.teams);
  const several = useSocialUi((s) => s.view.crew.multi && s.view.crews.length > 1);
  const shownCrew = useShownCrewId();
  const chatCrew = useChatCrew();
  const goTo = useSocialUi((s) => s.goTo);
  const leaveTeam = useSocialUi((s) => s.leaveTeam);
  // CREW-DISCOVER: "Ekip bul" goes back to the crew page it opens from.
  const sub = page === "add" || page === "settings" || page === "team" || page === "discover";
  const chat = page === "chat";
  // The crew card says the crew's name in large: the header just says where this is.
  const subTitle =
    page === "add"
      ? t("social.add.title")
      : page === "discover"
        ? t("discover.title")
        : page === "team"
          ? several
            ? t("crews.title")
            : t("teams.title")
          : t("social.settings.title");
  return (
    <header className="flex h-[68px] shrink-0 items-center gap-2 border-b border-white/8 pr-3 pl-5">
      <div className="relative flex min-w-0 flex-1 items-center">
        <AnimatePresence mode="popLayout" initial={false}>
          <motion.div
            key={sub ? page : page === "list" ? "me" : page}
            className="flex min-w-0 flex-1 items-center gap-2"
            {...crossfade()}
          >
            {chat ? (
              chatCrew ? (
                <CrewChatHeader team={chatCrew} />
              ) : (
                <ChatHeader />
              )
            ) : sub ? (
              <>
                <IconButton
                  label={t("social.actions.back")}
                  icon={<CaretLeft size={18} weight="bold" />}
                  className="-ml-2"
                  onClick={() => {
                    if (page === "team") leaveTeam();
                    else goTo(page === "discover" ? "team" : "list");
                  }}
                />
                <Dialog.Title className="truncate font-display text-[20px] leading-tight font-semibold text-bone-50">
                  {subTitle}
                </Dialog.Title>
              </>
            ) : page === "list" && me ? (
              <>
                <Dialog.Title className="sr-only">{t("social.title")}</Dialog.Title>
                <MeCard me={me} />
              </>
            ) : page === "restoring" ? (
              <>
                <Dialog.Title className="sr-only">{t("social.title")}</Dialog.Title>
                <HeaderSkeleton />
              </>
            ) : (
              <Dialog.Title className="font-display text-[22px] leading-tight font-semibold text-bone-50">
                {t("social.title")}
              </Dialog.Title>
            )}
          </motion.div>
        </AnimatePresence>
      </div>
      {page === "team" && shownCrew ? <CrewNotifyButton crew={shownCrew} /> : null}
      {page === "list" && me ? (
        <>
          {teams ? (
            <IconButton
              label={several ? t("crews.title") : t("teams.title")}
              icon={<UsersThree size={19} />}
              onClick={() => goTo("team")}
            />
          ) : null}
          <IconButton
            label={t("social.actions.add")}
            icon={<UserPlus size={19} />}
            onClick={() => goTo("add")}
          />
          <IconButton
            label={t("social.actions.settings")}
            icon={<GearSix size={19} />}
            onClick={() => goTo("settings")}
          />
          <PanelMenuButton />
        </>
      ) : null}
      <Dialog.Close asChild>
        <IconButton label={t("common.close")} icon={<X size={18} />} />
      </Dialog.Close>
    </header>
  );
}

export function FriendsSheet() {
  const open = useSocialUi((s) => s.open);
  const close = useSocialUi((s) => s.closePanel);
  const page = useSocialUi((s) => s.page);
  const direction = useSocialUi((s) => s.direction);
  const returnFocus = useSocialUi((s) => s.returnFocus);
  const view = useSocialUi((s) => s.view);
  const animate = useInteractionMotion();
  const { reduce } = useSocialMotion();
  const scroller = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);
  // Where the friend list was scrolled to: "Geri" from a page it opened (a friend's chat) comes
  // back there instead of the top. Read while the list is the page; a new opening starts on top.
  const listTop = useRef(0);
  const shownNow = useRef<string>("list");
  const variants = pageVariants(reduce);

  const chatConv = useSocialUi((s) => s.chatConv);
  // A crew's chat needs its crew (one the player left goes back to the list).
  const chatCrew = chatConv ? crewOf(chatConv) : null;
  // SOC-ID: a new account's name step fills the panel right after its sign-in.
  const nameStep = useIdentityUi((s) => s.nameStep);
  const shown: SocialPage | "consent" | "restoring" | "name" =
    view.auth === "signedIn"
      ? nameStep && view.me
        ? "name"
        : view.me &&
            (page !== "team" || view.teams) &&
            (page !== "discover" || (view.teams && view.crew.discover === true)) &&
            (page !== "chat" ||
              (view.chat !== undefined &&
                chatConv !== null &&
                (chatCrew === null || view.crews.some((crew) => crew.id === chatCrew))))
          ? page
          : "list"
      : view.auth === "restoring"
        ? "restoring"
        : "consent";
  shownNow.current = shown;
  const scrollTarget = useRef(0);
  scrollTarget.current = shown === "list" && direction < 0 ? listTop.current : 0;
  useEffect(() => {
    if (!open) listTop.current = 0;
  }, [open]);
  // A conversation fills the panel: its own list scrolls, the composer stays at the bottom.
  const fill = shown === "chat";

  return (
    <Dialog.Root open={open && view.enabled} onOpenChange={(next) => !next && close()}>
      {/* Not `presenceAffectsLayout` (here and for the pages): with it every snapshot of the
          friends service drew every motion in the panel again, a long chat's rows too (CHAT-PROD). */}
      <AnimatePresence presenceAffectsLayout={false}>
        {open && view.enabled ? (
          <EntranceGate key="sheet">
            <Dialog.Portal forceMount>
              <Dialog.Overlay asChild forceMount>
                <GatedMotion.div
                  className="fixed inset-0 z-30 bg-obsidian-950/55"
                  {...scrimMotion(!animate)}
                />
              </Dialog.Overlay>
              <Dialog.Content
                asChild
                forceMount
                aria-describedby={undefined}
                onOpenAutoFocus={(event) => {
                  event.preventDefault();
                  focusPanel(event.currentTarget as HTMLElement);
                }}
                onCloseAutoFocus={(event) => {
                  if (returnFocus?.isConnected) {
                    event.preventDefault();
                    returnFocus.focus();
                  }
                }}
                // A press outside closes it; answering a toast does not.
                {...sheetOutside}
              >
                <GatedMotion.aside
                  tabIndex={-1}
                  className="glass-strong fixed top-0 right-0 bottom-0 z-40 flex w-[min(440px,94vw)] flex-col shadow-[-30px_0_80px_rgb(34_6_6/0.5)] outline-none"
                  onKeyDownCapture={pressOnce}
                  onKeyDown={(event) => openPanelMenuFromKey(event, shown === "list", body.current)}
                  {...sheetMotion(!animate)}
                >
                  <ReducedMotionConfig>
                    <PanelContextMenu enabled={shown === "list"} bodyRef={body}>
                      <Header page={shown} />
                      <div
                        ref={scroller}
                        data-social-scroller
                        onScroll={(event) => {
                          if (shownNow.current === "list") {
                            listTop.current = event.currentTarget.scrollTop;
                          }
                        }}
                        className={cn(
                          "relative min-h-0 flex-1 overflow-x-hidden overscroll-contain",
                          fill ? "overflow-y-hidden" : "overflow-y-auto",
                        )}
                      >
                        <AnimatePresence
                          mode="popLayout"
                          initial={false}
                          custom={direction}
                          presenceAffectsLayout={false}
                        >
                          <motion.div
                            key={shown}
                            custom={direction}
                            variants={variants}
                            initial="enter"
                            animate="center"
                            exit="exit"
                            // The leaving page's motion keeps its first props: both read the
                            // same target, set by this render.
                            onAnimationStart={() =>
                              scroller.current?.scrollTo({ top: scrollTarget.current })
                            }
                            className={cn("px-4 pt-3", fill ? "flex h-full flex-col pb-0" : "pb-8")}
                          >
                            {shown === "consent" ? (
                              <ConsentPage />
                            ) : shown === "name" ? (
                              <NameStep />
                            ) : shown === "restoring" ? (
                              <RestoringBody />
                            ) : shown === "add" ? (
                              <AddPage />
                            ) : shown === "team" ? (
                              <TeamPage />
                            ) : shown === "settings" ? (
                              <div className="px-1">
                                <SocialSettings />
                              </div>
                            ) : shown === "chat" ? (
                              chatCrew ? (
                                <CrewChatPage />
                              ) : (
                                <ChatPage />
                              )
                            ) : shown === "discover" ? (
                              <DiscoverPage />
                            ) : (
                              <ListTabs />
                            )}
                          </motion.div>
                        </AnimatePresence>
                      </div>
                    </PanelContextMenu>
                  </ReducedMotionConfig>
                </GatedMotion.aside>
              </Dialog.Content>
            </Dialog.Portal>
          </EntranceGate>
        ) : null}
      </AnimatePresence>
    </Dialog.Root>
  );
}

function RestoringBody() {
  return (
    <div aria-hidden className="space-y-1 pt-3">
      <Skeleton className="mx-2 mb-3 h-3.5 w-20" />
      {[0, 1, 2, 3].map((i) => (
        <div key={i} className="flex items-center gap-3 px-2 py-2" style={{ opacity: 1 - i * 0.2 }}>
          <Skeleton className="size-9 rounded-[var(--radius-head)]" />
          <div className="flex-1 space-y-1.5">
            <Skeleton className="h-3.5 w-28" />
            <Skeleton className="h-3 w-20" />
          </div>
        </div>
      ))}
    </div>
  );
}
