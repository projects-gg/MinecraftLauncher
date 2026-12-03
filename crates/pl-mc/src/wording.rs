//! Guards the voice of the Turkish texts players read (crash help, problems the launcher
//! reports): the launcher speaks to the player as "siz" (the owner, 30 Nov 2026) and says "Tekrar
//! deneyin", never "Lütfen". As the launcher's `src/locales/siz.test.ts` does for its own texts,
//! this reads every string literal of the crate's code (tests left out) and fails on a "sen" form:
//! a second-person-singular pronoun, verb ending or past tense, or a clause or label that ends on
//! a bare command ("Tekrar dene.", "Modu güncelle ya da kaldır"). pl-auth has the same check.
//!
//! A "sen" possessive ("hesabın", "bağlantını") reads like a genitive or an accusative ("bu
//! hesabın"), so no check tells it: those are read by eye ("hesabınız", "bağlantınızı").

use std::path::{Path, PathBuf};

/// Words only the "sen" voice uses, and "lütfen", which the launcher never says.
const SEN_WORDS: &str =
    "sen sana seni senin sende senden seninle kendin kendine kendini değilsin lütfen";

/// Endings only the second person singular has, one class of letters per letter: "-ebilirsin",
/// "-iyorsun", "-acaksın", "-mazsın", "-ırsın", "-malısın", "-mışsın", "-dıysan", "-dığın",
/// "-acağın" and the past tense ("yaptın", "aldın"). A word has one when it ends with it after at
/// least one more letter.
const ENDINGS: &[&str] = &[
    "ae b i l i r s i n",
    "y o r s ua n",
    "ae c ae k s ıi n",
    "m ae z s ıiae n",
    "aeıiouöü r s ıiuüae n",
    "m ae l ıi s ıi n",
    "m ıiuü ş s ıiuü n",
    "dt ıiuü y s ae n",
    "dt ıiuü ğk ıiuü n",
    "ae c ae ğk ıi n",
    "bcçdfgğhjklmnprsştvyz dt ıiuü n",
];

/// Words with such an ending that are no "sen" form: polite commands on a stem that ends in a
/// consonant and "t" ("kısaltın"), a noun ("altın") and the third person's wishes ("versin").
const NOT_SEN: &str = "altın kısaltın küçültün düzeltin yükseltin iletin belirtin uzatın azaltın \
                       boşaltın daraltın versin sorsun görsün";

/// Bare commands: a "sen" form where a clause or a label ends on one ("Tekrar dene.", "Modu
/// güncelle ya da kaldır", "Kapat"). Polite, they end in "-in" ("Tekrar deneyin.").
const COMMANDS: &str = "dene bekle tıkla dokun seç kaydet düzelt yenile uzat yükselt onayla \
                        işaretle vazgeç kapat göster gizle yaz gir sil ekle kopyala indir yükle \
                        gönder bağla bağlan katıl oku kullan unutma güncelle kaldır onar oyna taşı \
                        paylaş artır düşür değiştir sıfırla temizle başlat durdur kur bul bırak \
                        iste bitir sürdür engelle bildir incele uygula reddet aktar oluştur \
                        çalıştır dön boşalt yayınla";

/// Bare commands that are also other words ("git", "al", "aç"): only in a Turkish text.
const SHORT_COMMANDS: &str = "git al et ver bak yap ol çık aç";

/// Words a clause goes on with after a command ("güncelle ya da kaldır", "kur ve katıl").
const JOINERS: &str = "ya veya ve yoksa";

/// Common Turkish words: a text with one of them, or with a Turkish letter, is Turkish.
const TURKISH: &str =
    "ve bir bu için ile daha olarak yeniden tekrar önce sonra hesap ekip oyuncu sunucu kayıt ayar";

/// Whether `word` is one of the space-separated `words`.
fn listed(words: &str, word: &str) -> bool {
    words.split_whitespace().any(|item| item == word)
}

enum Token {
    Word(String),
    Stop,
}

/// `word` in lowercase as Turkish writes it ("I" is "ı", "İ" is "i").
fn lower(word: &str) -> String {
    word.chars()
        .flat_map(|ch| match ch {
            'I' => 'ı'.to_lowercase(),
            'İ' => 'i'.to_lowercase(),
            _ => ch.to_lowercase(),
        })
        .collect()
}

/// The words of `text` in lowercase, with a [`Token::Stop`] where a clause ends.
fn tokens(text: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut word = String::new();
    for ch in text.chars().chain([' ']) {
        if ch.is_alphabetic() {
            word.push(ch);
            continue;
        }
        if !word.is_empty() {
            out.push(Token::Word(lower(&word)));
            word.clear();
        }
        if ".!?;:,…".contains(ch) {
            out.push(Token::Stop);
        }
    }
    out
}

/// Whether `word` ends with `ending` (a class of letters per letter) after another letter.
fn ends_with(word: &[char], ending: &str) -> bool {
    let classes: Vec<&str> = ending.split(' ').collect();
    word.len() > classes.len()
        && classes
            .iter()
            .rev()
            .zip(word.iter().rev())
            .all(|(letters, ch)| letters.contains(*ch))
}

/// What `text` says in the "sen" form, or nothing.
fn sen_forms(text: &str) -> Vec<String> {
    let tokens = tokens(text);
    let words: Vec<&str> = tokens
        .iter()
        .filter_map(|token| match token {
            Token::Word(word) => Some(word.as_str()),
            Token::Stop => None,
        })
        .collect();
    let turkish = text.contains(|ch| "çğıöşüÇĞİÖŞÜ".contains(ch))
        || words.iter().any(|word| listed(TURKISH, word));
    if !turkish {
        // A label of a word or two has no Turkish letter ("Kapat"): its last word decides.
        let label = words.len() <= 5 && !text.contains(|ch| "{}<>=/\\.!?:".contains(ch));
        return match words.last() {
            Some(last) if label && listed(COMMANDS, last) => vec![(*last).to_owned()],
            _ => Vec::new(),
        };
    }
    let mut found = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let Token::Word(word) = token else {
            continue;
        };
        let letters: Vec<char> = word.chars().collect();
        let ends_clause = match tokens.get(index + 1) {
            None | Some(Token::Stop) => true,
            Some(Token::Word(next)) => listed(JOINERS, next),
        };
        let sen = listed(SEN_WORDS, word)
            || (!listed(NOT_SEN, word) && ENDINGS.iter().any(|ending| ends_with(&letters, ending)))
            || (ends_clause && (listed(COMMANDS, word) || listed(SHORT_COMMANDS, word)));
        if sen {
            found.push(word.clone());
        }
    }
    found
}

/// `source` without its test module (`#[cfg(test)] mod tests { .. }` and what follows).
fn code(source: &str) -> &str {
    const MARK: &str = "#[cfg(test)]";
    let mut from = 0;
    while let Some(found) = source[from..].find(MARK) {
        let start = from + found;
        let mut rest = source[start + MARK.len()..].trim_start();
        while rest.starts_with("#[") {
            rest = rest[rest.find(']').map_or(rest.len(), |end| end + 1)..].trim_start();
        }
        if let Some(module) = rest.strip_prefix("mod ") {
            let after_name =
                module.trim_start_matches(|ch: char| ch.is_alphanumeric() || ch == '_');
            if after_name.trim_start().starts_with('{') {
                return &source[..start];
            }
        }
        from = start + MARK.len();
    }
    source
}

/// The string literals of `source`'s code, each with its whitespace folded. Comments, character
/// literals and the test module are skipped; a line continuation joins its lines as Rust does.
fn literals(source: &str) -> Vec<String> {
    let c: Vec<char> = code(source).chars().collect();
    let at = |i: usize| c.get(i).copied().unwrap_or('\0');
    let ident = |i: usize| c[i].is_alphanumeric() || c[i] == '_';
    let fold = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if at(i) == '/' && at(i + 1) == '/' {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if at(i) == '/' && at(i + 1) == '*' {
            i += 2;
            while i < c.len() && !(c[i] == '*' && at(i + 1) == '/') {
                i += 1;
            }
            i += 2;
        } else if at(i) == '\'' {
            // A character literal ('"', '\'', '\u{307}') or a lifetime ('a).
            if at(i + 1) == '\\' {
                i += 3;
                while i < c.len() && c[i] != '\'' {
                    i += 1;
                }
                i += 1;
            } else if at(i + 2) == '\'' {
                i += 3;
            } else {
                i += 1;
            }
        } else if at(i) == 'r'
            && matches!(at(i + 1), '"' | '#')
            && (i == 0 || !ident(i - 1) || (c[i - 1] == 'b' && (i < 2 || !ident(i - 2))))
        {
            let hashes = c[i + 1..].iter().take_while(|&&ch| ch == '#').count();
            let open = i + 1 + hashes;
            if at(open) != '"' {
                // A raw identifier (r#type).
                i += 1;
                continue;
            }
            let mut j = open + 1;
            while j < c.len() && !(c[j] == '"' && (1..=hashes).all(|k| at(j + k) == '#')) {
                j += 1;
            }
            out.push(fold(
                &c[open + 1..j.min(c.len())].iter().collect::<String>(),
            ));
            i = j + 1 + hashes;
        } else if at(i) == '"' {
            let mut text = String::new();
            let mut j = i + 1;
            while j < c.len() && c[j] != '"' {
                if c[j] != '\\' {
                    text.push(c[j]);
                    j += 1;
                    continue;
                }
                match at(j + 1) {
                    '\n' | '\r' => {
                        // A line continuation: the next line's leading whitespace goes too.
                        j += 1;
                        while j < c.len() && c[j].is_whitespace() {
                            j += 1;
                        }
                    }
                    'u' => {
                        let end = c[j..]
                            .iter()
                            .position(|&ch| ch == '}')
                            .map_or(c.len(), |p| j + p);
                        let hex: String = c[(j + 3).min(end)..end].iter().collect();
                        text.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                        j = end + 1;
                    }
                    'x' => {
                        text.push(' ');
                        j += 4;
                    }
                    'n' | 'r' | 't' | '0' => {
                        text.push(' ');
                        j += 2;
                    }
                    other => {
                        text.push(other);
                        j += 2;
                    }
                }
            }
            out.push(fold(&text));
            i = j + 1;
        } else {
            i += 1;
        }
    }
    out
}

/// The crate's source files, tests left out.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read the source folder") {
        let path = entry.expect("read a source entry").path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        if path.is_dir() {
            if name != "tests" {
                sources(&path, out);
            }
        } else if name.ends_with(".rs")
            && !name.ends_with("test.rs")
            && !name.ends_with("tests.rs")
            && name != "wording.rs"
        {
            out.push(path);
        }
    }
}

#[test]
fn player_texts_speak_as_siz() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    sources(&root.join("src"), &mut files);
    assert!(files.len() > 10, "read the crate's sources");
    let mut found = Vec::new();
    for path in files {
        let source = std::fs::read_to_string(&path).expect("read a source file");
        let file = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .display()
            .to_string()
            .replace('\\', "/");
        for text in literals(&source) {
            for form in sen_forms(&text) {
                let shown: String = text.chars().take(90).collect();
                found.push(format!("{file}: {form} ({shown})"));
            }
        }
    }
    assert!(
        found.is_empty(),
        "\"sen\" in player texts (write \"siz\" and \"Tekrar deneyin\"):\n{}",
        found.join("\n")
    );
}

#[test]
fn the_check_tells_sen_from_siz() {
    for text in [
        "Tekrar dene.",
        "Bu sekmeyi kapatabilirsin.",
        "Oyunu satın aldığın hesapla giriş yap.",
        "Bu modları güncelle ya da kaldır, sonra tekrar dene.",
        "Koşulları kabul et, sonra tekrar dene.",
        "Uygun Java senin için indirilir.",
        "Lütfen bekleyin.",
        "Kapat",
    ] {
        assert!(!sen_forms(text).is_empty(), "{text}");
    }
    for text in [
        "Tekrar deneyin.",
        "Bu sekmeyi kapatabilirsiniz.",
        "Oyunu satın aldığınız hesapla giriş yapın.",
        "Bu modları güncelleyin ya da kaldırın, sonra tekrar deneyin.",
        "Bu hesabın oturum bilgileri bulunamadı.",
        "Görüş mesafesini kısaltın.",
        "Animasyonlar Azaltılsın",
        "Oyun dosyaları bozuk görünüyor",
    ] {
        assert!(sen_forms(text).is_empty(), "{text}: {:?}", sen_forms(text));
    }
}

#[test]
fn reads_the_texts_code_can_show() {
    let source = "let a = \"Tekrar \\\n    dene.\"; // \"yorum\"\nlet q = '\"';\n\
                  let r = r#\"ham \"metin\"\"#;\n#[cfg(test)]\nmod tests {\n    \"test\";\n}\n";
    assert_eq!(literals(source), ["Tekrar dene.", "ham \"metin\""]);
}
