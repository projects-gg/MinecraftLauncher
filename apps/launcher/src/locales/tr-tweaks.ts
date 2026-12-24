// Settings → Genel, the overlay mod's client tweaks (DIALOG-FOCUS, TIP-EYE, DIALOG-WHEEL): small
// fixes to the game's own screens, each with its own switch, on by default. Setting names in Title
// Case (the owner, 7 Nov 2026; İ and I as Turkish writes them). No line under them: the name says
// what happens. The three about a server's windows stand under "Sunucu Pencereleri"
// (tr-setting-groups.ts), which is what the launcher calls a server's dialog elsewhere too
// (DIALOG-CARD), so their names do not repeat it.
export const trTweaks = {
  /** A server window with a text box opens with its first box ready to type in. */
  dialogFocus: "İlk Yazı Kutusu Seçilsin",
  /** A server window's password box shows dots, with an eye beside it to show what was typed. */
  passwordEye: "Şifreler Gizlensin",
  /** A tooltip that would run off the top of the screen (Minecraft 26.2+) stays on it. */
  tooltipFit: "İpuçları Ekrana Sığsın",
  /** A wheel notch over a server window's list does what one click on its arrow does. */
  dialogWheel: "Fare Tekerleği Çalışsın",
};
