//! Crash and page-error summaries with nothing of the player in them.
//!
//! A panic's message and a page error's text are written by our code, but they can carry what the
//! code had in hand: a file path (with the Windows user name), a file or world name, a server
//! address, a link, an account name, a token. Only the shape of the message goes out, and what is
//! not known to be safe goes: quoted text becomes `…` (only Rust's code in backticks and a page
//! error's property name in single quotes stay; double quotes never). A path or a link becomes one
//! `<path>` or `<url>` with all of it, spaces too (`C:\Users\Ad Soyad\OneDrive - Okul\x`): it goes
//! on over a space while the next word has a separator, and a word without one is still the path's
//! until a word of the message (`not`, `with`: `MESSAGE_WORDS`) or punctuation (`:`, `,`) ends it;
//! a home folder's user name (`C:\Users\Ad Soyad`) only punctuation ends. Host names, e-mail and IP
//! addresses become placeholders; a word with a dot (a file or a host), an `@`, an underscore or
//! letters mixed with digits (a user name, a code) becomes `…`, as do a word with letters outside
//! ASCII (a Turkish name) and the word after one that names someone (`user Kaan`); long numbers
//! become `#`, ids `<id>`; the whole is one line of at most [`MESSAGE_MAX`] characters. Plain words
//! and Rust paths (`feed::add::run`) stay. Locations keep only the part of a path our build put
//! there (`crates/pl-mc/src/launch.rs:412`, `tokio-1.53.0/src/…`), never the folders of the machine
//! that built it; a page error's place only in the launcher's own scripts. The service checks every
//! field again: it trusts nothing a launcher sends (the launcher is open source), and it takes out
//! what older launchers left after a path (`<path> Soyad`).

/// The longest message a summary keeps, in characters.
pub const MESSAGE_MAX: usize = 120;
/// The longest location (its file part, before `:line`).
pub const LOCATION_MAX: usize = 100;
/// The longest failure category.
pub const CATEGORY_MAX: usize = 32;

/// Top-level domains a one-dot word is named a host with (`aternos.me`: `<host>`); any other word
/// with a dot (`oyna.pw`, `x.json`, `e.map`) goes as `…` all the same.
const TLDS: &[&str] = &[
    "app", "biz", "br", "cc", "cf", "club", "co", "com", "de", "dev", "es", "eu", "fr", "fun",
    "ga", "games", "gg", "gq", "host", "info", "io", "it", "link", "live", "lol", "me", "ml",
    "net", "network", "nl", "online", "org", "pl", "pro", "ru", "site", "space", "store", "tk",
    "top", "tr", "tv", "uk", "us", "world", "ws", "xyz",
];

/// Rust's own words a panic message puts in backticks (`` `None` ``).
const RUST_WORDS: &[&str] = &[
    "None", "Some", "Ok", "Err", "Option", "Result", "Vec", "String", "Box", "Rc", "Arc",
    "RefCell", "Mutex",
];

/// Lowercase words of a message, never of a name: the first one after a path ends the path
/// (`<path> not found`, `<path> with error: …`), and one after a word that names someone is no
/// name (`user not found`). `and` and `or` are not here: folder names have them ("Kaan and Ali").
/// The service keeps the same list (studio-team's `MESSAGE_WORDS`).
const MESSAGE_WORDS: &str = "\
    a aborted access activation after again agent already also an are aren't as at be because \
    been before being busy but by can can't canceled cancelled cannot closed code contains \
    corrupt corrupted could couldn't count data deleted denied did didn't do does doesn't during \
    empty error errors exceeds exist exists expected failed fails for found from full gesture \
    had has hasn't have haven't id if in info input instead interaction into invalid is isn't it \
    its list locked may might missing moved must name needs no nor not now of on only onto open \
    opened os out permission points profile refused rejected removed renamed requires session \
    settings should since skipped so still than that the then there this timed to too unexpected \
    until used via was wasn't were when which while will with without won't would yet";

/// Words after which the next one may be someone's name (`user Kaan`, `player: Notch`); `as` too
/// after `in` or `playing` (`logged in as Kaan`), and these and `name` before `=` (`user=Kaan`).
const NAME_WORDS: &[&str] = &[
    "account", "gamertag", "named", "nick", "nickname", "player", "profile", "user", "username",
];

/// Folders whose next folder is named after a user (`C:\Users\Ad Soyad`, `/home/ad`).
const HOME_FOLDERS: &[&str] = &["users", "home", "documents and settings"];
/// The longest of [`HOME_FOLDERS`].
const HOME_NAME_MAX: usize = 22;

/// Quoted text that stays: in backticks, Rust's code (`Option::unwrap()`, `` `None` ``); in
/// single quotes, a page error's property or method name (`'length'`, `'getContext'`). Text in
/// double quotes never stays: Rust prints a string that way (`name: "kaan"`), names and file names
/// included. Anything else in quotes may be the player's: a name, a path, a server's answer.
fn is_code_word(text: &str, quote: char) -> bool {
    let bytes = text.as_bytes();
    let Some(&first) = bytes.first() else {
        return false;
    };
    if bytes.len() > 40 {
        return false;
    }
    match quote {
        '\'' => first.is_ascii_lowercase() && bytes.iter().all(u8::is_ascii_alphabetic),
        '`' => {
            RUST_WORDS.contains(&text)
                || ((first.is_ascii_alphabetic() || first == b'_')
                    && bytes
                        .iter()
                        .all(|b| b.is_ascii_alphanumeric() || b"_:<>&()".contains(b))
                    && (text.contains("::") || text.contains('(')))
        }
        _ => false,
    }
}

/// Where a quote may open: at the start or after a space or an opening mark, so the apostrophe in
/// "Couldn't" is a letter, not a quote.
fn opens_quote(previous: Option<char>) -> bool {
    previous.is_none_or(|c| c.is_whitespace() || "([{=:,".contains(c))
}

/// One word outside quotes: the punctuation before it, its body and the punctuation after it
/// (`(C:\x):` is `(`, `C:\x`, `):`). `<path>` and `<url>`, a path a scrub (this one or an older
/// launcher's) took out already, are bodies with their brackets.
#[derive(Clone, Copy)]
struct Word<'a> {
    lead: &'a str,
    body: &'a str,
    trail: &'a str,
}

fn split_word(raw: &str) -> Word<'_> {
    let start = raw
        .find(|c: char| !"([{<,;".contains(c))
        .unwrap_or(raw.len());
    let end = raw
        .rfind(|c: char| !")]}>,;.!?:".contains(c))
        .map_or(start, |i| {
            i + raw[i..].chars().next().map_or(1, char::len_utf8)
        });
    if start >= end {
        return Word {
            lead: "",
            body: "",
            trail: raw,
        };
    }
    let (lead, body, trail) = (&raw[..start], &raw[start..end], &raw[end..]);
    if let (Some(lead), Some(trail)) = (lead.strip_suffix('<'), trail.strip_prefix('>'))
        && matches!(body, "path" | "url")
    {
        return Word {
            lead,
            body: &raw[lead.len()..raw.len() - trail.len()],
            trail,
        };
    }
    Word { lead, body, trail }
}

fn is_message_word(body: &str) -> bool {
    MESSAGE_WORDS.split(' ').any(|word| word == body)
}

/// What a path starting with this word goes out as, if one starts.
fn path_kind(word: &Word<'_>) -> Option<&'static str> {
    if word.body == "<url>" || word.body.contains("://") {
        Some("<url>")
    } else if word.body == "<path>" || (!is_email(word.body) && is_path(word.body)) {
        Some("<path>")
    } else {
        None
    }
}

/// A path being read; its placeholder is out already.
#[derive(Default)]
struct OpenPath {
    /// Words taken in so far.
    words: usize,
    /// Its last folder or file name so far (only as long as a home folder's name can be).
    last: String,
    /// The folder before the last one is a home folder: the last one is a user's name.
    home_name: bool,
    /// Brackets opened inside it (`Program Files (x86)`).
    depth: usize,
}

impl OpenPath {
    /// Takes one more word in. `Some(at)`: the path ended at `at` in the word's trailing
    /// punctuation (a `:`, a `,`, a `.` or a bracket the path did not open), which goes out from
    /// there.
    fn take(&mut self, word: &Word<'_>) -> Option<usize> {
        if self.words > 0 {
            self.read(' ');
        }
        self.words += 1;
        word.body.chars().for_each(|c| self.read(c));
        for c in word.lead.chars().chain(word.body.chars()) {
            match c {
                '(' | '[' | '{' | '<' => self.depth += 1,
                ')' | ']' | '}' | '>' => self.depth = self.depth.saturating_sub(1),
                _ => {}
            }
        }
        for (at, c) in word.trail.char_indices() {
            match c {
                ')' | ']' | '}' | '>' if self.depth > 0 => self.depth -= 1,
                '(' | '[' | '{' | '<' => self.depth += 1,
                ')' | ']' | '}' | '>' | ':' | ',' | ';' | '.' | '!' | '?' => return Some(at),
                _ => {}
            }
        }
        None
    }

    fn read(&mut self, c: char) {
        if c == '/' || c == '\\' {
            self.home_name = HOME_FOLDERS
                .iter()
                .any(|home| self.last.eq_ignore_ascii_case(home));
            self.last.clear();
        } else if self.last.len() <= HOME_NAME_MAX {
            self.last.push(c);
        }
    }

    /// The path so far ends in a home folder's user name (`C:\Users\Ad`, `/home/ad`), which may
    /// go on after a space with any word: only punctuation ends it then.
    fn in_home_name(&self) -> bool {
        self.home_name
    }
}

/// Reads a message's words outside quotes one after another; a quote starts it anew.
#[derive(Default)]
struct Scan {
    /// The path being read (see the module).
    path: Option<OpenPath>,
    /// The word before, lowercase (`logged in as …`).
    before: String,
    /// The next word may be someone's name (`user Kaan`).
    name_next: bool,
}

impl Scan {
    fn plain(&mut self, out: &mut String, plain: &str) {
        for (index, raw) in plain.split(' ').enumerate() {
            self.word(out, raw, index > 0);
        }
    }

    fn word(&mut self, out: &mut String, raw: &str, space: bool) {
        let word = split_word(raw);
        if let Some(path) = &mut self.path {
            let joins = word.body.contains(['/', '\\']) || matches!(word.body, "<path>" | "<url>");
            let ends = !joins
                && is_message_word(word.body)
                && (!path.in_home_name() || word.lead.contains('('));
            if !ends {
                if let Some(at) = path.take(&word) {
                    if space && word.body.is_empty() {
                        // Punctuation of its own (`;(`) keeps its space: glued to the placeholder,
                        // it would hide it when the text is scrubbed again.
                        out.push(' ');
                    }
                    out.push_str(&word.trail[at..]);
                    self.path = None;
                }
                return;
            }
            self.path = None;
        }
        if space {
            out.push(' ');
        }
        if let Some(kind) = path_kind(&word) {
            out.push_str(word.lead);
            out.push_str(kind);
            let mut path = OpenPath::default();
            match path.take(&Word { lead: "", ..word }) {
                Some(at) => out.push_str(&word.trail[at..]),
                None => self.path = Some(path),
            }
            self.name_next = false;
            self.before.clear();
            return;
        }
        if !word
            .body
            .chars()
            .any(|c| c.is_ascii_alphanumeric() || !c.is_ascii())
        {
            // Punctuation (`-`, `{`) changes nothing.
            out.push_str(raw);
            return;
        }
        let lower = word.body.to_ascii_lowercase();
        let body = if self.name_next && !is_message_word(word.body) {
            "…".to_owned()
        } else {
            word_body(word.body)
        };
        self.name_next = matches!(word.trail, "" | ":")
            && (NAME_WORDS.contains(&lower.as_str())
                || (lower == "as" && matches!(self.before.as_str(), "in" | "playing")));
        self.before = lower;
        out.push_str(word.lead);
        out.push_str(&body);
        out.push_str(word.trail);
    }
}

/// One word that starts no path, as it may go out.
fn word_body(body: &str) -> String {
    if let Some((key, _)) = body.split_once('=')
        && (key.eq_ignore_ascii_case("name")
            || NAME_WORDS.iter().any(|word| key.eq_ignore_ascii_case(word)))
    {
        return format!("{key}=…");
    }
    if !body.is_ascii() {
        return "…".to_owned();
    }
    let has_letter = body.bytes().any(|b| b.is_ascii_alphabetic());
    let has_digit = body.bytes().any(|b| b.is_ascii_digit());
    let placeholder = if is_email(body) {
        "<email>"
    } else if body.contains('@') {
        // `@kaan`, `kaan@localhost`: a handle or an account.
        "…"
    } else if is_ipv4(body) || is_ipv6(body) {
        "<ip>"
    } else if is_token(body) {
        "<id>"
    } else if is_rust_path(body) {
        return body.to_owned();
    } else if body.contains('.') && has_letter {
        // A file, a world, a host or minified code (`e.map`): only a version (`1.20.1`) stays.
        if is_host(body) { "<host>" } else { "…" }
    } else if body.contains('_') || (has_letter && has_digit) {
        // `Steve_42`, `kaan07`, `AB12-CD34`: a name or a code, never a word.
        "…"
    } else {
        return runs(body);
    };
    placeholder.to_owned()
}

fn is_email(body: &str) -> bool {
    body.split_once('@')
        .is_some_and(|(user, host)| !user.is_empty() && host.contains('.'))
}

/// Any slash: absolute and relative paths (`saves/MyWorld/level.dat`), shares, links without a
/// scheme (`discord.gg/abc`); `~` starts a home folder.
fn is_path(body: &str) -> bool {
    body.contains('/') || body.contains('\\') || body.starts_with('~')
}

/// `core::option::unwrap_failed`, `Option::unwrap()`: our code's own words.
fn is_rust_path(body: &str) -> bool {
    body.contains("::")
        && body
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && body
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_:<>&()".contains(&b))
}

fn is_ipv4(body: &str) -> bool {
    let host = body.split(':').next().unwrap_or(body);
    let parts: Vec<&str> = host.split('.').collect();
    parts.len() == 4
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit()))
}

fn is_ipv6(body: &str) -> bool {
    let trimmed = body.trim_start_matches('[');
    let trimmed = trimmed.split(']').next().unwrap_or(trimmed);
    trimmed.matches(':').count() >= 3
        && trimmed.bytes().any(|b| b.is_ascii_digit())
        && trimmed.bytes().all(|b| b.is_ascii_hexdigit() || b == b':')
}

/// `play.example.net`, `example.com:25565`, `aternos.me`: a server the player may play on.
fn is_host(body: &str) -> bool {
    let (host, port) = match body.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => {
            (host, true)
        }
        _ => (body, false),
    };
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2
        || labels.iter().any(|label| {
            label.is_empty()
                || !label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return false;
    }
    let tld = labels[labels.len() - 1].to_ascii_lowercase();
    if tld.len() < 2 || !tld.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    labels.len() >= 3 || port || TLDS.contains(&tld.as_str())
}

/// UUIDs, keys and other ids: long and mixed, or one long run of id characters.
fn is_token(body: &str) -> bool {
    let hex = body.bytes().filter(u8::is_ascii_hexdigit).count();
    if body.matches('-').count() >= 3 && hex >= 16 {
        return true;
    }
    if body.len() >= 32
        && body
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+/=_-".contains(&b))
    {
        return true;
    }
    let digits = body.bytes().filter(u8::is_ascii_digit).count();
    body.len() >= 24
        && digits >= 3
        && body.bytes().any(|b| b.is_ascii_uppercase())
        && body.bytes().any(|b| b.is_ascii_lowercase())
        && body
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"+/=_-.".contains(&b))
}

/// Five or more digits in a row, or twelve or more hex characters with a digit among them, become
/// `#` (sizes, ports, timestamps, hashes); shorter numbers stay ("error 5", "line 42").
fn runs(body: &str) -> String {
    let bytes = body.as_bytes();
    let mut out = String::with_capacity(body.len());
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_hexdigit() {
            out.push(char::from(bytes[i]));
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
            i += 1;
        }
        let run = &body[start..i];
        let digits = run.bytes().filter(u8::is_ascii_digit).count();
        if (digits == run.len() && run.len() >= 5) || (run.len() >= 12 && digits > 0) {
            out.push('#');
        } else {
            // Digit runs inside a mixed run still count: "abc123456" keeps "abc".
            out.push_str(&digit_runs(run));
        }
    }
    out
}

fn digit_runs(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut digits = String::new();
    for c in text.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        flush_digits(&mut out, &mut digits);
        out.push(c);
    }
    flush_digits(&mut out, &mut digits);
    out
}

fn flush_digits(out: &mut String, digits: &mut String) {
    if digits.len() >= 5 {
        out.push('#');
    } else {
        out.push_str(digits);
    }
    digits.clear();
}

/// Cuts at `max` characters with `…` (on a character boundary).
fn cap(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// A panic's or a page error's message, safe to send (see the module).
pub fn message(raw: &str) -> String {
    let line = raw.lines().next().unwrap_or_default();
    let chars: Vec<char> = line.chars().filter(|c| !c.is_control()).collect();
    let mut out = String::new();
    let mut plain = String::new();
    let mut scan = Scan::default();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let previous = i.checked_sub(1).map(|p| chars[p]);
        let quote = matches!(c, '"' | '`') || (c == '\'' && opens_quote(previous));
        if !quote {
            plain.push(c);
            i += 1;
            continue;
        }
        // The quoted text, up to the same quote (a backslash escapes it inside "…").
        let mut j = i + 1;
        let mut inner = String::new();
        let mut closed = false;
        while j < chars.len() {
            let d = chars[j];
            if d == '\\' && c == '"' && j + 1 < chars.len() {
                inner.push(chars[j + 1]);
                j += 2;
                continue;
            }
            if d == c {
                closed = true;
                break;
            }
            inner.push(d);
            j += 1;
        }
        scan.plain(&mut out, &plain);
        plain.clear();
        // A quote ends a path (after a space, so that the quote opens again when the text is
        // scrubbed again) and what the word before it said.
        if scan.path.is_some() {
            out.push(' ');
        }
        scan = Scan::default();
        out.push(c);
        out.push_str(if is_code_word(&inner, c) {
            &inner
        } else {
            "…"
        });
        if !closed {
            // Nothing after an unclosed quote is kept.
            break;
        }
        out.push(c);
        i = j + 1;
    }
    scan.plain(&mut out, &plain);
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    cap(&collapsed, MESSAGE_MAX)
}

/// The part of a source path our build put there, `/`-separated (see the module).
fn source_path(file: &str) -> String {
    let file = file.replace('\\', "/");
    let tail = if let Some((_, rest)) = file.split_once("/registry/src/") {
        // `index.crates.io-<hash>/tokio-1.53.0/src/…`: the crate and its path.
        rest.split_once('/')
            .map_or(rest, |(_, crate_path)| crate_path)
            .to_owned()
    } else if let Some((_, rest)) = file.split_once("/git/checkouts/") {
        // `<repo>-<hash>/<rev>/src/…`.
        rest.splitn(3, '/').nth(2).unwrap_or(rest).to_owned()
    } else if let Some(rest) = file.strip_prefix("/rustc/") {
        // `/rustc/<commit>/library/core/src/…`.
        let library = rest.split_once('/').map_or(rest, |(_, path)| path);
        format!("rustc/{library}")
    } else if file.starts_with('/') || file.as_bytes().get(1) == Some(&b':') {
        // Another absolute path: the build machine's folders are nobody's business.
        let parts: Vec<&str> = file.split('/').filter(|p| !p.is_empty()).collect();
        parts[parts.len().saturating_sub(3)..].join("/")
    } else {
        file
    };
    let clean: String = tail
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || "_./-".contains(*c))
        .collect();
    let clean = clean.trim_start_matches(['.', '/']);
    // The end of a long path says the most.
    let count = clean.chars().count();
    clean
        .chars()
        .skip(count.saturating_sub(LOCATION_MAX))
        .collect()
}

/// A panic's location: `crates/pl-mc/src/launch/mod.rs:412`.
pub fn location(file: &str, line: u32) -> String {
    let path = source_path(file);
    if path.is_empty() {
        return format!("?:{line}");
    }
    format!("{path}:{line}")
}

/// A page error's place in the launcher's own scripts: `assets/index-B9x2.js:1:2345` (the scheme
/// and host of `http://tauri.localhost/…` and `tauri://localhost/…` go; scripts that are not
/// files say `inline`). A script from anywhere else says `other`: the asset protocol's links name
/// the player's files (`http://asset.localhost/C%3A%5CUsers%5C…`).
pub fn page_source(url: &str, line: u32, column: u32) -> String {
    let path = match url.split_once("://") {
        Some(("http" | "https" | "tauri", rest)) => {
            let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
            let path = path.split(['?', '#']).next().unwrap_or_default();
            let own = matches!(
                host.split(':').next(),
                Some("tauri.localhost" | "localhost" | "127.0.0.1")
            );
            if own && !path.contains('%') {
                source_path(path)
            } else {
                "other".to_owned()
            }
        }
        Some(("asset" | "file", _)) => "other".to_owned(),
        _ => String::new(),
    };
    let path = Some(path)
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| "inline".to_owned());
    match (line, column) {
        (0, _) => path,
        (line, 0) => format!("{path}:{line}"),
        (line, column) => format!("{path}:{line}:{column}"),
    }
}

/// A failure category (a command error's code, `crash.<kind>`), as it may go out.
pub fn category(raw: &str) -> String {
    let clean: String = raw
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || ".:_-".contains(*c))
        .take(CATEGORY_MAX)
        .collect();
    if clean.is_empty() {
        "other".to_owned()
    } else {
        clean
    }
}

/// A game crash's trace (`native/gpu-amd`, `java/NullPointerException/sodium`, `exit/-1`), kept
/// only in that shape: a source, then one or two parts of at most 40 letters, digits, `.`, `_` or
/// `-`. The analysis builds it from closed lists; anything else is not sent.
pub fn trace(raw: &str) -> Option<String> {
    let mut parts = raw.split('/');
    let source = parts.next()?;
    if !matches!(source, "native" | "exit" | "java") {
        return None;
    }
    let rest: Vec<&str> = parts.collect();
    let part_ok = |part: &&str| {
        !part.is_empty()
            && part.len() <= 40
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))
    };
    (matches!(rest.len(), 1 | 2) && rest.iter().all(part_ok)).then(|| raw.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn std_unwrap_messages_keep_their_code_words() {
        assert_eq!(
            message("called `Option::unwrap()` on a `None` value"),
            "called `Option::unwrap()` on a `None` value"
        );
        assert_eq!(
            message("index out of bounds: the len is 3 but the index is 7"),
            "index out of bounds: the len is 3 but the index is 7"
        );
    }

    #[test]
    fn windows_paths_and_user_names_go() {
        let raw = r#"called `Result::unwrap()` on an `Err` value: Os { code: 2, kind: NotFound, message: "Sistem belirtilen dosyayı bulamıyor." } at C:\Users\Ahmet\AppData\Roaming\x.json"#;
        assert_eq!(
            message(raw),
            r#"called `Result::unwrap()` on an `Err` value: Os { code: 2, kind: NotFound, message: "…" } at <path>"#
        );
    }

    #[test]
    fn paths_go_in_every_form() {
        assert_eq!(
            message(r#"failed to open "C:\\Users\\Zeynep\\Desktop\\mods" (code 5)"#),
            r#"failed to open "…" (code 5)"#
        );
        assert_eq!(
            message("no such file /home/kaan/.local/share/x and /Users/ece/Library"),
            "no such file <path>"
        );
        assert_eq!(message("bad dir ~/minecraft/mods"), "bad dir <path>");
        assert_eq!(
            message(r"share \\server\games\mc failed"),
            "share <path> failed"
        );
        assert_eq!(message("drive D:/games/mc full"), "drive <path> full");
    }

    #[test]
    fn names_in_quotes_and_non_ascii_words_go() {
        assert_eq!(
            message("account 'Steve_42' not found"),
            "account '…' not found"
        );
        assert_eq!(message("account \"Kaan_07\" left"), "account \"…\" left");
        assert_eq!(message("oyuncu Ayşe katılamadı"), "oyuncu … …");
        // The apostrophe in a word is no quote.
        assert_eq!(
            message("Couldn't find callback id 12"),
            "Couldn't find callback id 12"
        );
        // A property name in a page error is a code word; a capital word only in backticks.
        assert_eq!(
            message("TypeError: Cannot read properties of undefined (reading 'length')"),
            "TypeError: Cannot read properties of undefined (reading 'length')"
        );
        assert_eq!(message("got 'None' here"), "got '…' here");
        // A host in quotes is no code word.
        assert_eq!(message("server 'play.example.net' down"), "server '…' down");
        // Double quotes never keep anything (Rust prints strings so); backticks only code.
        assert_eq!(
            message(r#"Player { name: "kaan" }"#),
            r#"Player { name: "…" }"#
        );
        assert_eq!(message("open 'MyWorld.zip' failed"), "open '…' failed");
        assert_eq!(message("out of bounds of `kaan`"), "out of bounds of `…`");
        assert_eq!(
            message("called `Result::unwrap()` on an `Err` value"),
            "called `Result::unwrap()` on an `Err` value"
        );
    }

    #[test]
    fn names_files_and_codes_outside_quotes_go() {
        assert_eq!(message("account kaan_07 not found"), "account … not found");
        assert_eq!(message("user kaan07 left"), "user … left");
        assert_eq!(message("code AB12-CD34 used"), "code … used");
        assert_eq!(message("read saves/MyWorld/level.dat"), "read <path>");
        assert_eq!(message("join discord.gg/abc now"), "join <path> now");
        assert_eq!(message("ping oyna.pw and craft.ovh"), "ping … and …");
        assert_eq!(message("bad options.txt line"), "bad … line");
        assert_eq!(
            message("TypeError: e.map is not a function"),
            "TypeError: … is not a function"
        );
        // Plain words, small numbers, versions and Rust paths stay.
        assert_eq!(
            message("Minecraft 1.20.1 needs Java 17, got 8."),
            "Minecraft 1.20.1 needs Java 17, got 8."
        );
        assert_eq!(
            message("in core::option::unwrap_failed"),
            "in core::option::unwrap_failed"
        );
    }

    #[test]
    fn addresses_links_and_ids_go() {
        assert_eq!(
            message("connect to play.example.net:25565 at 192.168.1.20:25565 failed"),
            "connect to <host> at <ip> failed"
        );
        assert_eq!(message("ping aternos.me failed"), "ping <host> failed");
        assert_eq!(
            message("fetch https://x.test/a?token=abc failed"),
            "fetch <url> failed"
        );
        assert_eq!(
            message("mail kaan@example.com bounced"),
            "mail <email> bounced"
        );
        assert_eq!(
            message("session 550e8400-e29b-41d4-a716-446655440000 expired"),
            "session <id> expired"
        );
        assert_eq!(
            message("token eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9 refused"),
            "token <id> refused"
        );
        assert_eq!(message("peer 2001:db8::1 left"), "peer <ip> left");
        assert_eq!(
            message("memory allocation of 1073741824 bytes failed"),
            "memory allocation of # bytes failed"
        );
        assert_eq!(message("hash deadbeefcafe1234 mismatch"), "hash … mismatch");
        assert_eq!(message("got 4294967296 back"), "got # back");
        // Code is neither a host nor an address.
        assert_eq!(message("in feed::add::run"), "in feed::add::run");
        assert_eq!(
            message("Minecraft 1.20.1 needs Java 17"),
            "Minecraft 1.20.1 needs Java 17"
        );
    }

    #[test]
    fn messages_are_one_short_line() {
        let out = message(&format!("first line {}\nsecond line", "word ".repeat(80)));
        assert!(out.chars().count() <= MESSAGE_MAX);
        assert!(out.ends_with('…'));
        // One long run of id characters is an id.
        assert_eq!(message(&format!("key {}", "x".repeat(400))), "key <id>");
        assert!(!out.contains("second"));
        assert_eq!(message("  spaced \t out  "), "spaced out");
        assert_eq!(message("unclosed \"quote C:\\Users\\x"), "unclosed \"…");
        assert_eq!(message(""), "");
    }

    #[test]
    fn locations_keep_only_the_build_s_part() {
        assert_eq!(
            location(r"crates\pl-mc\src\launch\mod.rs", 412),
            "crates/pl-mc/src/launch/mod.rs:412"
        );
        assert_eq!(
            location(
                r"C:\Users\runneradmin\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\tokio-1.53.0\src\runtime\park.rs",
                7
            ),
            "tokio-1.53.0/src/runtime/park.rs:7"
        );
        assert_eq!(
            location(
                "/home/runner/.cargo/git/checkouts/tauri-abc123/9f1e2d3/crates/tauri/src/app.rs",
                9
            ),
            "crates/tauri/src/app.rs:9"
        );
        assert_eq!(
            location(
                "/rustc/4d91de4e48198da2e33413efdcd9cd2cc0c46688/library/core/src/option.rs",
                2
            ),
            "rustc/library/core/src/option.rs:2"
        );
        assert_eq!(
            location(r"C:\Users\hazar\Desktop\Dev Tools\x\src\lib.rs", 3),
            "x/src/lib.rs:3"
        );
        assert_eq!(location("", 1), "?:1");
    }

    #[test]
    fn page_sources_lose_scheme_and_host() {
        assert_eq!(
            page_source("http://tauri.localhost/assets/index-B9x2.js", 1, 2345),
            "assets/index-B9x2.js:1:2345"
        );
        assert_eq!(
            page_source("tauri://localhost/assets/index-B9x2.js?v=1", 3, 0),
            "assets/index-B9x2.js:3"
        );
        assert_eq!(page_source("", 0, 0), "inline");
        assert_eq!(
            page_source("blob:http://tauri.localhost/1-2", 4, 5),
            "inline:4:5"
        );
    }

    /// Each case: the raw text, what goes out. What goes out stays as it is when it is scrubbed
    /// again (the service does, with the same rules: studio-team's `scrubMessage`).
    fn check(cases: &[(&str, &str)]) {
        for (raw, want) in cases {
            assert_eq!(message(raw), *want, "from {raw:?}");
            assert_eq!(message(want), *want, "again from {want:?}");
        }
    }

    #[test]
    fn a_path_goes_whole_spaces_and_all() {
        check(&[
            (
                r"failed to create C:\Users\John Smith\AppData\Roaming\gg.projects.launcher: Access is denied. (os error 5)",
                "failed to create <path>: Access is denied. (os error 5)",
            ),
            (
                r"save to C:\Users\Ahmet\OneDrive - Acme Corp\Masaüstü\Minecraft\mods failed",
                "save to <path> failed",
            ),
            (
                r"save to C:\Users\Ahmet\OneDrive - Acme Corp",
                "save to <path>",
            ),
            (
                r"D:\Ahmet'in Oyunları\Minecraft\versions is missing",
                "<path> is missing",
            ),
            (r"D:\Oyunlar\Kaan Ali", "<path>"),
            (r"D:\Oyunlar\Kaan and Ali", "<path>"),
            (r"D:\Games\Kaan (Ali) Veli: disk full", "<path>: disk full"),
            (
                r"C:\Program Files (x86)\Projects Launcher\launcher.exe failed",
                "<path> failed",
            ),
            (
                r"\\DESKTOP-PC\Users\John Smith\x.json not found",
                "<path> not found",
            ),
            (r"\\nas\Minecraft Worlds\Kaan World", "<path>"),
            ("C:/Users/John Smith/AppData/Roaming/.minecraft", "<path>"),
            (
                "/Users/John Smith/Library/Application Support/minecraft/launcher_profiles.json",
                "<path>",
            ),
            ("/home/kaan/.local/share/projects launcher/x", "<path>"),
            (
                r"%USERPROFILE%\AppData\Roaming\My Worlds\Kaan Ali",
                "<path>",
            ),
            (r"copy C:\a b\c to D:\Kaan Ali\d", "copy <path> to <path>"),
        ]);
    }

    /// Names in every place a path can carry them, with every ending a message gives a path: none
    /// is left, and what goes out stays as it is when scrubbed again.
    #[test]
    fn no_name_is_left_in_any_path() {
        let names = ["Zeynep Kaya", "Ahmet Can Yıldız", "Mert", "John O'Neil"];
        let places = [
            r"C:\Users\{}",
            "C:/Users/{}",
            "/Users/{}",
            "/home/{}",
            r"\\PC\Users\{}",
            r"D:\Oyunlar\{}",
            r"C:\Users\pc\OneDrive - {}",
            "file:///C:/Users/{}",
            r"%USERPROFILE%\..\{}",
        ];
        let rests = [
            "",
            r"\AppData\Roaming\x.json",
            "/Desktop/My World",
            r"\Kaan Ali",
        ];
        let befores = ["", "failed to read ", "(", "at ", "user "];
        let afters = [
            "",
            ": Access is denied. (os error 5)",
            " not found",
            " (os error 5)",
            " with error: x",
            ", retry",
            ")",
        ];
        for name in names {
            for place in places {
                for rest in rests {
                    for before in befores {
                        for after in afters {
                            let raw = format!("{before}{}{rest}{after}", place.replace("{}", name));
                            let out = message(&raw);
                            let left: Vec<&str> = out
                                .split(|c: char| !c.is_alphanumeric())
                                .filter(|word| {
                                    name.split([' ', '\''])
                                        .chain(["Kaan", "Ali", "World"])
                                        .any(|part| part.len() > 2 && part == *word)
                                })
                                .collect();
                            assert!(left.is_empty(), "{left:?} left in {out:?} from {raw:?}");
                            assert_eq!(message(&out), out, "again from {raw:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_home_folder_s_user_name_always_goes() {
        check(&[
            (r"cannot read C:\Users\John Smith", "cannot read <path>"),
            (r"home C:\Users\John Smith is not writable", "home <path>"),
            (r"C:\Users\John Smith (os error 5)", "<path> (os error 5)"),
            (
                r"failed (C:\Users\John Smith) twice",
                "failed (<path>) twice",
            ),
            (
                r"C:\Users\Ahmet Can Yılmaz: Erişim engellendi. (os error 5)",
                "<path>: … engellendi. (os error 5)",
            ),
            (r"C:\Documents and Settings\John Smith not found", "<path>"),
            ("/Users/John Smith", "<path>"),
            ("/home/kaan smith is gone", "<path>"),
            (r"USERPROFILE=C:\Users\John Smith", "<path>"),
            (r"\\PC\Users\John Smith, retry", "<path>, retry"),
        ]);
    }

    #[test]
    fn links_with_spaces_go_whole() {
        check(&[
            ("file:///C:/Users/John%20Smith/x.html", "<url>"),
            (
                "open file:///C:/Users/John Smith/Desktop/x.html failed",
                "open <url> failed",
            ),
            ("at file:///C:/Users/John Smith", "at <url>"),
        ]);
    }

    #[test]
    fn panic_payloads_and_page_errors_lose_their_paths() {
        check(&[
            (
                r#"called `Result::unwrap()` on an `Err` value: Error { path: "C:\\Users\\John Smith\\x.json", kind: NotFound }"#,
                r#"called `Result::unwrap()` on an `Err` value: Error { path: "…", kind: NotFound }"#,
            ),
            (
                r"failed to read C:\Users\John Smith\AppData\Roaming\gg.projects.launcher\telemetry.json: The system cannot find the file specified. (os error 2)",
                "failed to read <path>: The system cannot find the file specified. (os error 2)",
            ),
            (
                r"failed to open file at path: C:\Users\John Smith\Desktop\skin.png with error: Access is denied.",
                "failed to open file at path: <path> with error: Access is denied.",
            ),
            (
                r"forbidden path: C:\Users\John Smith\Desktop\x.png, maybe it is not allowed",
                "forbidden path: <path>, maybe it is not allowed",
            ),
            (
                "NotAllowedError: The request is not allowed by the user agent",
                "NotAllowedError: The request is not allowed by the user agent",
            ),
        ]);
    }

    #[test]
    fn what_older_launchers_left_after_a_path_goes() {
        check(&[
            ("cannot read <path> Smith", "cannot read <path>"),
            ("<path> - Company <path>", "<path>"),
            ("<path> Smith: access denied", "<path>: access denied"),
            ("<path> …", "<path>"),
            (
                "Failed <path> at <email> <ip> # '…' <host> <id> …",
                "Failed <path> at <email> <ip> # '…' <host> <id> …",
            ),
        ]);
    }

    #[test]
    fn a_name_after_a_word_that_names_someone_goes() {
        check(&[
            ("no profile for user Kaan", "no profile for user …"),
            ("logged in as Kaan, then left", "logged in as …, then left"),
            ("player Notch left the game", "player … left the game"),
            ("username: kaan", "username: …"),
            ("user=Kaan", "user=…"),
            ("user not found", "user not found"),
            ("account is locked", "account is locked"),
            ("the user denied permission", "the user denied permission"),
            ("user 'Kaan' left", "user '…' left"),
        ]);
    }

    #[test]
    fn mail_addresses_and_handles_go() {
        check(&[
            (
                "mail kaan.yilmaz+mc@gmail.com bounced",
                "mail <email> bounced",
            ),
            ("send mailto:kaan@example.com now", "send <email> now"),
            ("from <kaan@example.com>", "from <<email>>"),
            ("ping @kaan and kaan@localhost", "ping … and …"),
        ]);
    }

    #[test]
    fn code_words_closed_notes_and_traces_stay() {
        check(&[
            (
                "window refused webview2::hresult_8007139f",
                "window refused webview2::hresult_8007139f",
            ),
            (
                "start failed launcher::state::access_denied",
                "start failed launcher::state::access_denied",
            ),
            (
                "modError, play in LevelRenderer::update",
                "modError, play in LevelRenderer::update",
            ),
            (
                "in core::option::unwrap_failed",
                "in core::option::unwrap_failed",
            ),
        ]);
    }

    #[test]
    fn page_sources_outside_the_launcher_say_other() {
        assert_eq!(
            page_source(
                "http://asset.localhost/C%3A%5CUsers%5CJohn%20Smith%5Cskin.js",
                1,
                2
            ),
            "other:1:2"
        );
        assert_eq!(
            page_source("asset://localhost/%2FUsers%2Fjohn%2Fx.js", 3, 0),
            "other:3"
        );
        assert_eq!(
            page_source("https://cdn.example.com/users/kaan/x.js", 0, 0),
            "other"
        );
        assert_eq!(
            page_source("file:///C:/Users/John%20Smith/x.js", 1, 1),
            "other:1:1"
        );
        assert_eq!(
            page_source("http://localhost:1420/src/main.tsx", 5, 6),
            "src/main.tsx:5:6"
        );
    }

    #[test]
    fn categories_are_short_codes() {
        assert_eq!(category("DISK-DOLU"), "DISK-DOLU");
        assert_eq!(category("crash.modError"), "crash.modError");
        assert_eq!(category("a b/c\\d"), "abcd");
        assert_eq!(category(""), "other");
        assert_eq!(category(&"X".repeat(80)).len(), CATEGORY_MAX);
    }
}
