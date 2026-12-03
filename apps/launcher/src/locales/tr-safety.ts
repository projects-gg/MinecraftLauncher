// Limited accounts and moderators' measures (SPAM1, MOD1): what the player is told, nothing
// technical. Dates read "28 Ekim"; they come before "tarihine kadar".
export const trSafety = {
  limited: {
    chip: "Sınırlı Hesap",
    title: "Discord hesabınız yeni olduğu için {{date}} tarihine kadar:",
    items: {
      crewFound: "Ekip kuramazsınız",
      crewInvites_one: "Günde en çok {{count}} ekip daveti gönderebilirsiniz",
      crewInvites_other: "Günde en çok {{count}} ekip daveti gönderebilirsiniz",
      codeLookups_one: "Günde en çok {{count}} kod deneyebilirsiniz",
      codeLookups_other: "Günde en çok {{count}} kod deneyebilirsiniz",
      settingsBackup: "Ayarlarınız yedeklenmez",
      chatMessages_one: "Günde en çok {{count}} mesaj gönderebilirsiniz",
      chatMessages_other: "Günde en çok {{count}} mesaj gönderebilirsiniz",
    },
    lifts: "Bu sınırlar kendiliğinden kalkar.",
    crewFound: "Discord hesabınız yeni olduğu için ekip kuramazsınız. {{when}}",
    backup: "Discord hesabınız yeni olduğu için ayar yedeği {{date}} tarihine kadar kapalı.",
    opensDays_one: "{{count}} gün sonra açılır.",
    opensDays_other: "{{count}} gün sonra açılır.",
    opensHours_one: "{{count}} saat sonra açılır.",
    opensHours_other: "{{count}} saat sonra açılır.",
    opensSoon: "Birazdan açılır.",
  },
  restricted: {
    until: "Hesabınız {{date}} tarihine kadar kısıtlandı.",
    forever: "Hesabınız kalıcı olarak kısıtlandı.",
    // BAN-TYPES: what still works (the game, offline and on servers).
    play: "Oyunu oynamaya devam edebilirsiniz. Arkadaşlar, sohbet ve sesli sohbet bu sürede kapalı.",
    playForever: "Oyunu oynamaya devam edebilirsiniz. Arkadaşlar, sohbet ve sesli sohbet kapalı.",
    rules: "Topluluk Kuralları",
  },
  signupsClosed: "Şu an yeni hesap açılamıyor. Yarın tekrar deneyin.",
  notice: {
    warningTitle: "Uyarı aldınız",
    warning: "Topluluk kurallarına aykırı davranış nedeniyle uyarı aldınız.",
    profileResetTitle: "Profil resminiz sıfırlandı",
    profileReset: "Profil resminiz topluluk kurallarına aykırı bulunduğu için sıfırlandı.",
    reason: "Neden: {{reason}}",
    reasons: {
      name: "Uygunsuz ad",
      profile: "Uygunsuz profil resmi",
      harassment: "Taciz ya da zorbalık",
      inappropriate: "Uygunsuz mesaj",
      spam: "Spam",
      scam: "Dolandırıcılık",
      other: "Diğer",
      // BAN-TYPES: a warning for a voice room report.
      voice: "Sesli sohbet ihlali",
    },
    ok: "Anladım",
  },
  crewReset: {
    body: "Ekibin adı ve sloganı topluluk kurallarına aykırı bulunduğu için sıfırlandı.",
    until: "{{date}} tarihine kadar değiştirilemez.",
  },
  crewDisbanded: "{{team}} ekibi topluluk kuralları nedeniyle kapatıldı.",
  crewDisbandedUnnamed: "Ekip topluluk kuralları nedeniyle kapatıldı.",
  backupWaits: "Ayar yedeği şu an alınamıyor. Değişiklikleriniz sonra yedeklenir.",
};
