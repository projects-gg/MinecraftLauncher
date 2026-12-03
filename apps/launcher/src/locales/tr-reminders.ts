// Event reminders and the marker on news the player has not seen yet. Short, titles in Title Case.
export const trReminders = {
  /** The bell on the event card and in the other events list (pressed while a reminder is set). */
  bell: "Hatırlatılsın",
  /** Shown once, the first time the player sets a reminder. */
  explained: "Başlamadan 5 dakika önce haber vereceğiz.",
  /** System notification text; its title is the event's name. */
  startsIn: "{{count}} dakika sonra başlıyor.",
  /** Toast while the launcher is in front. */
  startsInToast: "{{title}} {{count}} dakika sonra başlıyor",
  /** A reminder missed while the launcher was closed or the computer slept: the event still runs. */
  running: "Şu an sürüyor.",
  runningToast: "{{title}} sürüyor",
  /** Opens the event's article or link. */
  show: "Gösterin",
  /** After a news link's text, for screen readers. */
  newsNew: "yeni",
  /** The rail's news link while new news waits, for screen readers. */
  railNews: "{{label}}, yeni haber var",
  /** The navigation rail, for screen readers. */
  mainMenu: "Ana menü",
};
