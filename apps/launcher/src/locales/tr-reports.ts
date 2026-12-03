// "Rapor et" (MOD1): one dialog for players, crews and messages. The reported person never learns
// who reported them; the note is for moderators only.
export const trReports = {
  action: "Rapor Edin",
  title: "Rapor Edin",
  crewAction: "Ekibi Rapor Edin",
  what: {
    label: "Neyi rapor ediyorsunuz?",
    crew: "Ekibi",
    inviter: "Davet Edeni",
  },
  reasonsLabel: "Neden",
  reasons: {
    playerName: "Uygunsuz Ad",
    crewName: "Uygunsuz Ad, Etiket ya da Slogan",
    profile: "Uygunsuz Profil Resmi",
    harassment: "Taciz ya da Zorbalık",
    inappropriate: "Uygunsuz Mesaj",
    spam: "Spam",
    scam: "Dolandırıcılık",
    other: "Diğer",
    // BAN-TYPES: offered only for a player reported from a voice room.
    voice: "Sesli Sohbet İhlali",
  },
  note: "Not",
  notePlaceholder: "İsterseniz kısaca anlatın",
  noteHelp: "Yalnız yetkililer görür.",
  block: "Ayrıca Engellensin",
  private: "Kimin rapor ettiği hiçbir zaman söylenmez.",
  message: "Mesaj",
  send: "Gönderin",
  cancel: "Vazgeçin",
  sent: "Raporunuz iletildi.",
  failed: "Rapor gönderilemedi.",
};
