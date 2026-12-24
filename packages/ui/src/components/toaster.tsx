import { Toaster as Sonner } from "sonner";

/**
 * Toasts are for transient confirmations only; errors that need action stay inline. They sit on
 * the page's grid (SMALL10b): their right edge on the page gutter's (`--spacing-page`, where the
 * news column, the cards and the panels end) and as wide as the news column (`--spacing-news`), so
 * on Home a toast lies exactly over the column's foot instead of overhanging it.
 *
 * Their buttons are secondary (`toast-action`, SMALL12): a toast rests right above OYNA, the one
 * gold thing. A button sits beside the sentence while the sentence keeps about 21 characters a
 * line, else on a row of its own at the right ("Discord ile giriş yap" fits a 280 px toast).
 *
 * Every card in the corner is one of these toasts (the Discord keys card, rings, calls, invites),
 * so this list is the corner's one stack (TOAST-STACK): always laid out, 10 px apart, the newest at
 * the foot over the command bar and older ones lifted above it (a transform, so nothing reflows).
 * Sonner's folded stack shrinks the toasts behind the front one to its height and hides only its
 * own styled toasts' contents: ours are unstyled, so a waiting card's rows and buttons spilled out
 * under a short notice in front of it (BATCH-206).
 */
export function Toaster() {
  return (
    <Sonner
      position="bottom-right"
      // The gutter where the app defines one (the launcher's pages), else 20 px (Studio).
      offset={{ bottom: 88, right: "var(--spacing-page, 20px)" }}
      gap={10}
      expand
      toastOptions={{
        unstyled: true,
        classNames: {
          // Not `glass-strong`: see `toast-surface` in styles.css.
          // Wraps: a button that would squeeze the sentence under its basis (10.5rem, about 21
          // characters a line) takes a row of its own (`toast-action` keeps it at the right). A
          // toast reached from the keyboard shows its ring: styles.css, beside Sonner's rules.
          toast:
            "toast-surface flex w-news flex-wrap items-start gap-x-3 gap-y-2 rounded-[var(--radius-panel)] p-3 text-[13px] text-bone-100",
          content: "min-w-0 flex-[1_1_10.5rem]",
          // `text-balance` (design.md §3, as headings): a toast's two or three short lines come out
          // even, never one word alone on the last.
          title: "font-semibold text-balance text-bone-50",
          description: "mt-0.5 text-ash-300",
          // `toast-action` takes pointer events: a modal sheet turns them off outside itself, the
          // toasts included; their buttons must still work (the sheet ignores those clicks). The
          // `cancel` slot is the same quiet button (AFK+ notices use it for "Aç").
          actionButton: "toast-action",
          cancelButton: "toast-action",
          // The state is the icon's colour; the sentence stays legible bone (a whole line of green
          // or red text shouts).
          error: "[&_[data-icon]]:text-flare-400",
          success: "[&_[data-icon]]:text-jade-400",
          // Something that could not be done now (BETA-GATE: "couldn't check"), as inline warnings mark it.
          warning: "[&_[data-icon]]:text-caution-300",
        },
      }}
    />
  );
}

export { toast } from "sonner";
