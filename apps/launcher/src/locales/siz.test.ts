import { readdirSync, readFileSync, statSync } from "node:fs";
import { join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import { tr } from "./tr";

/**
 * The launcher speaks to players as "siz" (the owner, 30 Nov 2026; projects-taste), as Studio and
 * the sites do. This reads every Turkish string the dictionary can show and every Turkish text the
 * launcher's other sources can show (string and template literals, JSX text, the ui package, the
 * Rust messages under src-tauri), and fails on a "sen" form: a second-person-singular pronoun,
 * verb ending or past tense, a sentence that ends on a bare command, or a label that is one
 * ("Kapat" is "Kapatın"). "OYNA" stays as it is (design.md, projects-taste). Mock data is read too:
 * it stands in for the backend's words in browser previews. Fixtures, test vectors and tests are not
 * read. Quoted player or server text that needs such a form gets its own reviewed entry in QUOTED,
 * never a looser rule.
 */

const word = (pattern: string) => new RegExp(`(?<!\\p{L})(?:${pattern})(?!\\p{L})`, "iu");

/** Second-person-singular pronouns. */
const PRONOUNS = word("sen|sana|seni|senin|sende|senden|seninle|kendin|kendine|kendini");

/** Endings only the second person singular has ("-ebilirsin", "-iyorsun", "-mazsın", "-dığın"...). */
const ENDINGS = [
  /\p{L}+[ae]bilirsin(?!\p{L})/iu,
  /\p{L}+(?:ıyor|iyor|uyor|üyor|yor)s(?:un|an)(?!\p{L})/iu,
  /\p{L}+(?:acak|ecek)s[ıi]n(?!\p{L})/iu,
  /\p{L}+m[ae]zs[ıiae]n(?!\p{L})/iu,
  /\p{L}+[aeıiouöü]rs[ıiuüae]n(?!\p{L})/iu,
  /\p{L}+m[ae]l[ıi]s[ıi]n(?!\p{L})/iu,
  /\p{L}+m[ıiuü]şs[ıiuü]n(?!\p{L})/iu,
  /\p{L}+[dt][ıiuü]ys[ae]n(?!\p{L})/iu,
  /\p{L}+[dt][ıiuü][ğk][ıiuü]n(?!\p{L})/iu,
  /\p{L}+[ae]ca[ğk][ıi]n(?!\p{L})/iu,
  /(?<!\p{L})(?:değilsin|hoş geldin)(?!\p{L})/iu,
];

/**
 * The second person singular's past tense ("yaptın", "aldın"): a consonant, then -dı or -tı and "n".
 * A polite command whose stem ends in a consonant and "t" looks the same ("kısaltın"), and so do a
 * few nouns ("altın") and genitives ("kaydın"); "versin", "sorsun" and "görsün" (let it give, ask,
 * see) look like "-ırsın". Those are listed.
 */
const PAST = /(?<!\p{L})\p{L}*[bcçdfgğhjklmnprsştvyz][dt][ıiuü]n(?!\p{L})/giu;
const NOT_PAST = new Set([
  "altın",
  "kısaltın",
  "küçültün",
  "düzeltin",
  "yükseltin",
  "iletin",
  "belirtin",
  "uzatın",
  "azaltın",
  "boşaltın",
  "daraltın",
  "versin",
  "sorsun",
  "görsün",
  "yaratığın",
]);

/** A sentence that ends in a bare command ("Tekrar dene.", "Komutu yaz."). */
const COMMAND_AT_END =
  /(?<!\p{L})(?:dene|bekle|tıkla|dokun|seç|kaydet|düzelt|yenile|uzat|yükselt|onayla|işaretle|vazgeç|kapat|göster|gizle|bak|yaz|gir|aç|sil|ekle|kopyala|indir|yükle|gönder|bağlan|katıl|oku|kullan|unutma|git|et|ol|yap)[.;:]?\s*$/iu;

/**
 * A button, tab or menu label that is a bare command ("Kaydet", "Siparişlere Git"): polite
 * ("Kaydedin", "Siparişlere Gidin") on every surface. A label is a short line without a sentence's
 * end; its last word decides.
 */
const BARE = new Set(
  (
    "kaydet vazgeç kapat kopyala dene sil aç göster güncelle ekle seç yenile yayınla onayla kaldır " +
    "düzenle gönder indir yükle başlat durdur taşı gizle değiştir sıfırla bağla bağlan oku reddet " +
    "paylaş uygula temizle bekle incele engelle bildir çıkar oluştur aktar katıl dön bitir çalıştır " +
    "tıkla yaz gir bırak boşalt iste sürdür uzat yükselt düzelt işaretle"
  ).split(" "),
);
/** Bare commands that are also words elsewhere ("Git", "Al"): only after a Turkish word. */
const BARE_AFTER_WORD = new Set(["git", "al", "et", "ver", "bak", "yap", "ol", "çık", "aç"]);

const TURKISH =
  /[çğıöşüÇĞİÖŞÜ]|(?<!\p{L})(?:ve|bir|bu|için|ile|daha|olarak|yeniden|tekrar|önce|sonra|hesap|ekip|oyuncu|sunucu|kayıt|ayar)(?!\p{L})/iu;

function bareLabel(text: string): string | null {
  const line = text.trim();
  if (!line || /[.!?…:]$/.test(line) || /[{}<>=/\\]/.test(line)) return null;
  const words = line.split(/\s+/);
  if (words.length > 5) return null;
  const last = (words.at(-1) ?? "").toLocaleLowerCase("tr");
  if (BARE.has(last) && (words.length > 1 || last.length > 1)) return line;
  if (BARE_AFTER_WORD.has(last) && words.length > 1 && TURKISH.test(line)) return line;
  return null;
}

/** "my ... please": a polite command on things named as the speaker's own ("Verilerimi Silin"). */
const MINE_THEN_COMMAND = /(?<!\p{L})\p{L}+(?:lar|ler)[ıi]m[ıiae]\s+\p{L}+[ıiuü]n(?!\p{L})/giu;

/** What a Turkish text says in the "sen" form, or nothing. */
function senForms(text: string): string[] {
  if (!TURKISH.test(text) && !bareLabel(text)) return [];
  const found: string[] = [];
  const pronoun = text.match(PRONOUNS);
  if (pronoun) found.push(pronoun[0]);
  for (const ending of ENDINGS) {
    const hit = text.match(ending);
    if (hit && !NOT_PAST.has(hit[0].toLocaleLowerCase("tr"))) found.push(hit[0]);
  }
  for (const hit of text.match(PAST) ?? []) {
    if (!NOT_PAST.has(hit.toLocaleLowerCase("tr"))) found.push(hit);
  }
  for (const sentence of text.split(/(?<=[.!?])\s+/)) {
    const hit = sentence.match(COMMAND_AT_END);
    if (hit && sentence.trim().split(/\s+/).length > 1) found.push(sentence.trim());
  }
  const bare = bareLabel(text);
  if (bare) found.push(bare);
  for (const hit of text.match(MINE_THEN_COMMAND) ?? []) found.push(hit);
  return found;
}

/**
 * The texts a source file can show: string literals, template literals (each placeholder as
 * "{x}") and JSX text. Comments are skipped, and so is everything after a Rust test module.
 * `newlines`: an escaped line break (mock data's markdown) reads as a space.
 */
function texts(source: string, rust: boolean, newlines = false): string[] {
  const body = rust ? (source.split("#[cfg(test)]")[0] ?? "") : source;
  const out: string[] = [];
  let code = "";
  let i = 0;
  while (i < body.length) {
    const c = body[i];
    const next = body[i + 1];
    if (c === "/" && next === "/") {
      const end = body.indexOf("\n", i);
      i = end < 0 ? body.length : end;
      continue;
    }
    if (c === "/" && next === "*") {
      const end = body.indexOf("*/", i + 2);
      i = end < 0 ? body.length : end + 2;
      continue;
    }
    if (c === '"' || (c === "'" && !rust) || (c === "\x60" && !rust)) {
      let j = i + 1;
      let text = "";
      while (j < body.length && body[j] !== c && (c === "\x60" || rust || body[j] !== "\n")) {
        if (body[j] === "\\") {
          text += newlines && body[j + 1] === "n" ? " " : (body[j + 1] ?? "");
          j += 2;
        } else if (c === "\x60" && body[j] === "$" && body[j + 1] === "{") {
          let depth = 1;
          j += 2;
          while (j < body.length && depth > 0) {
            if (body[j] === "{") depth++;
            else if (body[j] === "}") depth--;
            j++;
          }
          text += "{x}";
        } else {
          text += body[j];
          j++;
        }
      }
      out.push(text);
      code += " ";
      i = j + 1;
      continue;
    }
    code += c;
    i++;
  }
  if (!rust) for (const m of code.matchAll(/>([^<>{}]+)</g)) out.push(m[1] ?? "");
  return out.map((text) => text.replace(/\s+/g, " ").trim()).filter(Boolean);
}

function walk(dir: string, keep: (path: string) => boolean, out: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) walk(path, keep, out);
    else if (keep(path)) out.push(path);
  }
  return out;
}

/** Every string a dictionary can show, functions called with a few argument sets. */
function strings(value: unknown, path: string, out: [string, string][]) {
  if (typeof value === "string") {
    out.push([path, value]);
  } else if (typeof value === "function") {
    const fn = value as (...args: unknown[]) => unknown;
    const sets = [
      Array.from({ length: fn.length }, (_, i) => (i === 0 ? 2 : `{${i}}`)),
      Array.from({ length: fn.length }, (_, i) => (i === 0 ? 1 : "")),
    ];
    for (const args of sets) {
      try {
        strings(fn(...args), `${path}()`, out);
      } catch {
        // An argument of another shape: the other set still covers the function.
      }
    }
  } else if (Array.isArray(value)) {
    for (const [i, item] of value.entries()) strings(item, `${path}[${i}]`, out);
  } else if (value && typeof value === "object") {
    for (const [key, item] of Object.entries(value)) strings(item, `${path}.${key}`, out);
  }
  return out;
}

const LAUNCHER = fileURLToPath(new URL("../..", import.meta.url));
// palette-actions.ts and setting-rows.ts hold the words players type to find an action or a setting,
// never shown as text (a setting's title is its locale key, read with the dictionary).
const SKIP =
  /\.test\.|mock|fixture|vector|\.d\.ts$|[\\/]locales[\\/]|(?:palette-actions|setting-rows)\.ts$/i;
const SOURCES = [
  ...walk(join(LAUNCHER, "src"), (path) => /\.tsx?$/.test(path) && !SKIP.test(path)),
  ...walk(
    join(LAUNCHER, "../../packages/ui/src"),
    (path) => /\.tsx?$/.test(path) && !SKIP.test(path),
  ),
  ...walk(
    join(LAUNCHER, "src-tauri", "src"),
    (path) => path.endsWith(".rs") && !/tests?\.rs$|[\\/]tests[\\/]/.test(path),
  ),
];

/** Mock data: the backend's and the services' words in browser previews. */
const MOCKS = walk(
  join(LAUNCHER, "src"),
  (path) =>
    /\.tsx?$/.test(path) && /mock/i.test(relative(LAUNCHER, path)) && !/\.test\./.test(path),
);

/**
 * Texts that quote someone else's words (a player's chat line, a server's message): "file: text" in
 * the sources, "key: text" in the dictionary.
 */
const QUOTED = new Set<string>([
  // The greeting a player sends to a new friend in their own words, as a chat message.
  "apps/launcher/src-tauri/src/commands/social.rs: Hoş geldin! 👋",
  // The server's own words the login rule waits for in its chat ('Sunucu "giriş yap" deyince').
  "tr.setup.account.templates.login.match: giriş yap",
  // Mock data (MOCKS): what game servers say on an AFK account's console, in their own words
  // (chat, whispers, a welcome, rules and a dialog's buttons).
  "apps/launcher/src/features/afk/cloud/mock-feat.ts: 1. Hile yok. 2. Sohbette saygılı ol. 3. Başkasının yapısına dokunma.",
  "apps/launcher/src/features/afk/cloud/mock-feat.ts: SessizOkcu sana fısıldıyor: pazar açık mı?",
  "apps/launcher/src/features/afk/cloud/mock-feat.ts: GeceKurdu_ seni partiye çağırıyor",
  "apps/launcher/src/features/afk/cloud/mock-feat.ts: Partiye katılmak için tıkla",
  "apps/launcher/src/features/afk/cloud/mock-feat.ts: [Projects] Sunucuya hoş geldin!",
  "apps/launcher/src/features/afk/cloud/mock-feat.ts: [AuthMe] Başarıyla giriş yaptın.",
  "apps/launcher/src/features/afk/cloud/mock-feat.ts: Maden bölgesine ışınlandın.",
  "apps/launcher/src/features/afk/cloud/mock-feat.ts: Hoş geldin",
  "apps/launcher/src/features/afk/cloud/mock-feat.ts: ✉ »» SessizOkcu: hoş geldin Madenci07",
  "apps/launcher/src/features/afk/cloud/mock.ts: [Projects] Sunucuya hoş geldin!",
  "apps/launcher/src/features/afk/cloud/mock.ts: [AuthMe] Başarıyla giriş yaptın.",
  "apps/launcher/src/features/afk/cloud/mock.ts: Maden bölgesine ışınlandın.",
  "apps/launcher/src/features/afk/cloud/mock.ts: <SessizOkcu> hoş geldin Madenci07",
  "apps/launcher/src/lib/api/mock-afk.ts: Başarıyla giriş yaptın.",
  "apps/launcher/src/lib/api/mock-afk.ts: SessizOkcu sana fısıldıyor: pazar açık mı?",
  "apps/launcher/src/lib/api/mock-afk.ts: GeceKurdu_ seni partiye çağırıyor",
  "apps/launcher/src/lib/api/mock-afk.ts: Partiye katılmak için tıkla",
  "apps/launcher/src/lib/api/mock-afk.ts: Vazgeç",
  "apps/launcher/src/lib/api/mock-afk.ts: Forumda oku",
  // Players' own words in mock chat, offers and a crew's description.
  "apps/launcher/src/features/afk/cloud/plus/mock-data.ts: önce sen /pay at sonra veririm",
  "apps/launcher/src/lib/api/discover-mock.ts: Yeni başlayanlara SkyBlock'ta ilk adayı birlikte kuruyoruz. Sesli sohbette soru sorabilirsin.",
  "apps/launcher/src/lib/api/mock-chat.ts: Son raundu nasıl çevirdin anlamadım",
  "apps/launcher/src/lib/api/mock-chat.ts: Haritadaki köyü buldun mu?",
  "apps/launcher/src/lib/api/mock-socnext.ts: @EjderAvcisi sen de gel, takımı kuralım",
  // Words the pattern helper takes as describing a message, never shown.
  "apps/launcher/src/features/afk/cloud/mock-pattern.ts: yaz",
  "apps/launcher/src/features/afk/cloud/mock-pattern.ts: iste",
  // The login rule's match and a new friend's greeting, as the entries above.
  "apps/launcher/src/features/afk/cloud/mock.ts: giriş yap",
  "apps/launcher/src/lib/api/mock-crew-badges.ts: Hoş geldin! 👋",
]);

describe("The launcher's Turkish speaks as siz", () => {
  it("reads the dictionary and the sources", () => {
    expect(strings(tr, "tr", []).length).toBeGreaterThan(5000);
    expect(SOURCES.length).toBeGreaterThan(500);
    expect(MOCKS.length).toBeGreaterThan(40);
  });

  it("never uses a sen form in the dictionary", () => {
    const found = strings(tr, "tr", [])
      .filter(([path, text]) => !QUOTED.has(`${path}: ${text}`))
      .flatMap(([path, text]) => senForms(text).map((form) => `${path}: ${form}`));
    expect(found).toEqual([]);
  });

  it("never uses a sen form in the other sources", () => {
    const found = SOURCES.flatMap((path) => {
      const file = relative(join(LAUNCHER, "../.."), path).replaceAll("\\", "/");
      return texts(readFileSync(path, "utf8"), path.endsWith(".rs"))
        .filter((text) => !QUOTED.has(`${file}: ${text}`))
        .flatMap((text) => senForms(text).map((form) => `${file}: ${form} (${text.slice(0, 90)})`));
    });
    expect(found).toEqual([]);
  });

  it("never uses a sen form in mock data", () => {
    const found = MOCKS.flatMap((path) => {
      const file = relative(join(LAUNCHER, "../.."), path).replaceAll("\\", "/");
      return texts(readFileSync(path, "utf8"), false, true)
        .filter((text) => !QUOTED.has(`${file}: ${text}`))
        .flatMap((text) => senForms(text).map((form) => `${file}: ${form} (${text.slice(0, 90)})`));
    });
    expect(found).toEqual([]);
  });
});
