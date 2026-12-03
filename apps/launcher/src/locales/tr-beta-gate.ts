// BETA-GATE: the beta update channel is for Ar-Ge members (Settings → Güncellemeler). One line
// under "Güncelleme kanalı" with its action right after it; a quiet toast when an update look
// moved the launcher back to Kararlı. Short, titles in Title Case. What is checked is the Discord role
// ("Discord'daki Ar-Ge rolün": whose and where, Discord's own word; "denetle" as the screen says).
// Never "ekip" here: "Ekip" is the players' crew (QA-COPY), the role is "Ar-Ge Üyesi".
export const trBetaGate = {
  // While the answer is out (only when it takes a moment).
  checking: "Discord'daki Ar-Ge rolünüz denetleniyor.",
  notMember: "Beta yalnız Ar-Ge üyelerine açık.",
  // Opens the application page in the browser.
  apply: "Ar-Ge'ye Başvurun",
  // Followed by the action and a full stop: "… Ar-Ge'deysen Discord ile giriş yap." (the friends
  // panel's own words for its sign-in).
  signIn: "Beta yalnız Ar-Ge üyelerine açık. Ar-Ge'deyseniz",
  signInAction: "Discord ile Giriş Yapın",
  unknown: "Discord'daki Ar-Ge rolünüz şu an denetlenemedi.",
  retry: "Tekrar Deneyin",
  // The toasts after an update look moved the launcher back to Kararlı (it keeps its version). They
  // only tell, what to do stays in Settings' line; "Güncelleme kanalın … oldu" as "Grafik ayarı …
  // oldu" says it. "şimdilik" only where the launcher comes back by itself (after a sign-in).
  movedNotMember: "Beta yalnız Ar-Ge üyelerine açık. Güncelleme kanalınız Kararlı oldu.",
  movedSignIn: "Ar-Ge'deyseniz Discord ile giriş yapın. Güncelleme kanalınız şimdilik Kararlı.",
  movedUnknown: "Discord'daki Ar-Ge rolünüz denetlenemedi. Güncelleme kanalınız Kararlı oldu.",
};
