// Yayın izleme (SQOL-U1; sqol.md §1.1): yayın karosunun çubuğu ve menüsü, durumlar, "Yayın
// Bilgileri", yakınlaştırma, ekran okuyucuya söylenenler ve Ayarlar'daki "İzlerken" bölümü. Başlık,
// menü satırı, düğme ve ayar adları her kelimesi büyük; durumlar ve cümleler cümle düzeninde. Oyuncu
// adı ek almaz (adın yeri cümlenin sonu ya da "{{name}} yayını").
export const trShareView = {
  stage: {
    label: "İzlenen Yayınlar",
  },
  menu: {
    volume: "Yayın Sesi",
    mute: "Yayın Susturulsun",
    quality: "Kalite",
    duck: "Konuşulurken Yayın Kısılsın",
    fullscreen: "Tam Ekran",
    exitFullscreen: "Tam Ekrandan Çıkın",
    popout: "Ayrı Pencerede Açın",
    popin: "Launcher'a Geri Alın",
    onTop: "Her Zaman Üstte",
    forward: "Bu Yayını Öne Alın",
    sideBySide: "Yan Yana Gösterin",
    info: "Yayın Bilgileri",
  },
  quality: {
    auto: "Otomatik",
    high: "Yüksek",
    saver: "Veri Tasarrufu",
  },
  bar: {
    soundOff: "Yayın Sesi Kapalı",
    more: "Yayın Seçenekleri",
    weak: "Düşük Kalite",
    weakHint: "Bağlantı zayıf olduğu için görüntü düşük kalitede.",
  },
  state: {
    hold: "Yayın duraklatıldı.",
    min: "Paylaşılan pencere küçültüldü.",
    ended: "Yayın bitti.",
  },
  info: {
    line: "{{size}} · {{fps}} fps · {{layer}}",
    f: "Tam Kalite",
    q: "Düşük Kalite",
  },
  zoom: {
    reset: "Yakınlaştırmayı Sıfırlayın",
    label: "Yakınlaştırmayı Sıfırlayın, {{value}}",
  },
  // Ekran okuyucuya kibarca söylenenler (görünmez).
  say: {
    live: "Yayında: {{name}}",
    open: "Yayın açıldı: {{name}}",
    hold: "Yayın duraklatıldı: {{name}}",
    min: "Paylaşılan pencere küçültüldü: {{name}}",
    resume: "Yayın sürüyor: {{name}}",
    end: "Yayın bitti: {{name}}",
    soundOn: "Yayının sesi açıldı.",
    soundOff: "Yayın sessize alındı.",
    volume: "Yayın sesi {{value}}",
  },
  chat: {
    label: "Sohbet",
    unread_one: "Sohbet, {{count}} okunmamış mesaj",
    unread_other: "Sohbet, {{count}} okunmamış mesaj",
  },
  corner: {
    grow: "Büyütün: {{name}} yayını",
  },
  own: {
    label: "Yayınınızın Önizlemesi",
    preview: "Önizleme",
    close: "Önizlemeyi Kapatın",
  },
  settings: {
    watching: "Ekran Paylaşımını İzlerken",
    sharing: "Ekran Paylaşırken",
    quality: "Yayın Kalitesi",
    duck: "Biri Konuşunca Yayın Sesi Kısılsın",
    duckLevel: "Kısma Miktarı",
    duckSelf: "Siz Konuşunca da Kısılsın",
    thumbs: "Önizleme Resmi Paylaşılsın",
  },
};
