# Content format (`v1`)

Normative description of the content tree that Projects Studio publishes and the launcher (and
later the Android app) consumes. Implemented by `crates/pl-content`; the JSON examples below are
checked by its tests (`doc_examples`), so they must stay valid.

## Tree

Base URLs (mirrors, tried in this order, then the local cache):

- `https://cdn.projects.gg/v1/` — Cloudflare R2 (primary)
- `https://raw.githubusercontent.com/projects-gg/launcher-content/main/v1/` — GitHub mirror

```text
v1/index.json                      signed root (the only mutable document besides channels)
v1/index.json.sig                  { keyId, signature } over the exact bytes of index.json
v1/config/launcher.<sha256>.json   LauncherConfig (home, banners, servers, links, RPC, flags)
v1/news/news.<sha256>.json         NewsFeed
v1/media/<sha256>.<ext>            images and videos
v1/packs/<id>/<version>.json       PackManifest (.mrpack index + "projects" extension)
v1/modsets/modsets.<sha256>.json   ModSetCatalog (ready-made mod sets, optional)
v1/itemart/items.<sha256>.json     ItemArt (the Projects server's own item looks, optional)
v1/itemart/atlas-<size>.<sha256>.png   item art icon atlases
v1/itemart/glyph.<sha256>.png      item art menu glyph pictures
v1/emojis/chat.<sha256>.json       ChatEmojis (the Projects server's chat emojis, optional)
v1/files/<sha1>                    files we host for packs (own mods, configs) and the in-game overlay's jars
v1/afk/<version>/<platform>.zip    AFK client builds
v1/releases/<channel>.json         launcher update channel (stable, beta)
v1/releases/<version>/…            installers / updater bundles and their .sig files
v1/android/<channel>.json(.sig)    Android app update channel (stable; beta reserved)
v1/android/<version>/…             the Android app's APKs
```

Everything except `index.json`, `index.json.sig`, `releases/<channel>.json` and
`android/<channel>.json` (with its `.sig`) is immutable: a path never changes content. `<sha256>` / `<sha1>` are the lowercase hex digest of the file
itself; pack manifests are immutable per version (a change needs a new `versionId`).

The Discord bot's news feed is a separate tree on its own mirrors, enabled and trusted through
the launcher config: see [News feed (Discord bot)](#news-feed-discord-bot).

## Conventions

- UTF-8 JSON, `camelCase` keys (except `.mrpack` and Tauri fields that have their own names).
  Studio writes canonical JSON: keys sorted, 2-space indent, `\n`, trailing newline.
- Timestamps: RFC 3339 in UTC (`2026-10-15T12:00:00Z`). Hashes: lowercase hex.
- Paths inside documents are `/`-separated and relative to the mirror base. Mirror paths use
  only `[A-Za-z0-9._-/]`.
- Forward compatibility: readers ignore unknown fields; every optional field has a default;
  unknown enum values map to a catch-all (`unknown`, or the safest value where noted).
- Writers keep what they do not understand: when Studio republishes a document it read (the
  index, the config, the news, pack manifests, mod sets, channel files), the fields, enum values
  and omitted defaults its model does not know go back unchanged; unknown fields of an object
  whose content changed (`sha256`, `sha1`, `hashes` or `version`) cannot, and Studio refuses to
  publish then, as it does over a live document of a higher `schema`. Studio builds older than
  this rule drop unknown fields, so a new field is safe once the team's Studios are updated.
- `schema` (root, config, news) is a major version, bumped only for incompatible changes;
  readers refuse documents whose schema is higher than they support. Additive changes never
  bump it. An incompatible redesign gets a new tree (`v2/`).

## Root index and signature

<!-- example: RootIndex -->
```json
{
  "schema": 1,
  "sequence": 1792065600,
  "generatedAt": "2026-10-15T12:00:00Z",
  "config": {
    "path": "config/launcher.b79606fb3afea5bd1609ed40b622142f1c98125abcfe89a76a661b0e8e343910.json",
    "sha256": "b79606fb3afea5bd1609ed40b622142f1c98125abcfe89a76a661b0e8e343910",
    "size": 4182
  },
  "news": {
    "path": "news/news.19fba0e995b9794fc2c26217bf3b725c2f0d9eeda16719fe75e3ba23ca73bfc4.json",
    "sha256": "19fba0e995b9794fc2c26217bf3b725c2f0d9eeda16719fe75e3ba23ca73bfc4",
    "size": 9120
  },
  "packs": [
    {
      "id": "projects",
      "name": "Projects",
      "latest": "2.3.0",
      "minecraft": "1.21.1",
      "default": true,
      "manifest": {
        "path": "packs/projects/2.3.0.json",
        "sha256": "4862f447f2c7f272fa2f4aaf89dadb3b1ac09105bd5864f8d1a0c9452bb0a226",
        "size": 18342
      }
    },
    {
      "id": "projects-1.21.4",
      "name": "Projects",
      "latest": "1.0.0",
      "family": "projects",
      "minecraft": "1.21.4",
      "manifest": {
        "path": "packs/projects-1.21.4/1.0.0.json",
        "sha256": "35e6d9639fe62cac51ee980905992c67ff7642116a2a5b1915222b7c976fbbaf",
        "size": 9120
      }
    }
  ],
  "afk": {
    "version": "1.4.0",
    "builds": {
      "windows-x86_64": {
        "path": "afk/1.4.0/windows-x86_64.zip",
        "urls": ["https://github.com/projects-gg/Projects-Console-Client/releases/download/1.4.0/windows-x86_64.zip"],
        "sha256": "fb960cdfed351d8cf365d8d6afd56d042ac54c1bd9a1dd0b139691c5c3d074e0",
        "size": 31457280
      },
      "linux-x86_64": {
        "path": "afk/1.4.0/linux-x86_64.zip",
        "sha256": "75b991aa166bcad853a8bea71cffea48c4b72a4c84379cfda24b01f88aaddce3",
        "size": 30408704
      }
    },
    "minecraftVersions": [
      { "value": "1.21.9", "label": "1.21.9 – 1.21.10" },
      { "value": "1.21.5", "label": "1.21.5 – 1.21.8" },
      { "value": "1.21.4", "label": "1.21.4" }
    ],
    "recommendedMinecraftVersion": "1.21.9"
  },
  "modSets": {
    "path": "modsets/modsets.6d1f0c2a9b8e7d6c5b4a39281706f5e4d3c2b1a09f8e7d6c5b4a392817061f2e.json",
    "sha256": "6d1f0c2a9b8e7d6c5b4a39281706f5e4d3c2b1a09f8e7d6c5b4a392817061f2e",
    "size": 6214
  }
}
```

- `DocRef { path, sha256, size }` points at a JSON document; clients verify size and SHA-256.
- `FileRef { path?, urls?, sha256, sha1?, size }` points at a binary: `path` is tried on every
  mirror first, then the absolute `urls` (e.g. GitHub release assets for large files).
- AFK platform keys: `windows-x86_64`, `windows-aarch64`, `linux-x86_64`, `linux-aarch64`,
  `macos-aarch64`, `macos-x86_64` (`<os>-<arch>` as Rust spells them). A client uses the build
  for its own key and ignores the others, so new keys are additive.
- `afk`: `{ version, builds, minecraftVersions?, recommendedMinecraftVersion? }`. The AFK client's
  CI publishes the same object as `afk-release.json` (without the recommendation), which Studio
  imports.
  - `minecraftVersions`: the Minecraft versions this client build supports, newest first, for
    the AFK accounts' version picker. `value` is what the client's `MinecraftVersion` setting
    takes, `label` is shown. Values are 1–32 bytes without whitespace or control characters and
    never `auto` (clients offer that choice themselves), labels 1–64 characters without control
    characters, values are unique, at most 256 entries. Missing or empty: clients use their
    built-in list.
  - `recommendedMinecraftVersion`: the version the Projects server needs, set in Studio: one of
    the listed values or `auto` (the client detects the server's version).
  - A client that finds the list or the recommendation invalid ignores both and uses its
    built-in list; Studio refuses to publish them.
- `packs[]`: `{ id, name, latest, manifest, family?, minecraft?, default? }`, one entry per
  published pack; `latest` is the `versionId` of the referenced manifest. See
  [Pack families](#pack-families) for the last three.
- `itemArt` (optional `DocRef`): the Projects server's own item looks and menu glyphs for the
  cloud inventory views, see [Item art](#item-art). Absent when the team publishes none.
  Clients download it when such a view first needs it, not with every refresh.
- `chatEmojis` (optional `DocRef`): the chat emojis the in-game overlay's picker offers on the
  Projects server, see [Chat emojis](#chat-emojis). Absent while the team publishes none:
  launchers then use their built-in list. Launchers read it with every refresh (it is small).
- `modSets` (optional `DocRef`): the ready-made mod sets, see [Mod sets](#mod-sets). Absent
  when the team publishes none. Clients download it when they first need it (the "Hazır set"
  choices), not with every refresh, and keep it in the document cache.
- `overlay` (optional): the in-game overlay's jars for Minecraft versions launchers do not ship,
  see [In-game overlay jars](#in-game-overlay-jars). Read only while `features.overlayJars` is on;
  a jar that breaks a rule is left out on its own and never refuses the index. Absent while the
  team publishes none.

<!-- example: SignatureFile -->
```json
{
  "keyId": "3f0c2a91d84b6e57",
  "signature": "f3/2+aJAWiRGZyyMGsRT+gslebg8DMK/vkEkKJ+NXHP4PuMIfPtcwcNUhTkZWwXyjxl/oW+htiePm++M/lFdMg=="
}
```

- `signature`: Ed25519 over the exact bytes of `index.json`, standard base64 with padding.
- `keyId`: lowercase hex of the first 8 bytes of SHA-256(32-byte public key).
- Keys are exchanged as base64 of their 32 raw bytes (no PEM). The secret key lives only in
  Studio's OS keychain (`gg.projects.studio`); the launcher embeds a list of trusted public keys.
- Rotation: ship a launcher that trusts old + new, wait for adoption, sign with the new key,
  later drop the old key from the list.

Client acceptance rules for an index fetched from a mirror:

1. `keyId` must match a trusted key and the signature must verify (strict Ed25519). On a
   mismatch the client refetches `index.json` and `.sig` once with `?t=<ms>` to get past edge
   caches (mirrors must ignore unknown query strings), then moves to the next mirror.
2. `schema` must be supported; every `DocRef` must be well formed; the pack family rules hold.
3. Rollback protection: `sequence` must be greater than the cached index's sequence. An equal
   sequence is accepted only when the bytes are identical (same publish from another mirror).
4. `config` and `news` are downloaded (preferring the same mirror) and verified before the new
   index replaces the cached one.

Studio sets `sequence = max(previous + 1, unix seconds of generatedAt)`, so it keeps growing
even if Studio lost track of the previous publish.

### Pack families

A family is one pack published for several Minecraft versions. Each member is an ordinary pack
(its own `id`, manifest history and `latest`) and the members share a `family` id. A pack
without `family` is its own family (`family` defaults to `id`), so indexes without these fields
keep their meaning.

- `minecraft`: `dependencies.minecraft` of the `latest` manifest. Studio copies it so clients
  can list a family's versions without downloading manifests. Optional for old indexes.
- `default` (default `false`): the member new installs use. Without one, new installs use the
  newest member: highest `minecraft`, then highest `latest` (semver), then the first in
  `packs`; members without `minecraft` count as oldest.
- Minecraft version order: the leading digits-and-dots part is compared numerically, component
  by component (`1.21.10` > `1.21.9`, `26.1` > `1.21.10`, missing components are 0); with equal
  numbers the plain release is newer than suffixed versions (`1.21.4` > `1.21.4-rc1` >
  `1.21.4-pre1`, suffixes compare as text); ids without a leading number are the oldest.
- Rules (an index that breaks them is refused): family ids are 1–64 characters from
  `[A-Za-z0-9._-]`; at most one `default` per family; each `minecraft` value at most once per
  family.
- The launcher config's `recommendedPack` names a pack id or a family id. The desktop launcher
  uses that family's default member for new installs. The Android app and desktop builds from
  before families treat it as a pack id only and install exactly that pack (else the first
  pack's family default, or the first pack), so point it at a member's id: Studio always writes
  the default member's id.
- A new `latest` of the same pack that changes `dependencies.minecraft` is an ordinary update
  (files are replaced in place). Moving an instance between members is a version switch and
  keeps one set per version ([Per-version sets](#per-version-sets)).

## Media

<!-- example: MediaRef -->
```json
{
  "path": "media/4c5ed0886b06a3f90744efa271b0a15709d8cb400993566fd2fe3f8c68ca6d5a.webm",
  "sha256": "4c5ed0886b06a3f90744efa271b0a15709d8cb400993566fd2fe3f8c68ca6d5a",
  "size": 4194304,
  "kind": "video",
  "width": 1920,
  "height": 1080,
  "poster": {
    "path": "media/c48ca766628ec6758c30941cc83e524c5cd4eff4f51bf5166862b7c3077bfa14.webp",
    "sha256": "c48ca766628ec6758c30941cc83e524c5cd4eff4f51bf5166862b7c3077bfa14",
    "size": 182044,
    "kind": "image",
    "width": 1920,
    "height": 1080,
    "blurhash": "LKO2?U%2Tw=w]~RBVZRi};RPxuwH"
  },
  "alt": "Altın ejderha, kor parçacıkları"
}
```

`kind` is `image` or `video` (unknown kinds: show the poster). Images are WebP, videos WebM VP9
with a WebP poster (used in performance mode and on Linux). The extension in `path` is the
cache file extension.

## Launcher config

<!-- example: LauncherConfig -->
```json
{
  "schema": 1,
  "minLauncherVersion": "2.0.0",
  "maintenance": {
    "enabled": false,
    "title": "Bakım çalışması",
    "message": "Sunucular kısa bir süre bakımda olacak.",
    "until": "2026-10-15T14:00:00Z"
  },
  "banners": [
    {
      "id": "winter-2026",
      "level": "event",
      "text": "Kış etkinliği başladı!",
      "url": "https://projects.gg/kis",
      "startsAt": "2026-12-01T00:00:00Z",
      "endsAt": "2027-01-07T00:00:00Z",
      "dismissible": true
    }
  ],
  "hero": {
    "media": {
      "path": "media/c48ca766628ec6758c30941cc83e524c5cd4eff4f51bf5166862b7c3077bfa14.webp",
      "sha256": "c48ca766628ec6758c30941cc83e524c5cd4eff4f51bf5166862b7c3077bfa14",
      "size": 182044,
      "kind": "image",
      "blurhash": "LKO2?U%2Tw=w]~RBVZRi};RPxuwH"
    },
    "title": "Yeni sezon başladı",
    "subtitle": "Kış haritası ve yeni görevler",
    "cta": { "label": "Yama notları", "newsId": "patch-2-3" },
    "particles": "embers",
    "accent": "#E8B040"
  },
  "theme": {
    "season": "none",
    "accent": "#7FB2E5",
    "calendar": {
      "halloween": { "from": "10-10", "to": "11-09" },
      "sacrificeFeast": { "daysBefore": 1 }
    }
  },
  "events": [
    {
      "id": "bedwars-cup",
      "title": "Bed Wars turnuvası",
      "startsAt": "2026-10-20T18:00:00Z",
      "endsAt": "2026-10-20T21:00:00Z",
      "url": "https://projects.gg/turnuva",
      "join": true
    },
    {
      "id": "discord-1300000000000000001",
      "title": "Kış etkinliği finali",
      "startsAt": "2026-10-18T17:00:00Z",
      "endsAt": "2026-10-18T21:00:00Z",
      "newsId": "discord-1300000000000000001",
      "priority": 1,
      "feedOverride": {
        "fingerprint": "6f1c2a9e0b7d4c3f8a5e1d2b9c0f7a6e3d4b5c6a7f8e9d0c1b2a3f4e5d6c7b8a",
        "sourceUrl": "https://discord.com/channels/480094926164590593/480099230275600394/1300000000000000001"
      }
    }
  ],
  "servers": [
    {
      "id": "main",
      "name": "Projects",
      "address": "play.projects.gg",
      "port": 25565,
      "featured": true,
      "description": "Ana sunucu",
      "icon": {
        "path": "media/c2d4b446a44ce54fab8e01150e24dd24f3d850c7c14dcfe31f6321341dd86874.png",
        "sha256": "c2d4b446a44ce54fab8e01150e24dd24f3d850c7c14dcfe31f6321341dd86874",
        "size": 4096,
        "kind": "image",
        "width": 64,
        "height": 64
      },
      "subServers": [
        { "id": "skyblock", "name": "SkyBlock", "command": "/aurora" },
        { "id": "smp", "name": "SMP", "command": "/smp" },
        { "id": "testserver", "name": "TestServer", "command": "/testserver", "testersOnly": true }
      ]
    }
  ],
  "links": {
    "website": "https://projects.gg",
    "discord": "https://discord.gg/projects",
    "store": "https://store.projects.gg",
    "support": "https://projects.gg/destek",
    "custom": [
      { "id": "wiki", "label": "Wiki", "url": "https://wiki.projects.gg", "icon": "wiki" },
      { "id": "youtube", "label": "YouTube", "url": "https://www.youtube.com/@projectsoyun", "icon": "youtube" },
      { "id": "kurallar", "label": "Kurallar", "url": "https://projects.gg/kurallar" }
    ]
  },
  "discord": {
    "enabled": true,
    "clientId": "1560400835589181552",
    "templates": {
      "idle": { "details": "Launcher'da", "largeImage": "logo", "largeText": "Projects Launcher" },
      "downloading": { "details": "{instance} indiriliyor", "state": "%{percent}" },
      "inGame": {
        "details": "{instance} · {version}",
        "state": "{server}",
        "largeImage": "logo",
        "largeText": "Projects Launcher",
        "buttons": [{ "label": "Sunucuya katıl", "url": "https://projects.gg/oyna" }]
      },
      "afk": { "details": "{afkCount} AFK hesap" }
    }
  },
  "features": {
    "afk": true,
    "premiumLogin": true,
    "offlineAccounts": true,
    "modrinthBrowser": true,
    "subServers": true
  },
  "recommendedPack": "projects",
  "recommendedMinecraftVersion": "26.1.2",
  "newsFeed": {
    "enabled": true,
    "mirrors": ["https://projects.gg/launcher-feed/v1/"],
    "keys": [{ "keyId": "0fe230f49f15fe22", "publicKey": "At6bZeNxJfdJrokZ7DfOpAZpijAgpvh/7VUKEHSc29s=" }],
    "maxAgeDays": 60
  }
}
```

Every field is optional (`{}` is a valid config). Defaults: no maintenance, no banners, bundled
hero art with `particles: embers`, `season: none`, all feature flags `true` except `friends`,
`teams`, `chat`, `skins`, `worlds`, `fastPacks`, `subServers`, `overlayJars`, `phoneAfk`, `voice`, `socNext`, `telemetry` and `packEdit` (`false`), Discord enabled with the launcher's built-in client id when `clientId` is empty, no
news feed, the launcher's built-in recommended Minecraft version.

- `banners[].level`: `info | warning | event | critical`; a banner is shown while
  `startsAt <= now < endsAt` (missing bounds are open). `dismissible` defaults to `true`.
- `hero.particles`: `embers | sparks | snow | none`. `theme.season`:
  `none | halloween | winter | valentine | ramadan | aprilFools | easter | holiday | event`.
  Unknown values fall back to the defaults (launchers before SEASON-2224 know neither
  `valentine`, `ramadan`, `aprilFools` nor `easter`).
  `theme.calendar` makes the season start and end by itself ([Season calendar](#season-calendar));
  without it `theme.season` is a fixed pick. A season's look on Home (launchers after
  SEASON-AUTO): `halloween` orange and violet embers with the art's shadows deepened to night,
  `winter` snow over a night-blue glow, `valentine` rose petals over a wine glow, `ramadan` a
  starlit petrol night, `aprilFools` the brand's own look around another animal, `easter` blossom
  over a spring-green glow, `holiday` slow warm lights over a deep teal glow, `event`
  more and brighter gold sparks over an amber glow; its particles replace the hero's unless
  `hero.particles` is `none` or the player turned them off.
- `cta`: `{ label, url? , newsId? }` — `newsId` opens an article, `url` opens the browser.
- `events[]`: countdown until `startsAt`, "live" until `endsAt`, hidden afterwards. `newsId`
  (optional): the article the event card opens while that item is on the home screen (else
  the card falls back to `url`). `priority` (optional integer, default 0): which of several
  live events the card shows ([event card](#event-card)). `join: true` (optional boolean,
  default `false`): the event takes place on the server; while it is live the card offers
  "Katıl" ([event card](#event-card)). Launchers that do not know the field ignore it, so it
  needs no new `schema` or `minLauncherVersion`. `hidden: true`: never shown; Studio
  publishes a hidden event to take the feed event with its id off the card. `feedOverride`:
  Studio's record of the feed event this entry replaces or hides, ignored by launchers (see
  [Studio overrides](#studio-overrides)). These are left out when unused (`priority` while 0,
  `join` and `hidden` while `false`).
- `maintenance` is active while `enabled` and (`until` missing or `now < until`).
- `minLauncherVersion`: older launchers show the lock screen and install the update.
- `recommendedMinecraftVersion`: the Minecraft version launchers recommend. Their version lists
  (creating an instance, switching an instance's version) mark it "Önerilen" and list it even
  while snapshots are hidden; new custom instances start with it selected. The official pack's
  list marks it when the pack is published for it, otherwise the family's default member. A
  Mojang version id: 1–32 bytes without whitespace or control characters (snapshots allowed).
  Missing, empty or invalid: launchers use their built-in default (`26.1.2` in desktop 2.0,
  `pl_content::DEFAULT_RECOMMENDED_MINECRAFT_VERSION`). A version Mojang does not list gets no
  mark. A new value reaches running launchers with the next content refresh. Writers omit the
  field when empty, so existing configs keep their exact shape. Studio refuses an invalid value
  and warns when Mojang does not list it or when the recommended pack's family has a member for
  it that is not the family's default. The AFK accounts' version (`afk.recommendedMinecraftVersion`
  in the index) is a separate setting.
- `features.friends`: the optional friends feature (Discord sign-in, friend list, presence,
  "Birlikte oyna"). Off by default; while it is `false` (or missing) launchers show nothing of
  it and never contact the friends service. Turn it on only once `social.projects.gg` is live.
  Writers omit it while it is `false`, so existing configs keep their exact shape.
- `features.teams`: crews ("Ekip" in the launcher, "Ekipler" in Studio; the field keeps its
  name) inside the friends feature: create or join a crew, invites, the crew section in the
  friends panel, crewmates' presence. Off by default and only shown while `features.friends` is
  on too. Launchers also hide it while the friends service does not announce team limits (a
  service without the teams routes). What else crews offer (looks, "Ekibi çağır", moderators and
  permissions, "Sessize al") follows the service's `teamFeatures`, not this flag. Friend categories need no
  flag: they follow `features.friends` and the service's support. Turn it on only after the
  service with the teams routes and its database migration is live. Writers omit it while it is
  `false`. Launchers that do not know the field ignore it. Studio sets it with "Ekipler" next
  to "Arkadaşlar" (it can't be switched on while `friends` is off) and warns before a publish
  that switches it on, or that has it on without `friends`.
- `features.chat`: crew chat and direct messages between friends inside the friends feature
  (CHAT1: text only, a short mailbox on the service, the history on each device), with reporting
  a message. Off by default and only shown while `features.friends` is on too. Launchers also
  need the friends service to offer chat on its presence socket (its own switch and seal key); a
  service without it, or with its switch off, shows no chat (what a device already holds stays
  readable while the service's switch is off). While it is `false` (or missing) launchers do not
  ask for chat, show no "Mesajlar", "Sohbet" or "Mesaj" and leave the chat clause out of the
  sign-in screen. Turn it on only after the service with chat, reports and spam protection
  (MOD1, SPAM1) is live and its privacy text is published. Writers omit it while it is `false`;
  launchers that do not know the field ignore it. Studio sets it next to "Arkadaşlar" (it can't
  be switched on while `friends` is off).
- `features.skins`: Projects skins for username accounts and linking a game account from the
  launcher (SKIN1) inside the friends feature. Off by default and only shown while
  `features.friends` is on too. Launchers also need the friends service to list `skins` / `mcLink`
  in its `features` (Studio's switches in "Sosyal → Ayarlar" on and ProBot seen in the last 15
  minutes); otherwise nothing of it shows. Writers omit it while it is `false`; launchers that do
  not know the field ignore it. Publishing it needs a Studio of `aa95309` or later (STUDIO3).
  Studio sets it next to "Arkadaşlar" (it can't be switched on while `friends` is off).
- `features.worlds`: "Dünyanı arkadaşlarına aç" (HOST1): a player opens their singleplayer world
  to the friends they invite, who join through a relay (`launcher/crates/pl-host/PROTOCOL.md`).
  Off by default and only shown while `features.friends` is on too. Launchers also need the
  friends service to take `worlds` on its presence socket with Studio's switch on (`hello.worlds`,
  `world_state`); otherwise nothing of it shows. While it is `false` (or missing) launchers do not
  ask for `worlds`, show no "Arkadaşlarınla oyna", no world invites and tell the overlay mod
  nothing of hosting. Turn it on only after the service's world sessions are live, the overlay mod
  that hosts (its `hello` lists `host`) is in the official pack for every version it covers, and
  the privacy text names the relays and the telemetry. Writers omit it while it is `false`;
  launchers that do not know the field ignore it. Publishing it needs a Studio of `aa95309` or
  later (STUDIO3).
- `servers[].subServers` (AUTOJOIN): the games behind a Projects lobby, in the order the launcher
  offers them, each `{ id, name, command, testersOnly? }`. Only an entry whose `address` is
  `projects.gg` or a subdomain carries them; at most 16. `id`: 1–32 bytes of `[a-z0-9-]`, not
  starting or ending with `-`, unique in the entry; Studio gives it once and keeps it when the
  name changes (launchers save the player's pick by it). `name`: 1–24 characters as players know
  the game ("SkyBlock"), no spaces around it, no control, `§` or private use character, unique
  without case. `command`: what the lobby takes to switch there, as a player types it: `/`, a
  command name (not `/` or a space), words separated by single spaces, at most 64 characters, no
  control, `§` or private use character (`/aurora`, `/testserver sky`). `testersOnly: true`: offered
  only to a player the launcher knows is in the beta program (BETA-GATE's `GET /v1/beta` answers
  `member`); hidden while the gate is off, the answer is anything else or unknown, or
  `features.friends` is off; the lobby's own rules still decide on the server. A client leaves out
  a row that breaks a rule and one whose `id` or `name` an earlier row has, and shows the rest;
  Studio refuses to publish such a list. Writers omit the field while it is empty and
  `testersOnly` while `false`.
- `features.subServers`: "play.projects.gg → SkyBlock" (AUTOJOIN). While it is on, the launcher's
  "Doğrudan sunucuya bağlan" offers the sub-servers of the instance's Projects server (the entry
  with the same host, else the first Projects entry that has any) beside the lobby, the default;
  the player's pick is kept per instance. Only a Fabric instance whose game gets the launcher's
  own overlay mod (the in-game overlay, the chat's emoji picker or one of the mod's client tweaks
  on) is offered them. Pressing
  OYNA with a pick passes its `command` to the overlay mod at the game's start (and only then:
  not "Devam et", invites or event "Katıl"); the mod sends it once, as if the player typed it,
  after the lobby's script says on the `projects:route` channel that its login, two-factor check
  and agreement are done, and never on another server, a second time or after the game moved on.
  A crew call from one of our games names the sub-server it waits on by its `id` (`activity.server`
  of the friends service's call, launcher 2.2.25): "Geliyorum" goes there the same way, in a game
  the launcher starts or in the one that runs, once per join the player confirmed. An id that is not
  in the list, or whose row only testers see, leads to the lobby.
  Off by default; while it is `false` (or missing) launchers offer nothing and pass nothing. Turn
  it on only after the lobby's script (`launcher-route.sk`) is live. Writers omit it while it is
  `false`; launchers that do not know the field or `subServers` ignore them. Publishing either
  needs a Studio of `aa95309` or later (STUDIO3).
- `features.fastPacks`: "Hızlı kaynak paketi yükleme" (FASTPACK): desktop launchers show the setting
  (on by default) in Settings → Genel and install the official pack's fast-pack item while both
  are on ([Modpacks](#modpacks): `pSISfJ4O`; launchers before 2.0.4 `d4phKsx2` too). While both
  are on, every install whose in-game overlay mod is the launcher's own also gets (launchers from
  2.2.24; before it only the official pack's installs)
  `-Dprojects.overlay.fastpacks=on`: the mod answers a server pack pushed again unchanged within
  one connection (the same id and SHA-1, already applied) as applied, without reloading the
  game's resources (FASTPACK-LEAVE). Under the switch, "Sunucuların Kaynak Paketleri Hatırlansın"
  (PACK-MEMORY, on by default; launchers from 2.2.15) adds `-Dprojects.overlay.packmemory=on` to the
  same games: the mod keeps the ids and SHA-1s of the packs each server had the game apply (per
  server address and game version, for 7 days, in `projects-overlay-packs.json` in the game
  directory), and a game started straight into one of those servers loads them from the game's
  download cache with its own first load, so joining reloads nothing while the server sends the same
  packs. Overlay jars since PACK-2220 also load them when one of those servers lets a game in that
  joins it from the menu, and answer the server's push of the same packs when that load is done; only
  for a server that kept its packs on the last visit (the optional `changed` and `late` of a server in
  that file, `true` when it sent other packs or took loaded ones away; older jars ignore both). A whole visit in
  which the server sent no pack forgets its packs, so the next join loads none ahead. With
  `fastpacks=on` they also sort the glyphs of a reload's fonts on its worker threads; the game did it
  on the render thread at the end. Overlay jars since PACK-ALL (launcher 2.2.24) also look a zipped
  pack's folders up instead of going through the whole zip for each, and take the loading screen of
  a finished reload away in half a second instead of two. Off by default, outside the friends feature. While it is `false` (or missing) launchers
  show no switch, pass only `-Dprojects.overlay.packmemory=off` (as while either switch is off: the
  mod deletes what it kept) and remove the copies a pack sync installed. Turn it on only after the FASTPACK measurement passed and the pack's family members
  list the item. Writers omit it while it is `false`; launchers that do not know the field ignore
  it. Publishing it needs a Studio of `aa95309` or later (STUDIO3).
- `features.overlayJars`: the in-game overlay's jars from the index (OVL-AUTO,
  [In-game overlay jars](#in-game-overlay-jars)) for the Minecraft versions a launcher's own jars
  leave out. Off by default; while it is `false` (or missing) launchers never read `overlay` and
  fetch no jar. Studio may publish jars first and turn this on after. Writers omit it while it is
  `false`; launchers that do not know the field or `overlay` ignore them. Publishing either needs a
  Studio of `aa95309` or later (STUDIO3).
- `features.phoneAfk`: "Telefonda AFK" (PHONE-AFK), the Android app's local AFK (a bot running on the
  phone). Off by default; while it is `false` (or missing) the app shows and starts nothing of it.
  Do not turn it on before the agreement's bot exception is live. Writers omit it while it is
  `false`; launchers and apps that do not know the field ignore it. Publishing it needs a Studio
  that knows the field (AFK-M-GATE).
- `features.voice`: "Sesli sohbet" (VOICE): friends call each other and crews talk in their rooms,
  in the launcher and the in-game overlay. Off by default and only shown while `features.friends`
  is on too. Launchers (2.0.4 and later) also need the friends service to offer `voice1` on its
  presence socket with Studio's switch on (Sosyal → Sesli sohbet); otherwise nothing of it shows.
  While it is `false` (or missing) launchers show nothing of it. Turn it on only after the service's
  voice rooms and secrets and the privacy page's voice lines are live. Writers omit it while it is
  `false`; launchers that do not know the field ignore it. Publishing it needs Studio
  2.0.1-beta.1.21 or later, which warns when it is on without `friends` or when the service's voice
  is not set up or switched off.
- `features.telemetry`: "Kullanım verisi" (TELEMETRY): launchers count anonymous usage and crash
  data on the computer and send it about once a day to the Studio team gate (`pl-telemetry`;
  `POST https://studio-team.projects.gg/v1/telemetry`), unless the player turned "Kullanım verisi
  gönder" off in Settings → Veri. Off by default, outside the friends feature: while it is `false`
  (or missing) launchers count nothing, send nothing and show no switch, and a launcher that saw it
  on forgets what it had not sent. Turn it on only after the privacy page says it. Writers omit it
  while it is `false`; launchers that do not know the field ignore it. Publishing it needs a Studio
  that knows the field (TELEMETRY).
- `features.packEdit`: "Sürümü Değiştir" (PACK-EDIT): desktop launchers let players pick another
  Modrinth version of an official pack item in the mod center (the player's
  [override](#sync-semantics-and-pack-state)), and when a mod of the player's needs a pack library
  newer than the pack's (a dependency version the check refuses), the launcher upgrades the library
  as such an override before the launch and in "Onar". Off by default: while it is `false` (or
  missing) nothing of it shows and nothing is upgraded; overrides made earlier stay and can be
  undone. Two rules are not features and hold without it: a jar the player added that declares a
  pack item's mod id stands in for the item, and a mod installed twice keeps one copy before a
  launch. Writers omit it while it is `false`; launchers that do not know the field ignore it.
  Publishing it needs a Studio that knows the field (PACK-EDIT).
- `features.aotCache`: "Hızlı oyun açılışı" (AOT-CACHE): desktop launchers give Fabric starts on
  Mojang's Java 25+ runtime Java's AOT cache (`pl_mc::launch::aot`): the player's next start of the
  install records what the JVM loads, the launcher makes the cache below normal priority while no
  game runs, and later starts use it (about 30% faster for the official pack). Java's full cache:
  classes loaded and linked, method profiles and the adapters' machine code. A training whose game
  crashed, a cache whose game crashed while opening or whose JVM crashed, is not used again for
  that setup. Off by default: while it is `false` (or missing) nothing new is recorded or used;
  files made earlier stay until Settings → Veri cleans them. Keep it off while launchers up to
  2.2.9 are in use: games with the full cache crashed in the JVM on Mojang's 25.0.1 (TELEM-JVM,
  AOT-LITE), and those launchers follow this field alone. Writers omit it while it is `false`;
  launchers that do not know the field ignore it. Publishing it needs a Studio that knows the field
  (AOT-CACHE).
- `features.aotLite`: the same fast start with a lite cache (AOT-LITE): the classes only, trained
  and made with `-XX:-AOTClassLinking` (on Java 25 that also leaves the method profiles and the
  machine code out of the cache), the same steps and the same rules as `features.aotCache`. When
  both are on, launchers that know this field make and use lite caches; a cache of one kind is never
  used for the other. Off by default: while it is `false` (or missing) it changes nothing. Writers
  omit it while it is `false`; launchers that do not know the field ignore it. Publishing it needs
  a Studio that knows the field (AOT-LITE).
- `features.openFirst`: the game goes first while it opens (LAUNCH-2220, Windows): the launcher starts
  it above normal priority and hands it back to normal 20 s after its window shows, or 3 minutes
  after the start when no window came; a priority the player set meanwhile stays. Keep it off
  for now: its gain is not shown through the launcher yet (the game was back at normal priority as
  soon as its window showed). Off by default: while it is `false` (or missing) games
  start as before. Writers omit it while it is `false`; launchers that do not know the field ignore
  it. Publishing it needs a Studio that knows the field (LAUNCH-2220).
- `features.launchAhead`: the launcher does a launch's first steps just before OYNA is pressed
  (LAUNCH-2220): when the page is ready, the window comes back, another instance is chosen or the
  pointer reaches OYNA, it asks for Mojang's version list and this content, reads the mods folder and
  looks at the game's files; nothing is downloaded or changed. On by default: only `false` turns it
  off, and launches then do these steps themselves, as before. Writers omit it while it is `true`;
  launchers that do not know the field ignore it. Publishing it needs a Studio that knows the field
  (LAUNCH-2220).
- `features.serverAccounts`: "Sunucu Hesapları" (SRV-ACC): while the player is signed in to the
  friends feature, the account center asks the friends service for the player names of the
  player's accounts on the Projects server's site (`GET /v1/me/server-accounts`: the site accounts
  linked to the Projects account and every account of their proven email addresses) when it opens,
  at most every five minutes, and offers the ones the launcher does not have in one calm row
  ("Hepsini Ekle" adds them as username accounts, "Şimdi Değil" keeps quiet until the list
  changes). Only shown while `features.friends` is on too. Off by default: while it is `false` (or
  missing) launchers never ask and show nothing of it. Turn it on only after the site's side
  (mc.projects.gg, `?islem=sunucu-hesaplari`) is live. Writers omit it while it is `false`;
  launchers that do not know the field ignore it. Publishing it needs a Studio that knows the
  field (SRV-ACC).
- `features.iasSync`: "Oyun İçi Hesap Eşitleme" (SRV-ACC): right before a game starts, desktop
  launchers add their username accounts to the In-Game Account Switcher's list (mod id `ias`) of an
  install that has the mod enabled, once per name and install, only adding (Microsoft accounts
  never go; a list the launcher cannot read in full is left as it is), unless the player turned
  "Hesapları Oyun İçi Hesap Değiştiriciye Ekle" off in Settings → Genel. Off by default, outside
  the friends feature: while it is `false` (or missing) nothing is added and the switch does not
  show. Writers omit it while it is `false`; launchers that do not know the field ignore it.
  Publishing it needs a Studio that knows the field (SRV-ACC).
- `features.modRollback`: "Önceki Sürüme Dön" (REPAIR-RB): desktop launchers remember, per
  instance and Minecraft version, the mods of the last game that ended without a crash
  (`<instance>/.launcher/mod-history.json`, written only after such a game). When a game crashes
  in a mod that changed since then (a version switch, a pack sync or the player updated or added
  it), the crash dialog offers to put back the version that worked: the last clean game's when
  Modrinth lists it for the instance's Minecraft version and loader, else the newest older one
  that runs there (releases first); never by itself. A player's mod swaps its jar (the crashing
  one goes to the launcher trash, "Geri Al" puts it back); an official pack mod becomes the
  player's version of the pack item (an [override](#sync-semantics-and-pack-state) with reason
  `rollback`, which a newer pack file does not end; "Paketin Sürümüne Dön" does). The held
  version stays out of "Onar", update prompts and the launcher's own pack upgrades until the
  player updates the mod or goes back to the pack's version; when the game crashes with it again
  before a clean game, it is no longer held and going back is not offered again. Off by default:
  while it is `false` (or missing) nothing is recorded or offered; versions held earlier stay held
  and can be undone. Works without `features.packEdit`. Writers omit it while it is `false`;
  launchers that do not know the field ignore it. Publishing it needs a Studio that knows the field
  (REPAIR-RB).
- `features.customVersions`: "Özel Sürümler" (CUSTOM-VER): desktop launchers list, under "Özel" in
  "Yeni Kurulum", the versions other installers put in the data folder
  (`versions/<id>/<id>.json`: OptiFine, the Forge, NeoForge, Fabric or Quilt installers, a
  modpack's own version). Left out: Mojang's versions, the launcher's own loader profiles (their
  `projects-loader.json`) and every version an instance or a kept version set runs through its
  mod loader; a version whose `inheritsFrom` chain does not reach a Mojang version is not listed.
  An instance made from one launches that version (its chain merged as the official launcher
  does; the Mojang levels are checked and downloaded as usual); its Minecraft version is the
  chain's Mojang version and its mod loader the one the chain's libraries carry (none for
  OptiFine). Files the installer put in place and no server offers (OptiFine's own jars) are
  never replaced or cleaned up; when one is missing the launch stops and says to install the
  version again. While it is on, the launcher writes a minimal `launcher_profiles.json` to the
  data folder when it has none, since installers refuse a folder without one. Off by default:
  while it is `false` (or missing) nothing is listed and no such instance is made; instances made
  while it was on still launch. Writers omit it while it is `false`; launchers that do not know the
  field ignore it. Publishing it needs a Studio that knows the field (CUSTOM-VER).
- `features.crashCover`: the launcher answers a failed start by itself (CRASH-2220): when a game
  crashes before it got to play and the answer is sure and can be undone, desktop launchers do it
  and start the game again, saying so in one line instead of the crash dialog: a library mod
  another mod needs is installed (only libraries the launcher knows by name), a damaged mod file is
  downloaded again in the same version, Forge's own loading screen is turned off (Mac), or the game
  just starts again (a crash of luck, damaged game files the start repairs). Once per instance until
  a game stays on screen for a minute; never when the player launched past the mod check's problems,
  nor when the game may have been closed from outside (Task Manager). Off by default: while it is
  `false` (or missing) every crash opens the dialog. Writers omit it while it is `false`; launchers
  that do not know the field ignore it. Publishing it needs a Studio that knows the field
  (CRASH-2220).
- `features.capeAgent`: crew capes in the games the overlay mod is not in (CREW-CAPE): desktop
  launchers start those (vanilla, Forge, NeoForge, Quilt and Fabric, Minecraft 1.7.6 or newer) with a
  small Java agent that shows the capes of the players in the friends service's list, on every server.
  Off by default: while it is `false` (or missing) only games with the overlay mod show them. Writers
  omit it while it is `false`; launchers that do not know the field ignore it. Publishing it needs a
  Studio that knows the field.
- `newsFeed`: the Discord bot's feed ([News feed (Discord bot)](#news-feed-discord-bot)).
  `mirrors`: 1–4 distinct `https://` bases with a host, ending in `/`, without credentials, query
  or fragment. `keys`: 1–4 distinct `{ keyId, publicKey }`, `publicKey` the base64 of a 32-byte
  Ed25519 public key and `keyId` its id as for `index.json.sig`. `maxAgeDays`: 1–365, default 60.
  Missing or `enabled: false`: launchers never fetch the feed and show nothing of it. Writers
  omit the object while it is disabled, so existing configs keep their exact shape. Studio
  refuses to publish an enabled feed that breaks these rules; launchers use the valid mirrors
  and keys and the default for an out-of-range `maxAgeDays`.
- `links`: `website`, `discord`, `store` and `support` are listed in Settings → Hakkında (missing:
  `https://projects.gg` and `https://projects.gg/discord` stand in for the first two). `custom`
  entries need an `id`, a `label` and an `http(s)://` `url`; launchers list them by label in
  Settings → Hakkında, `https://` and `projects://` ones only.
  **Community platforms** (HOME1, 20 Oct 2026): a `custom` entry whose `id` or `icon` is one of
  `wiki`, `forum`, `instagram`, `tiktok`, `youtube`, `x` (`twitter` too), `twitch`, `kick` (ASCII
  case-insensitive, surrounding spaces ignored) is that platform. Launchers after HOME1 show the
  community row at the bottom of Home's news column, marks only, in this order: wiki, Discord,
  forum, then instagram, tiktok, youtube, x, twitch, kick; Settings → Hakkında lists them by the
  platform's name. Rules (`pl_content::Links::community`):
  - Discord comes from `links.discord`; missing or not `https://`, the built-in
    `https://projects.gg/discord`. Discord is never hidden, and a `custom` entry named `discord`
    is an ordinary link.
  - While `custom` names none of the platforms, launchers show their built-in addresses:
    `https://wiki.projects.gg`, `https://forum.projects.gg`,
    `https://www.instagram.com/projects.oyun/`, `https://www.tiktok.com/@projects.oyun`,
    `https://www.youtube.com/@projectsoyun` (none for x, twitch, kick).
  - Once `custom` names one, the config decides: a platform it leaves out, or whose `url` is
    empty or not `https://` with a host and without credentials, is not shown. The first entry of
    a platform wins; Studio warns about a second one.
  - Studio writes platform entries as `{ "id": key, "label": name, "url", "icon": key }`. A
    platform emptied in Studio is left out of the published config while another one has an
    address (`LauncherConfig::normalize_for_publish`); when every platform is emptied they are
    all published with `"url": ""`, which hides them all instead of bringing back the built-in
    addresses. Only Studios after HOME1 accept such an empty entry (older ones report it as a
    broken link), so hiding every platform needs every publishing Studio updated.
  - No new field: older Studios carry the entries unchanged, older launchers list them by label
    in Settings → Hakkında.
- Discord templates exist for `idle`, `browsing`, `downloading`, `inGame`, `afk`. Text fields
  accept `{instance}`, `{version}`, `{loader}`, `{server}`, `{players}`, `{maxPlayers}`,
  `{percent}`, `{afkCount}`, `{player}`; unknown placeholders render empty, empty fields are
  dropped. Images are asset keys or `https://` URLs; at most two buttons.

### Season calendar

`theme.calendar` (SEASON-AUTO, 1 Nov 2026): the season looks start and end by themselves on the
player's local date. Missing, `theme.season` is a fixed pick as before; Studio writes the
calendar once its admin chooses "Takvime göre" or sets a rule, and leaves it out otherwise, so
existing configs keep their exact shape.

<!-- example: SeasonCalendar -->
```json
{
  "pick": "event",
  "pickFrom": "2026-11-20T15:00:00Z",
  "pickUntil": "2026-11-23T21:00:00Z",
  "halloween": { "from": "10-10", "to": "11-09" },
  "winter": { "off": true },
  "ramadanFeast": { "daysBefore": 1, "daysAfter": 0 }
}
```

- **Occasions** (each an optional rule; missing means its automatic dates):

  | Rule | Look | Automatic dates | Takes |
  |---|---|---|---|
  | `halloween` | `halloween` | 20 October – 2 November | range |
  | `winter` (the new year) | `winter` | 15 December – 6 January | range |
  | `valentine` (Sevgililer Günü) | `valentine` | 12–14 February | range |
  | `ramadan` (the month) | `ramadan` | 1 Ramazan – the eve of its bayram | margins (0, 0) |
  | `ramadanFeast` (Ramazan Bayramı) | `holiday` | two days before the eve – last day | margins (3, 0) |
  | `aprilFools` (1 Nisan) | `aprilFools` | 1 April | range |
  | `easter` (Paskalya, the Western date) | `easter` | Good Friday – Easter Monday | margins (2, 0) |
  | `sacrificeFeast` (Kurban Bayramı) | `holiday` | two days before the eve – last day | margins (3, 0) |
  | `event` | `event` | none, only a range | range |

- **Rules:** `off: true` never shows the occasion. `from` and `to`: a yearly range of local
  dates as `MM-DD`, both days included, repeating every year until changed; `to` before `from`
  crosses the new year (`12-15` … `01-06`); `02-29` falls on 28 February in other years. Fixed-date
  occasions only, both ends or neither. `daysBefore` and `daysAfter` (0–30): the occasions whose
  date moves (`ramadan`, the two bayrams, `easter`); the look starts that many days before the
  first day and ends that many days after the last one (defaults in the table). A bayram's first
  day is the one after its eve (arife), Easter's days are Sunday and Monday. Writers leave out a
  rule at its automatic dates and fields at their defaults.
- **Easter** is the Western one, by the Gregorian computus (`pl_content::season::easter_sunday`).
- **Lunar days** follow Diyanet: Ramazan is the ninth month, from its first day to the eve of
  Ramazan Bayramı; Ramazan Bayramı is 1–3 Şevval, Kurban Bayramı 10–13 Zilhicce. A Gregorian year
  can have two Ramazans (2030) and one can run over the new year.
  A Hijri month begins on the day after the evening when, somewhere on Earth before 24:00 UT,
  the Moon stands at least 5° above the horizon at sunset (topocentric, no refraction) and at
  least 8° from the Sun (1978 Istanbul criterion, sunsets within 60° of the equator). From 1438
  AH (the 2016 Istanbul congress's unified calendar), when that happens only after 24:00 UT on
  the Americas' west coast, the month still begins the next day if the new moon came before dawn
  (Sun at −18°) in Auckland. `pl_content::season::feast_first_days` computes it from Meeus' lunar
  (chapter 47) and solar (chapter 25) theories; it gives Diyanet's published first days for every
  year 2017–2035 and all but one of 1980–2016 (Kurban Bayramı 2012: Diyanet 25 October, the
  criterion 26 October).
- **Overlaps:** a bayram wins; else the run that started last (a short range inside a long one
  shows during its days, the long one comes back after: 14 February inside Ramazan, 1 April inside
  Easter, and winter inside a Ramazan that began before it); on the same first day `event`, then
  `aprilFools`, `valentine`, `easter`, `halloween`, `ramadan`, `winter`.
- **`pick`:** a look shown instead of the dates (`none` shows no season) from `pickFrom` (missing:
  at once) until `pickUntil` (missing: until changed); outside that window the dates decide. A
  window that ends before it starts is ignored.
- **Days and moments:** the player's local dates in the system time zone; a look changes at
  local midnight, a pick at its moments. Launchers work it out offline (no request) and switch at
  the next change with one timer, not polling; a launcher that was asleep or in the tray at the
  moment catches up when its window shows.
- **Unknown values:** an unknown occasion or field is ignored, an unknown look (a newer Studio's)
  shows no season, an invalid range or margin falls back to the automatic dates. Studio refuses to
  publish an invalid rule or pick window.
- **Older readers:** launchers before SEASON-2224 skip the rules they do not know and go on by the
  other dates: on 14 February they show no season. Launchers before SEASON-AUTO read only `theme.season` (and showed no season
  look at all). With a calendar, writers put the pick there when it has no window, else `none`: a
  look that only lasts a while, or one the dates chose at publish time, would stay on such readers
  until the next publish. Studios older than STUDIO3 (`aa95309`) drop `theme.calendar` when they
  publish; later ones carry it unchanged.

## News

<!-- example: NewsFeed -->
```json
{
  "schema": 1,
  "items": [
    {
      "id": "patch-2-3",
      "title": "2.3 yama notları",
      "summary": "Yeni modlar ve performans iyileştirmeleri.",
      "body": "## Yenilikler\n\n- Sodium 0.6\n- Daha hızlı açılış",
      "cover": {
        "path": "media/3fa405a8301ace34d11cf44a816080b8f0e49a48fbd048b8aef1543a8c58bdb6.webp",
        "sha256": "3fa405a8301ace34d11cf44a816080b8f0e49a48fbd048b8aef1543a8c58bdb6",
        "size": 98304,
        "kind": "image",
        "width": 1280,
        "height": 720,
        "blurhash": "L6PZfSi_.AyE_3t7t7R**0o#DgR4"
      },
      "category": "patchNotes",
      "tags": ["güncelleme", "modlar"],
      "publishedAt": "2026-10-15T09:00:00Z",
      "expiresAt": "2026-12-31T23:59:59Z",
      "pinned": true,
      "featured": true,
      "cta": { "label": "Paketi güncelle", "url": "projects://pack/projects" },
      "author": "Projects Ekibi"
    }
  ]
}
```

- `category`: `update | event | announcement | patchNotes | community` (unknown → like
  `announcement`). `body` is Markdown, rendered sanitized; links open in the system browser.
- Visible when not `hidden`, `publishedAt <= now` and (`expiresAt` missing or
  `now < expiresAt`), so posts can be scheduled.
- Order: pinned items first, by `pinOrder` (1 first; pinned items without one come after those
  with one), then newest `publishedAt`, then `id`. `pinOrder` means nothing on an item that is
  not pinned. Studio writes `1…n` for the pinned items in the order the admin dragged them; a
  newly pinned item starts at the top.
- `featured` items (and the hero) are prefetched for offline display.
- `hidden: true`: never shown. Studio publishes hidden items only to take an item of the
  Discord bot's feed off the home screen ([Studio overrides](#studio-overrides)); it also sets
  `expiresAt` to `publishedAt` on them, so readers older than this field never show them
  either. `pinOrder`, `hidden` and `feedOverride` are left out when unused.

<!-- example: NewsFeed -->
```json
{
  "schema": 1,
  "items": [
    {
      "id": "kis-sezonu",
      "title": "Kış sezonu başladı",
      "summary": "Yeni harita ve günlük görevler.",
      "body": "Kış haritası açıldı.",
      "category": "announcement",
      "tags": [],
      "publishedAt": "2026-10-14T09:00:00Z",
      "pinned": true,
      "pinOrder": 1,
      "featured": false
    },
    {
      "id": "discord-1300000000000000002",
      "title": "2.4 yama notları",
      "summary": "Yeni zindan, PvP dengelemeleri ve düzeltmeler.",
      "body": "- Yeni zindan: Kül Mağarası\n- Kılıç hasarı dengelendi",
      "category": "patchNotes",
      "tags": [],
      "publishedAt": "2026-10-15T18:30:00Z",
      "pinned": true,
      "pinOrder": 2,
      "featured": false,
      "author": "Projects Ekibi",
      "feedOverride": {
        "fingerprint": "0d9f3b7a5c1e2f4a6b8c0d2e4f6a8b0c2d4e6f8a0b2c4d6e8f0a2b4c6d8e0f2a",
        "sourceUrl": "https://discord.com/channels/480094926164590593/480099524652695576/1300000000000000002"
      }
    },
    {
      "id": "discord-1300000000000000003",
      "title": "test 123",
      "summary": "",
      "body": "",
      "category": "announcement",
      "tags": [],
      "publishedAt": "2026-10-16T07:00:00Z",
      "expiresAt": "2026-10-16T07:00:00Z",
      "pinned": false,
      "featured": false,
      "hidden": true,
      "feedOverride": {
        "fingerprint": "9a8b7c6d5e4f3a2b1c0d9e8f7a6b5c4d3e2f1a0b9c8d7e6f5a4b3c2d1e0f9a8b"
      }
    }
  ]
}
```

Above: the admin pinned the season post first and Studio's copy of the bot's 2.4 patch notes
second, and hid the bot's `test 123`. Launchers show `kis-sezonu`, then the copy, then the
feed's other items by date; `discord-1300000000000000003` is shown by no one.

## News feed (Discord bot)

The Discord bot summarizes the admins' posts in the server's announcement and changes channels
and publishes them as a signed feed on its own mirrors. Studio delegates the right to sign it
through the launcher config (`newsFeed.keys`), so the content signing key never leaves Studio
and a compromised bot can only touch news; keys are added, rotated and revoked from Studio
without a launcher release.

```text
<feed mirror>/feed.json              BotFeed: the only mutable file, a full snapshot
<feed mirror>/feed.json.sig          { keyId, signature } with a key from newsFeed.keys
<feed mirror>/media/<sha256>.webp    immutable images referenced by items
```

Feed mirror bases come from `newsFeed.mirrors` (e.g. `https://projects.gg/launcher-feed/v1/`).
The signature envelope and rules are those of `index.json.sig`: Ed25519 over the exact bytes of
`feed.json`, standard base64 with padding, `keyId` the key's id.

<!-- example: BotFeed -->
```json
{
  "schema": 1,
  "sequence": 1792130400,
  "generatedAt": "2026-10-16T09:00:00Z",
  "items": [
    {
      "id": "discord-1300000000000000001",
      "title": "Kış etkinliği başlıyor",
      "summary": "Cumartesi 20.00'de yeni harita ve ödüllerle başlıyor.",
      "body": "## Neler var\n\n- Yeni harita\n- Günlük ödüller",
      "cover": {
        "path": "media/3fa405a8301ace34d11cf44a816080b8f0e49a48fbd048b8aef1543a8c58bdb6.webp",
        "sha256": "3fa405a8301ace34d11cf44a816080b8f0e49a48fbd048b8aef1543a8c58bdb6",
        "size": 98304,
        "kind": "image",
        "width": 1280,
        "height": 720,
        "blurhash": "L6PZfSi_.AyE_3t7t7R**0o#DgR4"
      },
      "category": "event",
      "tags": [],
      "publishedAt": "2026-10-16T08:58:00Z",
      "author": "Projects Ekibi",
      "source": {
        "kind": "discord",
        "channel": "duyurular",
        "url": "https://discord.com/channels/480094926164590593/480099230275600394/1300000000000000001"
      }
    },
    {
      "id": "discord-1300000000000000002",
      "title": "2.4 yama notları",
      "summary": "Yeni zindan ve PvP dengelemeleri.",
      "body": "- Yeni zindan: Kül Mağarası\n- Kılıç hasarı dengelendi",
      "category": "patchNotes",
      "tags": [],
      "publishedAt": "2026-10-15T18:30:00Z",
      "author": "Projects Ekibi",
      "source": {
        "kind": "discord",
        "channel": "değişiklikler",
        "url": "https://discord.com/channels/480094926164590593/480099524652695576/1300000000000000002"
      }
    }
  ],
  "events": [
    {
      "id": "discord-1300000000000000001",
      "title": "Kış etkinliği",
      "startsAt": "2026-10-18T17:00:00Z",
      "endsAt": "2026-10-18T20:00:00Z",
      "newsId": "discord-1300000000000000001",
      "source": {
        "kind": "discord",
        "channel": "duyurular",
        "url": "https://discord.com/channels/480094926164590593/480099230275600394/1300000000000000001"
      }
    },
    {
      "id": "discord-1300000000000000004",
      "title": "Yeni oyuncu haftası",
      "startsAt": "2026-10-16T00:00:00Z",
      "endsAt": "2026-10-23T00:00:00Z",
      "priority": -1,
      "source": {
        "kind": "discord",
        "channel": "duyurular",
        "url": "https://discord.com/channels/480094926164590593/480099230275600394/1300000000000000004"
      }
    }
  ],
  "status": {
    "level": "outage",
    "title": "Bazı hizmetlerde sorun var",
    "message": "Şu an erişilemiyor: Survival Zephyr",
    "services": [{ "name": "Survival Zephyr", "state": "down" }],
    "url": "https://status.projects.gg",
    "updatedAt": "2026-10-16T08:59:00Z",
    "expiresAt": "2026-10-16T09:14:00Z"
  }
}
```

- `items[]`: the shape and rules of `NewsFeed.items[]` plus `source`; `cover.path` is relative
  to the feed mirror. Ids are `discord-<messageId>` and edits keep them. `pinned` is never set
  by the bot; clients ignore it.
- `events[]`: the shape of `LauncherConfig.events[]` with `endsAt` optional, plus `newsId` (the
  item the event came from) and `source`. An event without `endsAt` is live for 3 hours after
  `startsAt` and is shown without time left; a bot that knows the end writes `endsAt`.
  `priority` (optional integer, default 0) works as for config events: above, the week-long
  "Yeni oyuncu haftası" has `-1`, so any other live event leads the card over it, even one
  that started before it. `join` (optional boolean, default `false`) works as for config
  events. The bot does not write it yet; an admin marks a Discord event as on the server through
  a Studio copy ("Sunucuda", [Studio overrides](#studio-overrides)), and a bot that learns it
  later only has to add the field.
- `source`: `{ kind, channel?, url? }`: `kind` is `discord` (unknown kinds are tolerated),
  `channel` a display name, `url` the original message (`https://` only).
- `sequence` strictly increases (`max(previous + 1, unix seconds)`). The feed is a full
  snapshot: a newer feed without an item means it is gone (deleted on Discord or hidden by an
  admin).
- `status` (optional): a short-lived notice about an active problem on the server's status
  page ([Status notice](#status-notice)); missing while everything works.
- `announcement` (optional): the announcement on the server's status page, any type, for the
  website ([Announcement](#announcement)); launchers ignore it. Missing while there is none.
- `minecraft` (optional): Minecraft's own updates, summarized by the bot from Mojang's public
  launcher content ([Minecraft news](#minecraft-news)). A separate array, so launchers that do not
  know it never show these entries as Projects news; they only fill places Projects news leaves
  empty. Missing when there are none.

Client rules:

1. No request and nothing shown while `newsFeed` is missing or disabled (a cached feed is
   deleted).
2. Mirrors are tried in order. `feed.json` is requested with the mirror's last `ETag`
   (`304` = unchanged, no signature download). On a signature mismatch both files are fetched
   once more with `?t=<ms>`, then the next mirror is tried. The key must be in `newsFeed.keys`.
3. Whole-feed rules; breaking one keeps the cached feed: `feed.json` at most 512 KB and
   `.sig` at most 16 KB, a supported `schema`, at most 50 items and 20 events, and a `sequence`
   greater than the cached feed's (equal only with identical bytes).
4. Entry rules; breaking one affects only that entry. Dropped: an entry that does not parse
   (also an event whose `priority` is not an integer or whose `join` is not a boolean),
   an id that is not 1–64 characters from `[A-Za-z0-9._-]`, a repeated id (the first wins), an
   empty title, more than 120 characters of title, 300 of summary or 8 000 of body (characters
   are Unicode scalar values), an event with `endsAt <= startsAt`. Removed field: a cover that
   is not `kind: image` of 1 byte to 2 MB with a valid path and SHA-256 (posters are ignored), a
   `cta` without a label and exactly one target (a safe link or a news id), an event `url` that
   is not a safe link, a `source.url` that is not `https://`, a `newsId` naming no item of the
   feed. `status` has its own rules ([Status notice](#status-notice)); breaking them drops only
   the notice. `minecraft` has its own rules ([Minecraft news](#minecraft-news)); breaking them
   drops only that entry (or, for the array itself, only the array).
5. Safe links are `https://` URLs with a host and no credentials, and `projects://` deep links.
   Other links in `body` are shown as plain text; images in a feed `body` are not loaded.
6. Covers are fetched only from the feed mirrors (the one that served the feed first), read up
   to their declared size and kept only when size and SHA-256 match.
7. The cached feed is verified again against the current `newsFeed.keys` whenever it is read:
   removing a key also drops what it signed, including its `sequence` floor.
8. A feed failure never breaks the home screen: the cached feed, or Studio's content alone, is
   shown.

Home screen (Studio always wins):

- News column: Studio's visible news plus the feed's visible items published at most
  `maxAgeDays` ago whose id Studio does not publish. A Studio item hides the feed item with its
  id even while it is not visible itself (`hidden`, scheduled or expired). Order as for
  `NewsFeed` (pinned Studio items in their `pinOrder`, then newest; feed items are never
  pinned).
- Patch notes box: the newest visible item (by `publishedAt`, then id) with
  `category: patchNotes` from either source; pinning does not change it. Without one, the
  official pack's changelog.
- Event card: config and feed events merged. Hidden config events are left out, and a feed
  event whose id a config event uses (hidden or not) is ignored. Which event the card shows:
  [Event card](#event-card). An event's `newsId` (config or feed) opens that article while it
  is on the home screen.
- Status notice: shown where the maintenance notice goes, only while no maintenance notice is
  active ([Status notice](#status-notice)).
- Minecraft news: only in the places the news above leaves empty, never in the hero, the patch
  notes box or the event card ([Minecraft news](#minecraft-news)).

### Event card

An event is live while `startsAt <= now < end` (`end` is `endsAt`, or `startsAt` + 3 hours for
a feed event without one), upcoming before that and gone after it. The card orders the events
that are not gone and shows the first:

1. Live events before upcoming ones.
2. Live events: the higher `priority` first, then the later `startsAt`. A short event that
   starts during a long one overlays it while it runs; when it ends, the long one is back.
   Raising the long one's priority keeps it in front; lowering an event's priority makes it
   yield to every other live event.
3. Upcoming events: the sooner `startsAt` first, then the higher `priority`.
4. Ties: config before feed, then the smaller id.

A live event shows a countdown to its end (an open-ended feed event shows when it started
instead), an upcoming one a countdown to its start. Launchers apply the rule again whenever an
event starts or ends, so the card changes on time without a refresh, and list the other live
and upcoming events behind the card.

"Katıl" (`join: true`, config or feed event): while the event on the card is live, the card
offers "Katıl". It starts the official Projects instance (created first if the player has none)
and joins the server the instance joins by itself (`play.projects.gg`), whatever the player's
auto-join setting, exactly like "Katıl" in the friends list: the usual launch with its account
and AFK questions, and nothing while another game is being prepared or played (one game at a
time). Upcoming events never offer it (the reminder bell is there instead), and the event
never starts the game by itself. Without `join` the card looks as before.

### Status notice

`status` tells players about a problem on the server's status page while it lasts: services
that are down or reachable only in part, or an announcement posted on the status page, whatever
its type (info, neutral, positive, warning, critical; any type since SITEANN2, 20 November 2026).
It also carries a maintenance posted on the status page, upcoming or under way, until its window
ends. The bot
writes it only while there is such a problem or post (example in
[News feed (Discord bot)](#news-feed-discord-bot)).

| Field | Rule |
| --- | --- |
| `level` | `outage` (services down), `degraded` (services reachable only in part) or `notice` (an announcement of any type or a maintenance posted on the status page). Missing or unknown: `notice`. |
| `title` | Required, 1–80 characters, not blank. |
| `message` | Optional, at most 200 characters; default empty. |
| `services` | Optional, at most 20 `{ name, state }`: `name` 1–64 characters, not blank; `state` `down` or `degraded` (unknown: `unknown`). |
| `url` | Optional: the status page, an `https://` URL with a host and no credentials. |
| `updatedAt` | Required: when the bot last confirmed the notice. |
| `expiresAt` | Required: after `updatedAt`, at most 15 minutes after it. |

- Characters are Unicode scalar values. Texts are plain (no Markdown), short and in the players'
  language; the bot writes them.
- Unknown fields are ignored here as everywhere. A `status` that breaks a rule of the table
  (wrong type, missing or blank title, a limit exceeded, a bad expiry) is ignored on its own: the
  rest of the feed is used as usual. A `url` that is not `https://` is removed and the notice
  kept.
- Clients show the notice only while `now < expiresAt`; an expired one is ignored, also in a
  cached feed, so a bot that stops leaves no stale notice behind. While the problem lasts, the
  bot publishes the notice again before it expires (new `updatedAt` and `expiresAt`, a new
  `sequence`); when the problem is over, it publishes the feed without `status`. It publishes
  only on a change or to renew the notice, debounced.
- A maintenance post is a `notice`: its own title and its time window in the message
  ("24 Ekim Cumartesi 00:01–03:00. …", while it runs "Şu an sürüyor: …"). It announces planned
  work; it is not a sign that anything is unavailable. Its `expiresAt` never passes the end of
  the window, so clients drop it on time without a new feed, and the bot leaves it out afterwards
  even while the post stays on the page. During the window, services the post affects that are
  down or degraded may be listed in its `services` instead of an `outage`. Services the status
  page has in maintenance mode are never reported as down.
- Order: services down or degraded first, then a maintenance post, then any other announcement
  (any type counts: its title, the first paragraph of its text and the status page link). Only
  one notice at a time.
- Studio's maintenance notice (`LauncherConfig.maintenance`) wins: while it is active, the status
  notice is not shown. The status notice is information only: it never blocks or turns off
  anything (playing, joining, direct connect, mod sync, AFK). Launchers show `title`, `message`
  and a link to `url`; `services` is for readers that list the services.

### Announcement

`announcement` carries the announcement posted on the server's status page, whatever its type,
for the website. Optional and additive: the bot writes it only while an announcement is on the
status page (its title or text is not empty); launchers currently ignore it (unknown fields are
ignored), and it changes nothing in `status`. A maintenance post whose window is over is left
out even while it stays on the page (the same rule as in `status`), and its `expiresAt` never
passes the end of the window. Example in the bot's `docs/launcher-feed.md`
("Announcement block").

| Field | Rule |
| --- | --- |
| `type` | `info`, `warning`, `critical`, `positive` or `neutral` (the status page's announcement type). Unknown: `info`. |
| `title` | Required, 1–80 characters, one line, not blank. |
| `message` | Optional, at most 300 characters, one line of plain text (no HTML, no Markdown); default empty. |
| `url` | Optional: the status page, an `https://` URL with a host and no credentials. |
| `updatedAt` | Required: when the bot last confirmed the announcement. |
| `expiresAt` | Required: after `updatedAt`, at most 15 minutes after it. |

- Characters are Unicode scalar values. Texts are in the players' language; the bot writes them.
- An `announcement` that breaks a rule of the table is ignored on its own: the rest of the feed
  is used as usual. Readers show it only while `now < expiresAt`; an expired one is ignored,
  also in a cached feed. While the announcement stays on the page the bot publishes it again
  before it expires (renewed together with `status` when both are present); when it is taken
  down, the bot publishes the feed without `announcement`.
- Any announcement and a maintenance post may appear in both `status` and `announcement`
  (each with its own wording). The website shows `announcement` only when it shows no status notice; the
  status notice wins.

### Minecraft news

`minecraft` carries Minecraft's own updates so the home screen is not empty when the server has
little news. The bot reads Mojang's public launcher content (Java Edition patch notes), writes a
short summary in the players' language in its own words, and links the official article. The
entries live in their own array: launchers that do not know it ignore it, so they never appear as
Projects news, and launchers that know it only put them where Projects news leaves room.

<!-- example: BotFeed -->
```json
{
  "schema": 1,
  "sequence": 1792310400,
  "generatedAt": "2026-10-18T10:00:00Z",
  "items": [],
  "events": [],
  "minecraft": [
    {
      "id": "minecraft-26.3",
      "version": "26.3",
      "kind": "release",
      "title": "Minecraft 26.3 çıktı: Wilderness Bound",
      "summary": "Dappled Forest biyomu, kavak ağaçları ve terk edilmiş kamplar Java sürümüne geldi.",
      "body": "Keşif temalı yeni oyun güncellemesi Java sürümünde.\n\n## Öne çıkanlar\n\n- **Dappled Forest** biyomu ve üç renk yapraklı **Poplar** ağaçları\n- **Abandoned Camp** yapıları ve yeni kâşif haritaları\n- Kamp için **Cushion** ve **Straw Bed**",
      "cover": {
        "path": "media/6d1c0f8b2a4e93c7d5b1f0a8e2c4d6b8f0a2c4e6d8b0f2a4c6e8d0b2f4a6c8e0.webp",
        "sha256": "6d1c0f8b2a4e93c7d5b1f0a8e2c4d6b8f0a2c4e6d8b0f2a4c6e8d0b2f4a6c8e0",
        "size": 84211,
        "kind": "image",
        "width": 1280,
        "height": 720,
        "blurhash": "LKO2?U%2Tw=w]~RBVZRi};RPxuwH"
      },
      "publishedAt": "2026-09-15T11:23:02Z",
      "expiresAt": "2026-10-30T11:23:02Z",
      "source": {
        "kind": "minecraft",
        "url": "https://www.minecraft.net/article/minecraft-java-edition-26-3"
      },
      "translations": {
        "en": {
          "title": "Minecraft 26.3 is out: Wilderness Bound",
          "summary": "The Dappled Forest biome, Poplar trees and abandoned camps arrive in Java Edition.",
          "body": "A new exploration game drop is out in Java Edition.\n\n## Highlights\n\n- The **Dappled Forest** biome with **Poplar** trees in three leaf colours\n- **Abandoned Camp** structures and new explorer maps\n- **Cushions** and **Straw Beds** for your camp"
        }
      }
    }
  ]
}
```

| Field | Rule |
| --- | --- |
| `id` | Required: `minecraft-` followed by `version`; at most 64 characters from `[A-Za-z0-9._-]`; unique in the array. |
| `version` | Required: Mojang's version id (`26.3`, `26.1.2`, `26.4-snapshot-4`), 1–40 characters from `[A-Za-z0-9._-]`. |
| `kind` | `release`, or `snapshot` for snapshots, pre-releases and release candidates. Missing or unknown: `snapshot`. |
| `title`, `summary`, `body` | As in `items[]`: title required, not blank, at most 120 characters; summary at most 300; body Markdown, at most 8 000. Written in the feed's language (Turkish). |
| `cover` | Optional: a `MediaRef` relative to the feed mirror, with the rules of item covers. |
| `publishedAt` | Required: when Mojang released the version. |
| `expiresAt` | Required: after `publishedAt` and at most 90 days after it. |
| `source` | Required: `{ "kind": "minecraft", "url" }`; `url` is the official article, an `https://` URL whose host is `minecraft.net` or `www.minecraft.net`. |
| `translations` | Optional: texts in other languages by language code; today only `en`: `{ "title", "summary"?, "body"? }`, each with the limits of the field it replaces. |

Rules (characters are Unicode scalar values; unknown fields are ignored as everywhere):

1. The array: missing means none. Not an array, or more than 10 entries: ignored as a whole; the
   rest of the feed is used. Entries do not count toward the 50 items.
2. An entry is dropped when it does not parse, its `id` breaks the rule above or repeats one
   before it, `version` is missing or invalid, the title breaks its rules, the summary or body is
   too long, `publishedAt` or `expiresAt` is missing, `expiresAt` is not after `publishedAt` or
   more than 90 days after it, or `source.url` is missing or not an `https://` URL on
   `minecraft.net` (the attribution link is part of the entry). A cover that breaks the item
   cover rules is removed. A translation that breaks its limits, or is not an object, is ignored
   for its language only. `category`, `tags`, `author`, `cta`, `pinned` and `featured` are never
   written by the bot; clients ignore them.
3. Links in `body` follow the item rules (only `https://` and `projects://` are clickable); the
   bot writes none: the article is linked through `source.url`.
4. Visible while `publishedAt <= now < expiresAt` and `publishedAt` is at most `maxAgeDays` ago.
   A Studio news item with the same id hides the entry, even while that item is not visible
   itself (Studio wins, as for `items[]`; [Studio overrides](#studio-overrides)).
5. Order among themselves: the newer `publishedAt` first, then the smaller id.
6. Language: the base texts are Turkish. A launcher whose interface language is English shows
   `translations.en` when it has one; a missing `summary` or `body` there falls back to the base
   text.
7. Covers of `minecraft[]` entries are feed covers: fetched from the feed mirrors, verified by size
   and SHA-256 and cached like item covers. Without a cover the launcher shows its own art.

Where launchers show them:

- Never as the hero, in the patch notes box (they are not the server's patch notes), on the event
  card, pinned or featured. They never raise a notification, a reminder, an unread badge or a
  "new" dot, and they do not move the "seen" mark of Projects news.
- **Desktop home news column:** the rows Projects news fills come first (Studio's and the feed's
  news minus the hero's article and the patch notes box's, at most 4 rows). Only rows left empty
  get Minecraft entries, in their order. With no Projects news and no patch notes, Minecraft rows
  take the place of the "no news" line.
- **News page ("Tüm haberler"):** every Projects news item first (the large first card is always
  Projects news while there is any), then the Minecraft entries under a "Minecraft" heading. A
  "Minecraft" filter shows only them; the category filters never show them.
- **Mobile Projects card:** the story is the latest Projects story; only when there is none, the
  first Minecraft entry. The news list orders them as the desktop news page does.
- Label: "Minecraft" in place of the category. The reader names the source ("minecraft.net") and
  links `source.url` ("minecraft.net'te oku"), opened in the system browser (`https://` only),
  never with "Discord'da aç".

What the bot publishes (informative): Java Edition releases for 45 days after their release, at
most 3 at a time; of several hotfixes of one game drop only the newest (26.1 and 26.1.2, not
26.1.1); snapshots only when the owner turns them on. Admins hide an entry from Discord (the
notice in the review channel, `/launcher kaldır`) or through the bot's API; a hidden entry is
simply missing from the next feed. Studio hides one with its own signed content instead
([Studio overrides](#studio-overrides)): the entry stays in the feed and launchers leave it out.
ProBot: `discord-bot/docs/launcher-feed.md` → "Minecraft news".

### Studio overrides

Studio controls the bot's items and events without the bot's key, through its own signed
content and the "Studio wins" rule:

- **Edit:** Studio publishes its own `NewsItem` (or `EventCountdown`) with the feed entry's id,
  filled from the feed entry; launchers show Studio's copy in its place. A copy may be pinned
  and ordered like any Studio item; an event copy carries its own `priority` and `join`. Its
  cover, if any, is re-hosted on the content mirrors.
- **Hide:** Studio publishes an entry with the feed entry's id and `hidden: true` (news items
  also get `expiresAt` = `publishedAt`, see [News](#news)). Hidden items carry no cover.
- **Undo:** Studio stops publishing the entry; the feed entry shows again.
- The same works for a `minecraft[]` entry by its id ([Minecraft news](#minecraft-news)). Studio
  only hides these: its hidden item carries the entry's id, title and `publishedAt` (as
  `expiresAt` too), `category: update` and no text or cover; launchers that know `minecraft`
  leave the entry out, readers that do not never show either. A Studio copy of one (an item with
  the id that is not hidden) would be an ordinary Studio news item: it shows as Projects news.
- `feedOverride: { fingerprint, sourceUrl? }` on the Studio entry records which feed entry it
  replaced or hid: `fingerprint` is Studio's digest of the feed entry's content when the admin
  took it over (an opaque string; Studio compares it with the current feed entry to report that
  the original changed since; for a `minecraft[]` entry it covers the texts, the English texts,
  the cover and `publishedAt`, so a new `expiresAt` is no change), `sourceUrl` the original
  message, or a `minecraft[]` entry's article. Launchers ignore the object; it is published so
  every admin (after "pull from live" or a rollback) sees the same.

## Modpacks

A pack manifest is a Modrinth `.mrpack` index (`modrinth.index.json`, `formatVersion: 1`) plus
a top-level `projects` object that other launchers ignore; Studio can export a real `.mrpack`.

<!-- example: PackManifest -->
```json
{
  "formatVersion": 1,
  "game": "minecraft",
  "versionId": "2.3.0",
  "name": "Projects",
  "summary": "Resmî Projects mod paketi",
  "files": [
    {
      "path": "mods/fabric-api-0.116.6+1.21.1.jar",
      "hashes": {
        "sha1": "c4a6b98922058d3b769e3f702b75863b87652188",
        "sha512": "ab6230d9ffd0f1270f30734e9722b191fd5313c446e47ddb1f0ea7db27141672f3052967a98700b1a97b3e41c8e5cd4664733dbdcb079c0eb400399cf3978d43"
      },
      "env": { "client": "required", "server": "required" },
      "downloads": ["https://cdn.modrinth.com/data/P7dR8mSH/versions/9YVrKY0Z/fabric-api-0.116.6%2B1.21.1.jar"],
      "fileSize": 2306867
    },
    {
      "path": "mods/sodium-fabric-0.6.0+mc1.21.1.jar",
      "hashes": {
        "sha1": "6f07dc1d0a287f925d7672e6884d85ceb3f339ed",
        "sha512": "961b4af816284b41547aaff17bef5eae144f4a29dafa7b1819100e0e8deb93bea53946b38c579ba6a74162f3bdbc5adc672d4ec52425971d3072c37e18430fc0"
      },
      "env": { "client": "required", "server": "unsupported" },
      "downloads": ["https://cdn.modrinth.com/data/AANobbMI/versions/u1OEbNKx/sodium-fabric-0.6.0%2Bmc1.21.1.jar"],
      "fileSize": 1048576
    },
    {
      "path": "mods/iris-fabric-1.8.8+mc1.21.1.jar",
      "hashes": {
        "sha1": "b1139bd80274fe91463135b45776c0ac3da2eb5a",
        "sha512": "9ff15fbfb264d3043feb3f634f2cab8e19789a14b3934058d50306cffca8ffc87d26c82748e734640441e658786f0e67316addc8f6b74d5adf9bac65f1128601"
      },
      "env": { "client": "required", "server": "unsupported" },
      "downloads": ["https://cdn.modrinth.com/data/YL57xq9U/versions/kuOV4Ece/iris-fabric-1.8.8%2Bmc1.21.1.jar"],
      "fileSize": 3145728
    },
    {
      "path": "options.txt",
      "hashes": {
        "sha1": "513f8de9259fe7658fe14d1352c54ccf070e911f",
        "sha512": "434f88686f2ea6e9275c85fd552a1695baf58a6813ac6be1fb2e5099e1a77e90d7e0958586bd2ffc9dcfbe8cc23a1c02138bbebbd696ab6bdcad772f958dd052"
      },
      "downloads": [
        "https://cdn.projects.gg/v1/files/513f8de9259fe7658fe14d1352c54ccf070e911f",
        "https://raw.githubusercontent.com/projects-gg/launcher-content/main/v1/files/513f8de9259fe7658fe14d1352c54ccf070e911f"
      ],
      "fileSize": 2048
    },
    {
      "path": "shaderpacks/ComplementaryReimagined_r5.4.zip",
      "hashes": {
        "sha1": "68477749788526fe4e350828be11ee864ef26548",
        "sha512": "0242486e42dc14d08c974057aca55ade8f19c6994fdb66c19badff7be787f8ebffcf9a5d3684318556479a7faaf89761ca25042fca6c6f7282fbb5c76b612ba6"
      },
      "env": { "client": "optional", "server": "unsupported" },
      "downloads": ["https://cdn.modrinth.com/data/HVnmMxH1/versions/xT4e9w1L/ComplementaryReimagined_r5.4.zip"],
      "fileSize": 7340032
    }
  ],
  "dependencies": { "minecraft": "1.21.1", "fabric-loader": "0.16.9" },
  "projects": {
    "packId": "projects",
    "family": "projects",
    "changelog": "## 2.3.0\n\n- Sodium 0.6\n- Yeni shader paketi (isteğe bağlı)",
    "items": [
      {
        "id": "P7dR8mSH",
        "path": "mods/fabric-api-0.116.6+1.21.1.jar",
        "title": "Fabric API",
        "category": "library",
        "modrinth": { "projectId": "P7dR8mSH", "versionId": "9YVrKY0Z" },
        "library": true
      },
      {
        "id": "AANobbMI",
        "path": "mods/sodium-fabric-0.6.0+mc1.21.1.jar",
        "title": "Sodium",
        "summary": "Daha yüksek FPS, daha akıcı oyun.",
        "category": "performance",
        "iconUrl": "https://cdn.modrinth.com/data/AANobbMI/icon.png",
        "pageUrl": "https://modrinth.com/project/AANobbMI",
        "modrinth": { "projectId": "AANobbMI", "versionId": "u1OEbNKx" },
        "defaultEnabled": true,
        "requires": ["P7dR8mSH"]
      },
      {
        "id": "YL57xq9U",
        "path": "mods/iris-fabric-1.8.8+mc1.21.1.jar",
        "title": "Iris",
        "summary": "Shader paketlerini çalıştırır.",
        "category": "visual",
        "modrinth": { "projectId": "YL57xq9U", "versionId": "kuOV4Ece" },
        "defaultEnabled": false,
        "requires": ["AANobbMI"]
      },
      {
        "id": "HVnmMxH1",
        "path": "shaderpacks/ComplementaryReimagined_r5.4.zip",
        "title": "Complementary Reimagined",
        "summary": "Gerçekçi ışık ve gölgeler; güçlü bir ekran kartı ister.",
        "category": "visual",
        "modrinth": { "projectId": "HVnmMxH1", "versionId": "xT4e9w1L" },
        "defaultEnabled": false,
        "requires": ["YL57xq9U"]
      }
    ],
    "optionalGroups": [
      {
        "id": "shaders",
        "name": "Shader paketi",
        "description": "Güçlü ekran kartları için gölgelendiriciler.",
        "defaultEnabled": false,
        "files": ["mods/iris-fabric-1.8.8+mc1.21.1.jar", "shaderpacks/ComplementaryReimagined_r5.4.zip"]
      }
    ],
    "configPolicy": {
      "default": "overwrite",
      "rules": [
        { "glob": "options.txt", "policy": "ifMissing" },
        { "glob": "config/**", "policy": "preserveUserChanges" }
      ]
    },
    "servers": [{ "name": "Projects", "address": "play.projects.gg" }],
    "recommendedMemoryMb": 4096,
    "minLauncherVersion": "2.0.0"
  }
}
```

- `dependencies`: `minecraft` plus at most one of `fabric-loader`, `quilt-loader`, `forge`,
  `neoforge` (mrpack spelling).
- `files[].downloads`: absolute HTTP(S) URLs tried in order. Files we host are uploaded to
  `files/<sha1>` and listed with both the R2 and the GitHub URL. Clients verify SHA-512 when
  present, otherwise SHA-1, and the size.
- `env.client`: `required` (default) | `optional` | `unsupported` (server-only, never installed
  on clients). Optional files that are in neither an item nor a group are installed.
- `projects.family`: the pack family (see [Pack families](#pack-families)); defaults to
  `packId`. Same id rules as in the index.
- `projects.items`: the mod center's catalog. **Every item is optional**: the client installs
  an item's file only when the player selected the item or an enabled item requires it (see
  [Sync semantics](#sync-semantics-and-pack-state)). Files no item covers (configs,
  `options.txt`, …) behave as before. A manifest without `items` behaves exactly as before.
  - `id`: stable id, 1–64 characters from `[A-Za-z0-9._-]`. Studio uses the Modrinth project
    id (or a slug for our own files). Choices are keyed by it, so a new file name for the same
    mod keeps the player's choice.
  - `path`: the `files[]` entry the item installs (one item per file).
  - `title`, `summary` (optional): shown in the mod center.
  - `category`: `performance | visual | interface | gameplay | library | other` (default and
    unknown values: `other`); display only.
  - `iconUrl` (optional): `https://` image. `modrinth` (optional): `{ projectId, versionId }`.
  - `pageUrl` (optional): the mod's official page, `https://`, which the mod center opens in the
    browser. Studio writes the Modrinth project page (`https://modrinth.com/project/<id>`) for
    items with a Modrinth reference unless the editor set another page; files we host get theirs
    by hand (authors' terms may require a link to their page). Clients without the field ignore
    it.
  - `defaultEnabled` (default `true`): selected on a brand-new install only.
  - `requires` (default `[]`): ids of items installed together with this one.
  - `library` (default `false`): dependency only; installed exactly when an enabled item
    requires it and never offered as a choice. Studio gives libraries `category: library`.
  - Rules (a manifest that breaks them is refused): unique ids; `path` exists in `files` and
    is not `unsupported` on the client; no two items share a path; `title` is not blank;
    `iconUrl` and `pageUrl` are HTTPS; `requires` names existing items and has no cycles.
  - The id `projects-overlay` is reserved for the in-game overlay mod (`mods/projects-overlay`
    in the launcher repository; a file Projects hosts, `category: interface`, `title` "Oyun içi
    katman", usually `requires: ["fabric-api"]`). Its choice belongs to the desktop launcher's
    setting "Oyun içi katman" (on by default), not to the mod center: the launcher installs the
    file exactly while the setting is on (an item that requires it does not switch it on), never
    lists it in the mod center or the instance's mods, never records, adopts or flags a choice for
    it, and installs it again when the player deletes the file by hand. No other field marks it:
    the id does, so older Studios keep it like any item. Clients without the setting (older
    launchers, Android) treat it as an ordinary item; the mod does nothing without the launcher's
    bridge.
  - The overlay is built per Minecraft version (one jar each for 26.1.2, 26.2, 26.3 and 26.4, every jar
    requiring exactly its version). Studio lists, in each family member's manifest (one per
    Minecraft version, see [Pack families](#pack-families)), the jar built for that version under
    the same id `projects-overlay`, at a path that names the version
    (`mods/projects-overlay-<mod version>+mc<minecraft>.jar`), uploaded like any file we host. A
    version without a jar simply has no such item: nothing is installed there and the launcher
    opens no bridge for its games. Switching an instance's version swaps the jar with the rest of
    `mods/` ([Per-version sets](#per-version-sets)): the old version's jar stays with its parked
    set and comes back with it, the new version's sync installs its own.
  - Desktop launchers from 2.0.1-beta.1.11 ship the overlay's jars themselves and put the one for
    the instance's version into every Fabric instance before its game starts, the official pack's
    and the player's own. Such a launcher never installs the `projects-overlay` item (a copy an
    older launcher installed is removed like an item switched off) and, while "Oyun içi katman" is
    on, installs the pack's Fabric API item (item id or Modrinth project `P7dR8mSH`) as if a mod
    required it, because its own jar needs it. The item stays in the pack for older launchers.
  - The ids `pSISfJ4O` (quick-pack) and `d4phKsx2` (ResourcePackCached), the mods' Modrinth
    projects, are reserved for the desktop launcher's setting "Hızlı kaynak paketi yükleme"
    (FASTPACK). Studio adds them as ordinary Modrinth items to each family member's manifest, the
    file built for that member's Minecraft version (pinned by `modrinth.versionId` and the file's
    SHA-512), with `defaultEnabled: false` and no `requires`; a member without the item gets
    nothing, and the setting says "Bu sürümde yok" there. A launcher with the setting installs
    `pSISfJ4O` exactly while the setting and `features.fastPacks` are both on and the game
    directory has no enabled jar of its own declaring (or providing) a mod for the same work:
    `quick-pack`, `fastpackload` or `packforge` (the jar the pack state records for the item is the
    pack's own copy and does not count). It never installs `d4phKsx2` (2.0.4, FASTPACK-LEAVE):
    ResourcePackCached keeps a server's pack applied after the player leaves and applies it again
    at the game's start; the copy an older launcher installed is removed like an item switched off.
    Take it out of the manifests: a launcher before 2.0.4 installs it while a manifest lists it
    (and `features.fastPacks` is on), and removes its unchanged copy once it leaves the pack, as
    any file that left the pack. Like the overlay it never
    lists them in the mod center or the instance's mods and never records, adopts or flags a choice
    for them; turning the setting or the flag off, or such a jar of the player's, removes only the
    file the pack installed. Clients without the setting (older launchers, Android) treat them as
    ordinary items, off on a new install.
- `optionalGroups` (legacy): switchable sets of `files[]` paths. A file in several groups is
  installed when any of them is enabled. The player's choice is remembered in the pack state;
  new groups start at `defaultEnabled`. Files covered by an item ignore groups; groups still
  switch the other files. A client without item support (no released desktop or Android build
  lacks it) would ignore `items` and install every file outside a disabled group, so Studio also
  lists default-off items in a default-off group, as `shaders` does above: on every build it adds
  the group `mod-center-optional` ("İsteğe bağlı modlar", `defaultEnabled: false`) with every
  item a fresh install leaves out (default-off items and libraries only they require) that none
  of the pack's own groups lists. Studio drops that group when it reads a manifest back, so the
  id is reserved.
- `configPolicy`: `rules` are checked top to bottom, first match wins, otherwise `default`.
  Policies: `overwrite` (always match the pack), `ifMissing` (install only when absent),
  `preserveUserChanges` (update only while unchanged since we installed it). Unknown policies
  behave like `preserveUserChanges`.
- Glob syntax (case-sensitive, whole path): `*` = any characters except `/`, `**` = any
  characters including `/` (`**/` also matches zero folders), `?` = one character except `/`.
  `*.txt` matches only top-level files; use `**/*.txt` for any depth.

### Key bindings at the first launch

Not part of the format yet. A pack that ships its own `options.txt` decides the keys. Otherwise
both launchers write the official pack's key bindings (`crates/pl-mc/data/key-bindings.json`, the
mods' keys moved so that nothing shares a key in normal play) into the `options.txt` they create
at the first launch, never into an existing one by themselves: an older file that still has the
clashes (`clashesWith`) gets only those lines moved, and only when the player accepts. The same
fix gives a binding marked `bindIfUnbound` (push to talk) its key while the file still leaves it
unbound and no binding that acts in normal play has that key; that alone is never offered. Studio
may take the table over later as a field of the manifest's `projects` extension, checked against
the pack's jars when it publishes.

### Path rules

`files[].path` is relative to the game directory and is rejected (the whole manifest fails)
when it is empty or longer than 512 bytes, starts with `/`, contains `\`, `:`, control
characters or `<>"|?*`, has empty, `.` or `..` components, has a component ending in `.` or
space, uses a Windows device name (`CON`, `PRN`, `AUX`, `NUL`, `COM0-9`, `LPT0-9`, also with an
extension), or starts with `.projects/`. Duplicate paths (case-insensitive) and a path that is
both a file and a folder are rejected too.

### Sync semantics and pack state

The launcher records the active set of a game directory in
`<game dir>/.projects/pack-state.json`:

<!-- example: PackState -->
```json
{
  "packId": "projects",
  "versionId": "2.3.0",
  "family": "projects",
  "minecraft": "1.21.1",
  "files": {
    "mods/fabric-api-0.116.6+1.21.1.jar": { "sha1": "c4a6b98922058d3b769e3f702b75863b87652188", "policy": "overwrite", "item": "P7dR8mSH" },
    "mods/sodium-fabric-0.6.0+mc1.21.1.jar": { "sha1": "6f07dc1d0a287f925d7672e6884d85ceb3f339ed", "policy": "overwrite", "item": "AANobbMI" },
    "mods/iris-fabric-1.8.8+mc1.21.1.jar": { "sha1": "b1139bd80274fe91463135b45776c0ac3da2eb5a", "policy": "overwrite", "item": "YL57xq9U", "disabled": true },
    "options.txt": { "sha1": "513f8de9259fe7658fe14d1352c54ccf070e911f", "policy": "ifMissing" }
  },
  "groups": { "shaders": false },
  "items": { "AANobbMI": true, "HVnmMxH1": false, "YL57xq9U": false },
  "seenItems": ["AANobbMI", "HVnmMxH1", "P7dR8mSH", "YL57xq9U"],
  "manual": { "YL57xq9U": "disabled" },
  "overrides": {
    "P7dR8mSH": {
      "path": "mods/fabric-api-0.117.0+1.21.1.jar",
      "sha1": "0f1e2d3c4b5a69788796a5b4c3d2e1f00f1e2d3c",
      "size": 2310144,
      "url": "https://cdn.modrinth.com/data/P7dR8mSH/versions/Xk3dq9Ab/fabric-api-0.117.0%2B1.21.1.jar",
      "versionId": "Xk3dq9Ab",
      "versionNumber": "0.117.0+1.21.1",
      "published": "2026-11-02T09:30:00Z",
      "packSha1": "c4a6b98922058d3b769e3f702b75863b87652188",
      "reason": "needed",
      "neededBy": ["Bobby"]
    }
  },
  "itemMods": { "AANobbMI": ["sodium"], "P7dR8mSH": ["fabric-api"] }
}
```

- `files`: path → the file as we installed it (`sha1`, `policy`, and `item` when an item
  installed it). Only files listed here are ever deleted or updated as "ours". `disabled`
  (default `false`): the player switched the item off by renaming the file, which sits at
  `<path>.disabled` and is kept while the item is off. `modified` (default `false`): at the
  last sync the file was not the one we installed (the player replaced it).
- `family`, `minecraft`: the set this state describes (empty in states written before
  families).
- `groups`: legacy group choices. `items`: the player's choices by item id. `seenItems`: the
  item ids the player has been shown. `manual`: item id → the manual change a sync adopted
  (`removed`, `disabled`, `enabled`) that the player has not confirmed in the mod center yet.
  All of them are optional.
- `overrides` (PACK-EDIT, desktop): item id → the player's own version of the item: a Modrinth
  version the player picked ("Sürümü Değiştir", `reason: chosen`) or one the launcher picked
  because a mod of the player's needs a newer one (`reason: needed`, `neededBy` names those
  mods). The sync installs the override's file (`path` directly under `mods/`, a `.jar`; `sha1`,
  optional `sha512`, `size`; `url` on `https://cdn.modrinth.com/` only) in place of the item's file,
  records it under the item, deletes the item's own file while unchanged, and never puts the
  pack's file back; a repair keeps it too. An override that breaks these rules, takes another
  manifest file's path, or whose item left the pack (or is a launcher setting's) is ignored and
  dropped. A selection's `revert` ("Paketin Sürümüne Dön") drops it and brings the pack's file
  back. `packSha1` is the pack's file for the item when the override was made or last compared:
  once the manifest has another file there, the launcher compares Modrinth's publish dates of the
  pack's version and the override's (`published`) and drops the override when the pack's is not
  older (the player follows the pack again); otherwise it keeps it and remembers the new
  `packSha1`. Overrides belong to their version's set (parked and restored with it, never carried
  to another version).
- `itemMods` (desktop): item id → the mod ids (top level and provided) its jar declares, learned
  whenever a sync finds the item's file on disk. A jar in `mods/` that the pack did not install
  (no record) and that is no override's file **stands in** for every item whose mod ids it
  declares or provides (Fabric API's item is known as `fabric-api` before anything is learned):
  the item's file is not installed, a copy the pack installed goes while unchanged, a missing pack
  file is not taken for the player's removal, and the item comes back once the jar goes. Items a
  launcher setting owns are left to it. Learned ids carry over to a version's first visit.
- `leftJarsChecked` (desktop, omitted while `false`): the mods folder was asked once for jars that a
  broken-off update of a launcher up to 2.2.19 left without a record. Such a jar (by pack, content,
  name and age: `crates/pl-content/src/left_jars.txt`) gets its record and follows the pack again;
  the same file put there later is the player's.
- `<game dir>/.projects/arriving.json` (desktop) is there only while a sync moves its files: pack id
  → path → the record it is about to save. After a sync that was closed before it saved the state,
  the next one gives those files their records.

Which items are installed (the mod center rules):

1. A fresh set has neither `items` nor `seenItems` (a new install, or a set created before the
   pack had items). It selects every item whose file the pack already installed (recorded in
   `files`, by `item` or by path) and otherwise follows `defaultEnabled`. Those choices are
   recorded and every item counts as seen.
2. After that, recorded choices win, also when Studio later changes `defaultEnabled`. An item
   without a recorded choice was added to the pack later: it stays off for this player and is
   *new* (not in `seenItems`) until the player confirms the mod center. Nothing new is
   installed automatically.
3. Changes the player made in the game directory are adopted, never fought (see below).
   Adopted choices rank below an explicit selection and above the recorded choices.
4. Confirming the mod center (applying a selection, even an unchanged one) records the
   choices the player made, adds every item of the manifest to `seenItems` and clears
   `manual`. Background syncs (before a launch) never change choices or `seenItems` except on
   a fresh set and by adopting manual changes.
5. Installed are the selected items plus, transitively, everything they `require`. A required
   item is installed even when the player switched it off (the mod center shows which enabled
   items need it). Libraries are installed exactly when an enabled item requires them and are
   never choices. Selections for libraries or unknown ids are ignored.
6. Choices follow the item id: when an item's file gets a new name, the new file is downloaded
   and the old one (recorded with the same `item`) is deleted, which counts as one update.
   Choices of items that left the pack are kept and apply again if the item comes back.

Manual changes. For an item whose file the last sync installed (a record exists), a sync
without an explicit choice for the item looks at the disk first:

| Record | On disk | Adopted |
| --- | --- | --- |
| enabled | file at its path | nothing |
| enabled | only `<path>.disabled` | switched off (`manual: disabled`); the disabled copy is kept and recorded with `disabled: true` |
| enabled | neither | switched off (`manual: removed`); nothing is downloaded |
| `disabled: true` | file at its path | switched on (`manual: enabled`) |
| `disabled: true` | only `<path>.disabled` | nothing (stays off, copy kept) |

An item switched off this way still comes back when an enabled item requires it (a deleted file
is downloaded, a disabled copy with the pack's hash is renamed back) and the mod center says
which items need it. When the mods folder is gone, or at least three pack mods and more than
half of them disappeared at once, the folder counts as wiped instead: nothing is adopted and
the selection is installed again (the client says so). A jar the player replaced is never
overwritten: under `mods/` an `overwrite` policy acts like `preserveUserChanges`, the record
keeps the hash we installed and gets `modified: true`, and the mod center offers to bring the
pack's file back (a selection's `revert` list: those items are planned like a repair). Jars the
player added are never touched and are listed as the player's own mods.

For every file the client should have (not `unsupported`; items: installed per the rules
above; other files: not in a disabled group):

| On disk | Policy | Action |
| --- | --- | --- |
| missing, `<path>.disabled` exists, not an item | any | keep disabled |
| missing, `<path>.disabled` exists with the manifest's SHA-1, item | any | rename back |
| missing, `<path>.disabled` exists with another SHA-1, item | any | download; delete the disabled copy if it has the recorded SHA-1 |
| missing | any | download |
| same SHA-1 as the manifest | any | unchanged |
| different | `overwrite` (not under `mods/`) | download (replace) |
| different | `ifMissing` | keep |
| different, equals the SHA-1 we recorded | `preserveUserChanges`, `overwrite` under `mods/` | download (update) |
| different, changed by the player or never ours | `preserveUserChanges`, `overwrite` under `mods/` | keep |
| unreadable, or a folder where the file belongs | any | keep (reported as an issue) |

Files recorded in the state but no longer wanted (removed from the manifest, item switched off,
group disabled, now `unsupported`) are deleted only while their SHA-1 still equals the recorded
one (also as `<path>.disabled`); changed files are kept. An item that is still in the pack but
off keeps the disabled copy the player made of it. Files that never appeared in the state (mods
the player added) are never touched. "Repair" treats every policy as `overwrite`. Downloads
happen first (verified, atomic); renames, deletions and the new state follow only when all
downloads succeeded. A rename or deletion that fails (the file is open somewhere) does not stop
the sync: the file stays, its record is kept and the next sync tries again. Files that cannot be
read never stop a sync or a launch either; they are left alone and reported. A plan that changes
no file but changes the state (new choices, new version, adopted changes) is still applied, so
choices are never lost.

Mod settings (not part of the format). When a sync puts a mod item in place (a file downloaded
where there was none, or a disabled copy renamed back; not an update) and that mod's settings
file does not exist yet, the desktop launcher writes it right after the sync, before any launch,
with the few values the server and the pack need (`crates/pl-mc/data/mod-configs.json`, keyed by
the item's Modrinth project, else its id; for example Chest Tracker's container names off,
because the server's menus draw their pictures with resource pack glyphs in the title and
Chest Tracker would draw that title above the block a menu was opened at). A file that exists
is never touched (the player's, the mod's own, or one the pack itself installs). The Android app
does not write these files: a pack that must reach it with a setting carries the settings file
itself (`ifMissing`).

Dry run ("Uygula"): planning with the pending selection gives the counts per category to add,
update and remove, the bytes to download and the bytes to delete; nothing changes on disk
until the plan is applied. An item's old file replaced by its new one counts as an update.

### Per-version sets

Every instance (the official pack's and any other) keeps one set per Minecraft version: its
`mods/` and `config/` folders and, for pack instances, its pack state. When the player moves
the instance to another version and later comes back, that version's mods, mod settings and
choices return exactly. Resource packs, shader packs, `options.txt`, worlds, `servers.dat` and
screenshots stay shared by all versions. Layout inside the game directory:

```text
.projects/set.json                               the active set's metadata
.projects/pack-state.json                        the active set's pack state
.projects/versions/<minecraft>/set.json          a parked set's metadata
.projects/versions/<minecraft>/pack-state.json   its pack state (pack instances)
.projects/versions/<minecraft>/mods/             its mods folder
.projects/versions/<minecraft>/config/           its config folder
.projects/version-switch.json                    the journal of a switch in progress
```

`<minecraft>` keeps `[A-Za-z0-9._-]`; other characters become `_` (names the path rules
refuse are hex-encoded with a `_` prefix). `set.json` (`minecraft`, `loader`, `loaderVersion`,
`packId`, `lastPlayedAt`, `parkedAt`, `sizeBytes`, `seeded`; all but `minecraft` optional)
records when the set was last played and how big it was when parked, for cleanup suggestions.
A set folder with `seeded: true` was prepared before the first visit (the player moved own mods
into it).

Moving from version A to version B:

1. Refused while the game uses the folders. A journal is written before anything moves; each
   step below is recorded before it runs and is safe to repeat, so a switch interrupted by a
   crash or a power cut is finished on the next start. Nothing is deleted on the way: a folder
   in the way is moved aside into A's parked folder.
2. Split the pack state: A's parked state keeps A's records under `mods/` and `config/` and
   A's choices. Returning to B, the new active state takes B's records under those folders, A's
   records elsewhere (those files stay in place) and B's choices. On the first visit the choices
   carry over (`items`, `seenItems`, `groups`): items B's pack offers that A's set never saw are
   new and stay off unless an enabled item requires them; the records under `config/` carry
   over too, because `config/` is copied.
3. Park: move A's `mods/` and `config/` into A's parked folder.
4. Restore: returning, move B's parked folders back. On the first visit, copy A's `config/`
   (through a temporary folder) and start an empty `mods/`, or move in the mods prepared for B.
5. Write A's parked state and metadata (with its size), the new active state and metadata, and
   remove B's parked files. The client then records the instance's new version and loader and
   removes the journal.
6. Sync B's manifest as usual: shared files that A installed and B does not want are deleted
   while unchanged; B's missing files are downloaded, and a copied config that is still the one
   A's pack installed is updated to B's.

## Mod sets

Ready-made sets ("Hazır setler") are curated lists of mods, resource packs and shader packs from
Modrinth (or files the content tree already hosts for a pack) that the team keeps in Studio, for
example for PvP or for performance. A player starts a
new instance from a set or adds a set to an existing instance; everything a set brings stays
optional and follows the mod center rules. The index references the catalog as `modSets`
(`modsets/modsets.<sha256>.json`).

<!-- example: ModSetCatalog -->
```json
{
  "schema": 1,
  "sets": [
    {
      "id": "pvp",
      "name": "PvP",
      "summary": "Düşük ateş, net efekt süreleri ve açlık göstergesi; sunucu kurallarına uygun.",
      "purpose": "pvp",
      "en": { "summary": "Low fire, clear effect timers and a hunger readout; within the server rules." },
      "variants": [
        {
          "dependencies": { "minecraft": "26.3", "fabric-loader": "0.19.5" },
          "files": [
            {
              "path": "mods/fabric-api-0.164.0+26.3.jar",
              "hashes": {
                "sha1": "7ec45ba92a286ed7d0c57bcd74cf9182789741ec",
                "sha512": "2ce7b0826f75801a56e8150eb5ceca467cdf8b4b44e160b5a5381e5412567d024f46a16c679f29c4a9346b2687fa1740f91ed6026a31b2ed1f3d4b5035968d69"
              },
              "downloads": ["https://cdn.modrinth.com/data/P7dR8mSH/versions/LEklt8GT/fabric-api-0.164.0%2B26.3.jar"],
              "fileSize": 1775592
            },
            {
              "path": "mods/appleskin-fabric-mc26.3-3.0.10.jar",
              "hashes": {
                "sha1": "3d19e40c5f97186857db98e622c01c2cd0030497",
                "sha512": "17d257af419b7530aa8617c2e8c0e4bbfabcf888f26655790e0188e7957e0bcd931f85f9a4c69fd27e889dee5082cf7b2b8741a14a6ed4425e9ef4bfe13a8b8c"
              },
              "downloads": ["https://cdn.modrinth.com/data/EsAfCjCV/versions/PHjDtQay/appleskin-fabric-mc26.3-3.0.10.jar"],
              "fileSize": 180194
            },
            {
              "path": "mods/statuseffecttimer-2.0.0+26.3.jar",
              "hashes": {
                "sha1": "a3447fee0a1fc1401e580bc727a1ac617951c181",
                "sha512": "7dc22d4295a6733eb7d2578e42d490c2d475c1632ff6d5a6b5a9640cca762a42db8035b0f11e9feec770e9d13e8e60a30debfe5127bd8e2a02f65272d669be20"
              },
              "downloads": ["https://cdn.modrinth.com/data/T9FDHbY5/versions/NfHPutHW/statuseffecttimer-2.0.0%2B26.3.jar"],
              "fileSize": 14952
            },
            {
              "path": "resourcepacks/PvP Basics 2.3.1.zip",
              "hashes": {
                "sha1": "483e930a8a2dbe9e2d89e24300540a452501e8dc",
                "sha512": "84ed3d15cb43d1bffc5fdfb5fcfb70c1bfe4c73ec1c68dee6b922c3dc4adab992aeb20955cdcc656633306a97736594009380d25c8e20d1f92374c48d7b50e24"
              },
              "downloads": ["https://cdn.modrinth.com/data/ehZrmfH1/versions/2tR7gDAe/PvP%20Basics%202.3.1.zip"],
              "fileSize": 410264
            }
          ],
          "items": [
            {
              "id": "P7dR8mSH",
              "path": "mods/fabric-api-0.164.0+26.3.jar",
              "title": "Fabric API",
              "category": "library",
              "modrinth": { "projectId": "P7dR8mSH", "versionId": "LEklt8GT" },
              "library": true
            },
            {
              "id": "EsAfCjCV",
              "path": "mods/appleskin-fabric-mc26.3-3.0.10.jar",
              "title": "AppleSkin",
              "summary": "Açlığı ve doygunluğu gösterir.",
              "category": "interface",
              "pageUrl": "https://modrinth.com/project/EsAfCjCV",
              "modrinth": { "projectId": "EsAfCjCV", "versionId": "PHjDtQay" },
              "requires": ["P7dR8mSH"]
            },
            {
              "id": "T9FDHbY5",
              "path": "mods/statuseffecttimer-2.0.0+26.3.jar",
              "title": "Status Effect Timer",
              "summary": "Efektlerin kalan süresi simgelerin üstünde.",
              "category": "interface",
              "modrinth": { "projectId": "T9FDHbY5", "versionId": "NfHPutHW" }
            },
            {
              "id": "ehZrmfH1",
              "path": "resourcepacks/PvP Basics 2.3.1.zip",
              "title": "PvP Basics",
              "summary": "Alçak ateş, küçük kalkan ve totem, daha az duman.",
              "category": "visual",
              "modrinth": { "projectId": "ehZrmfH1", "versionId": "2tR7gDAe" }
            }
          ]
        }
      ]
    }
  ]
}
```

- `schema` (default 1): readers refuse a catalog whose schema is higher than they support.
- `sets[]`: at most 32, in the order the launcher shows them.
  - `id`: stable, 1–64 characters from `[A-Za-z0-9._-]`, unique. Instances remember a set by it.
  - `name` (1–32 characters) and `summary` (optional, at most 140 characters, no line breaks):
    Turkish. `en` (optional) `{ name?, summary? }` is the English wording; a missing field falls
    back to the Turkish one.
  - `purpose`: `pvp | performance | visual | other` (unknown values: `other`). The launcher draws
    the card's mark from it.
  - `minLauncherVersion` (optional): older launchers do not offer the set.
  - `variants[]` (1–16): one per Minecraft version and loader.
    - `dependencies`: `minecraft` plus at most one loader, `.mrpack` spelling (`fabric-loader`,
      `quilt-loader`, `forge`, `neoforge`). The loader version is what a new instance started
      from the set gets; adding the set to an instance only needs the same loader. A variant
      without a loader holds only resource and shader packs and fits every instance on that
      version, vanilla ones too. No two variants share the Minecraft version and the loader.
    - `files[]`: `.mrpack` file entries ([Modpacks](#modpacks)), each a single file directly in
      `mods/` (`.jar`), `resourcepacks/` or `shaderpacks/` (`.zip`), with HTTPS downloads and a
      size. A file comes from Modrinth (`cdn.modrinth.com`) or is one the content tree already
      hosts for a pack: every download is `files/<sha1>` on the content mirrors
      (`https://cdn.projects.gg/v1/`, the GitHub mirror), for example the official pack's WI Zoom,
      which is not on Modrinth. Studio uploads no set files of its own (many authors' licenses
      forbid copies).
    - `items[]` (1–64): pack items with the rules of `projects.items` (unique ids, one file each,
      a title, HTTPS icon and page, `requires` without cycles, `library`, `defaultEnabled`), each
      with a `modrinth` reference unless its file is a hosted one; every file is installed by
      exactly one item. An item's kind follows its file's folder: mod, resource pack or shader
      pack. An item that stands for an official pack item without a Modrinth project takes that
      item's id (`wi-zoom`), so the pack's instances leave it out (below).
- Studio refuses to publish a catalog that breaks a rule. A client leaves out the sets that break
  one (logged) and keeps the others.

What a set does in an instance:

- **Variant.** An instance on Minecraft version V with loader L uses the set's variant for V and
  L, else its loader-less variant for V. Other instances are not offered the set (the launcher
  says which version and loader it is made for). A new instance started from a set gets the
  variant's version and loader (and loader version).
- **Installing is a pack sync.** The variant becomes a pack manifest (its files and items, pack
  id = set id, `versionId` = the content key below, `configPolicy` `preserveUserChanges`) and is
  installed with the [sync semantics](#sync-semantics-and-pack-state): a set added for the first
  time selects its `defaultEnabled` items and what they require; afterwards the choices are the
  player's; items a newer catalog adds are new and stay off; items it drops are removed while
  unchanged; changes the player makes in the folders are adopted; a file the player changed is
  never overwritten.
- **Projects the instance already has are left out.** Items whose Modrinth project (or item id)
  another part of the instance already brings are not installed by the set there: every item
  the official pack offers (on or off: switching it on later must not give two copies) and the
  player's own Modrinth files. Requirements on them are dropped with them; the mod center shows
  them as present.
- **Nothing happens on its own.** Sets change files only when the player acts: add, apply
  choices, update, remove. Launches never sync sets. When the catalog's variant has other
  content than the one installed, the mod center offers the update; the player applies it or
  not.
- **Content key.** The first 16 hex digits of the SHA-256 of the variant's loader and, per item,
  its id, file path, file SHA-1, sorted requirements and library flag, sorted. Titles,
  summaries and icons are not part of it, so rewording an item is not an update.
- **Removing a set.** Its files go while unchanged; files the player changed stay as the
  player's own.
- **Resource packs** are shared by every version of the instance. A pack the set installs is
  turned on once in `options.txt` `resourcePacks`: the set's new packs go on top of the list
  (highest priority) in the set's order, its first pack topmost; the player's packs keep their
  order under them. When `options.txt` does not exist yet (a new instance), the launcher turns
  them on right after it creates the file before the first launch. A pack the player later turns
  off or moves is never touched again; a pack the set removes is taken out of the list.
- **Shader packs** are shared too. When a set puts a shader pack in place for the first time and
  Iris has none chosen (`config/iris.properties` without a `shaderPack`), the launcher chooses it
  once (`shaderPack=<file>`, `enableShaders=true`); otherwise the player picks it in Iris.
- **Keys.** A new `options.txt` of an instance with sets gets the official pack's key table, as
  the pack's instances do (the sets bring the pack's WI Zoom and Gamma Utils, whose own keys
  clash with the game's), and the mod check offers the same one-tap fix for an older file.
- **Settings.** Not part of the format: the catalog carries no settings files. When a set puts a
  mod in place, the desktop launcher writes the mod's first settings file as for the pack's own
  mods ([Mod settings](#sync-semantics-and-pack-state): Litematica's easy placement off, its keys
  clear of the voice chat's mute; MaLiLib's settings key clear of the zoom key). A file that
  exists is never touched, so the player's later changes and the mod's own file always win.
- **Old versions.** Sets carry Modrinth files (and the content tree's own) only, for the
  versions the server supports with Fabric or NeoForge. 1.8.9 with Forge and OptiFine is out of scope: OptiFine may not be
  redistributed and has no Modrinth files.

The launcher records the sets of a game directory in `<game dir>/.projects/mod-sets.json`, per
Minecraft version like the pack state (parked as `.projects/versions/<minecraft>/mod-sets.json`):

<!-- example: ModSetStates -->
```json
{
  "sets": {
    "pvp": {
      "name": "PvP",
      "purpose": "pvp",
      "applied": {
        "dependencies": { "minecraft": "26.3" },
        "files": [
          {
            "path": "resourcepacks/PvP Basics 2.3.1.zip",
            "hashes": { "sha1": "483e930a8a2dbe9e2d89e24300540a452501e8dc" },
            "downloads": ["https://cdn.modrinth.com/data/ehZrmfH1/versions/2tR7gDAe/PvP%20Basics%202.3.1.zip"],
            "fileSize": 410264
          }
        ],
        "items": [
          {
            "id": "ehZrmfH1",
            "path": "resourcepacks/PvP Basics 2.3.1.zip",
            "title": "PvP Basics",
            "category": "visual",
            "modrinth": { "projectId": "ehZrmfH1", "versionId": "2tR7gDAe" }
          }
        ]
      },
      "state": {
        "packId": "pvp",
        "versionId": "3f2b7c9d1e0a4b5c",
        "minecraft": "26.3",
        "files": {
          "resourcepacks/PvP Basics 2.3.1.zip": { "sha1": "483e930a8a2dbe9e2d89e24300540a452501e8dc", "policy": "preserveUserChanges", "item": "ehZrmfH1" }
        },
        "groups": {},
        "items": { "ehZrmfH1": true },
        "seenItems": ["ehZrmfH1"]
      },
      "resourcePacks": { "PvP Basics 2.3.1.zip": true },
      "addedAt": "2026-10-19T18:00:00Z"
    }
  }
}
```

- `sets`: set id → `{ name, purpose, applied?, state, resourcePacks?, addedAt }`.
  - `name`, `purpose`: as last applied (shown when the catalog no longer has the set).
  - `applied`: the variant as last installed for this version. Missing while the set waits to
    be installed for the version (a version switch carried it over).
  - `state`: a [pack state](#sync-semantics-and-pack-state) (`packId` = set id, `versionId` =
    the applied content key, empty while not installed).
  - `resourcePacks`: file name → `true` once turned on in `options.txt`, `false` while that
    waits for the game's first `options.txt`.
- Version switches ([Per-version sets](#per-version-sets)) split every set's state like the
  pack state: the parked file keeps the leaving version's records under `mods/` and `config/`,
  its choices and its applied variant. Returning to a version that had the set brings that back
  with the current records of shared files (resource and shader packs stay in place). On a
  version that never had the set it comes along with its choices and shared records but is not
  installed: the mod center offers to install it for that version when the set has a variant
  for it.

## Item art

The Projects server gives many items its own look (ItemsAdder) and draws its menus' backgrounds
with font pictures in the window title. Item art carries both to the cloud AFK inventory views on
the site, in the launcher and on the phone, which otherwise draw every item with its ordinary
sprite. Studio imports it from the server's ItemsAdder folder ("Eşya görselleri") and publishes
it; the index references the document as `itemArt` (`itemart/items.<sha256>.json`).

<!-- example: ItemArt -->
```json
{
  "schema": 1,
  "hosts": ["projects.gg"],
  "atlases": [
    {
      "size": 16,
      "columns": 32,
      "cells": 2,
      "file": {
        "path": "itemart/atlas-16.4f1c0e9b7a5d3c2b1e0f9a8b7c6d5e4f3a2b1c0d9e8f7a6b5c4d3e2f1a0b9c8d.png",
        "sha256": "4f1c0e9b7a5d3c2b1e0f9a8b7c6d5e4f3a2b1c0d9e8f7a6b5c4d3e2f1a0b9c8d",
        "size": 1843
      }
    },
    {
      "size": 32,
      "columns": 32,
      "cells": 2,
      "file": {
        "path": "itemart/atlas-32.8d9c0b1a2f3e4d5c6b7a8f9e0d1c2b3a4f5e6d7c8b9a0f1e2d3c4b5a6f7e8d9c.png",
        "sha256": "8d9c0b1a2f3e4d5c6b7a8f9e0d1c2b3a4f5e6d7c8b9a0f1e2d3c4b5a6f7e8d9c",
        "size": 5120
      }
    }
  ],
  "items": [
    {
      "item": "minecraft:paper",
      "cmd": 35,
      "icon": 0,
      "id": "pro-items-special:eskisayfa1",
      "name": "Eski Sayfa 1",
      "pack": "pro-items-special"
    },
    {
      "item": "minecraft:netherite_sword",
      "cmd": 110006,
      "icon": 1,
      "id": "violetset:violet_sword",
      "name": "Violet Sword",
      "pack": "custom-violetset"
    }
  ],
  "glyphs": [
    {
      "char": "\ue052",
      "advance": 257,
      "image": {
        "file": {
          "path": "itemart/glyph.c2b3a4f5e6d7c8b9a0f1e2d3c4b5a6f7e8d9c0b1a2f3e4d5c6b7a8f9e0d1c2b3.png",
          "sha256": "c2b3a4f5e6d7c8b9a0f1e2d3c4b5a6f7e8d9c0b1a2f3e4d5c6b7a8f9e0d1c2b3",
          "size": 20480
        },
        "width": 256,
        "height": 256,
        "ascent": 36,
        "id": "pro-guis:market",
        "pack": "pro-guis"
      }
    },
    { "char": "\uf808", "advance": -8 }
  ]
}
```

- **Only on the server it belongs to.** A client uses the document only for an account whose
  server host equals a `hosts` entry or is a subdomain of one (`play.projects.gg` matches
  `projects.gg`); the port, a trailing dot and case are ignored, an IPv4 entry matches only
  itself. Entries are host names (at least two labels) or IPv4 addresses, without scheme or
  port, at most 16. Studio starts with `["projects.gg"]` and edits the list. Anywhere else, and
  when the index has no `itemArt`, items keep their ordinary sprites and titles show as text.
- **Atlases.** One PNG per icon size, `size` × `size` pixel cells (16 and 32 today; a reader
  accepts any multiple of 8 from 8 to 128 and picks the size it needs), `columns` cells per row,
  `cells` in all, filled left to right and top to bottom; every atlas has the same cells. Icons
  are pixel art: draw them with nearest-neighbour scaling. The cell of an icon is
  `x = (icon mod columns) × size`, `y = floor(icon / columns) × size`.
- **Items.** An inventory item names its look by its type and `cmd` (`custom_model_data`: the
  first float since Minecraft 1.21.4, floored; the whole number before) or by `model` (its
  `item_model` component); the cloud AFK inventory frames carry both when the server sets them.
  A client takes the entry whose `model` equals the item's, else the entry whose `item` and
  `cmd` equal the item's type and `cmd`, else draws the item's ordinary sprite. An entry has
  `item` with `cmd`, or `model`, or all three; `item` and `model` are namespaced ids
  (`minecraft:paper`); no two entries claim the same model or the same type and `cmd`. `icon` is
  the entry's cell (entries may share one). `id` (the server's own `namespace:id`), `name` (plain
  text, at most 64 characters) and `pack` (the ItemsAdder folder it came from, so third-party
  packs are visible) are for Studio and support; the item's own name and lore still come from the
  inventory frame.
- **Glyphs.** Characters of the server's default font in a private use area (U+E000–U+F8FF,
  planes 15 and 16): a picture (`image`, drawn `width` × `height` GUI pixels, scaled from the
  file) or a pure offset. A client lays out a window title the way the game draws it: start at
  the title's place (x 8, y 6 in the container's GUI pixels for the vanilla containers); for each
  code point, a glyph with a picture is drawn with its left edge at x and its top at
  `y + 7 − ascent`, then x moves by `advance`; a glyph without a picture only moves x; any other
  character is ordinary title text. Glyph characters are never shown as text, also when the title
  holds glyphs the document does not know (they are left out). Pictures are drawn before the slots
  and the items, under them.
- **Files.** Atlases and pictures are immutable (`itemart/atlas-<size>.<sha256>.png`,
  `itemart/glyph.<sha256>.png`), verified by SHA-256 like documents. Pictures are fetched when a
  title needs them.
- Limits: at most 8192 items, 4096 glyphs, 128 columns; glyph pictures at most 1024 × 1024 GUI
  pixels, `advance` and `ascent` within ±4096.

### Pack art (additive)

PACK-ART (21 Dec 2026): the cloud AFK machines build the same document from a third-party server's
own resource packs and store it with its files by **set** (the SHA-256 of the pack format and the
packs' hashes; the Worker's README, "Pack art"). The site loads it for an account whose machine
names that set (`/api/v1/pack-art/<set>/doc.json`); the Projects document above still wins on its
own hosts. Every field below is additive: a reader that does not know one ignores it, and the
Projects document, which has none of them, reads exactly as before.

```json
{
  "schema": 1,
  "source": "pack",
  "set": "5d0c…64 hex…",
  "cmdFloor": true,
  "atlases": [
    { "size": 16, "columns": 32, "cells": 40, "file": { "path": "atlas-16.png", "sha256": "…", "size": 9120 } },
    { "size": 32, "columns": 32, "cells": 40, "file": { "path": "atlas-32.png", "sha256": "…", "size": 30210 } }
  ],
  "items": [{ "item": "minecraft:paper", "cmd": 1000, "icon": 0 }],
  "glyphs": [
    {
      "char": "\ue000",
      "font": "shop:menu",
      "advance": 176,
      "image": { "file": { "path": "g/<sha256>.png", "sha256": "<sha256>", "size": 2048 }, "width": 176, "height": 222, "ascent": 13 }
    }
  ]
}
```

- **`source`, `set`.** `"pack"` and the set's key (64 lowercase hex). No `hosts`: the machine
  attaches a set to each account, so the app applies the document to that account only, wherever
  its server is.
- **Paths** are relative to the set's folder: `atlas-16.png`, `atlas-32.png`, glyph pictures
  `g/<sha256>.png`.
- **Glyph `font`.** The font the character belongs to (`namespace:path`; a bare path is in
  `minecraft`; absent: `minecraft:default`). A document with `source: "pack"` or any glyph
  `font` is read by (font, code point); one without (the Projects document) by code point only.
  The window's title names its fonts (the cloud AFK frame's `win.open.fonts`: runs `[count,
  "namespace:path"]` over the title, counts in code points, absent: all `minecraft:default`), and
  each title character takes the glyph of its own font; one its font does not have is left out.
- **`cmdFloor: true`.** An item whose type and `cmd` no entry has exactly takes the entry of the
  same type with the largest `cmd` not above the item's (the game's `range_dispatch`), after the
  `model` match and the exact one; none below it: the ordinary sprite.
- **`floorStops`** (with `cmdFloor`): `"<item id>#<cmd>"` keys where a range ends on a look nobody
  draws (a shield, a decorated pot, a head). The floor stops there: from that `cmd` up to the next
  entry the item takes the ordinary sprite. A stop on a key an entry has is ignored.

## Chat emojis

The in-game overlay's emoji picker (CHAT-EMOJI, 26 Oct 2026) offers, while the game is on the
Projects server, the codes the server turns into its own symbols, expressions and pictures in chat;
elsewhere it offers its own unicode set. Studio edits the list ("Sohbet emojileri") and publishes
it; the index references the document as `chatEmojis` (`emojis/chat.<sha256>.json`). While the
index has none, launchers use their built-in list (`crates/pl-content/data/chat-emojis.json`,
`ChatEmojis::builtin`: the server's scripts as of 26 Oct 2026), and so does the overlay mod while it
has no word from the launcher.

<!-- example: ChatEmojis -->
```json
{
  "schema": 1,
  "hosts": ["projects.gg"],
  "emojis": [
    { "code": ":kalp:", "aliases": ["<3"], "look": "&c❤", "kind": "symbol", "rank": "VIP" },
    { "code": ":shrug:", "look": "¯\\_(ツ)_/¯", "kind": "text", "rank": "VIP" },
    {
      "code": ":hmm:",
      "look": "&e(・・?)",
      "glyph": "\ue106",
      "kind": "pack",
      "rank": "VIP",
      "servers": ["Survival"]
    },
    {
      "code": ":ping:",
      "kind": "shortcut",
      "rank": "VIP",
      "meaning": { "tr": "Pingini yazar", "en": "Writes your ping" }
    }
  ]
}
```

- **Only on the server it belongs to.** `hosts` follows the item art's rule ([Item art](#item-art)):
  the game's server matches when its host equals an entry or is a subdomain of one; at most 16;
  Studio starts with `["projects.gg"]`. Elsewhere the picker offers its own unicode set, inserted
  as plain text.
- **What the picker inserts** is `code`: 1–32 characters without spaces, control characters, `§`
  or private use characters. `aliases` (at most 4, same rule) are other codes the server takes
  for the same thing; the picker finds an emoji by them. Codes and aliases are unique over the
  whole list, compared without case.
- **`kind`** is the picker's group: `symbol` (one symbol, the default), `text` (an expression or a
  short word), `pack` (a picture of the server's resource pack) or `shortcut` (a code the server
  fills in with the player's own value or a link). Clients show an unknown kind with the symbols.
- **`look`** is how the server shows the code in chat: text with Minecraft's `&` codes, `&` then a
  colour (`0`–`9`, `a`–`f`) or a style (`l` bold, `o` italic, `n` underlined, `m` struck through,
  `r` reset; either case), 1–48 characters shown, without control characters, `§` or private use
  characters. Required for every kind but `shortcut`. The picker draws it with the game's font
  and these colours.
- **`glyph`** (only and always with `pack`): one private use character of the server resource
  pack's default font. The picker draws it while the game's font has that character (the pack is
  loaded: a player who declined it, or a server of the network without it, sees `look`, the text
  the server sends players without the pack), checking again whenever the game's resources reload
  and after every move between the network's servers.
- **`rank`** (1–12 characters, as players know it: `VIP`, `VIP+`): the server asks for it; the
  picker cannot tell the player's rank, so it shows the rank beside the code and still inserts
  it. **`servers`** (at most 6 names of 1–24 characters, unique without case): the network's
  servers it works on; empty means all of them.
- **`meaning`** (required for `shortcut`): what the server writes for it, `tr` and `en`, 1–60
  characters each, trimmed.
- At most 256 emojis, in the picker's order within each kind. A client leaves out an entry that
  breaks a rule (and one that claims a code an earlier entry has) and shows the rest; Studio
  refuses to publish such a list. A list without emojis is published as it is: no emojis on its
  hosts. Taking the document out of the index brings back the launchers' built-in list.
- Studios older than STUDIO3 (`aa95309`) drop the index's `chatEmojis` when they publish: every
  Studio that publishes must be at that version or later before the list goes out.

## In-game overlay jars

Every launcher release ships the in-game overlay's mod (`mods/projects-overlay`, GPL-3.0-only),
one jar per Minecraft version it was built for. For a version those jars do not cover, the open
repository's CI (`.github/workflows/overlay-auto.yml`) builds the mod with its last compatibility
class and runs its JUnit tests and a client game test against the built jar; a green run leaves the
jar and an [`overlay-release.json`](#overlay-releasejson) as workflow artifacts. Studio imports
them, checks the jar itself and publishes it here (OVL-AUTO, 29 Oct 2026). CI holds no keys and
publishes nothing: the signed index is the only thing that makes a jar trusted.

The index lists them as `overlay`:

<!-- example: OverlayRelease -->
```json
{
  "jars": [
    {
      "minecraft": "26.4",
      "range": "~26.4",
      "version": "0.1.0+26.4",
      "proto": 1,
      "file": {
        "path": "files/93f9426998f56140c284961bb1bc7781cb4db225",
        "sha256": "b61b8bf1526ca4fe0c67f80d3e7e10bac81e0f97d87e84e5c4d2980b620ae2b8",
        "sha1": "93f9426998f56140c284961bb1bc7781cb4db225",
        "size": 953397
      },
      "fabricApi": "0.170.0+26.4",
      "commit": "6b892a6a228d36d16b41e7c61b69fe8c0aa6749b",
      "run": "https://github.com/projects-gg/MinecraftLauncher/actions/runs/18877003214",
      "testedAt": "2026-11-02T10:00:00Z"
    }
  ]
}
```

| Field | Rule |
| --- | --- |
| `minecraft` | The Minecraft version CI built and tested the jar for: a Mojang version id (1–32 bytes without whitespace or control characters). |
| `range` | The versions the jar accepts in Fabric's syntax, as its own `fabric.mod.json` says (`depends.minecraft`): 1–64 bytes, no spaces around it, no control characters. It must accept `minecraft`. Patch versions follow it as for the launcher's own jars (`~26.4` takes 26.4.1). |
| `version` | The mod's version: 1–64 bytes of `[A-Za-z0-9.+_-]`, not starting with `.`. The jar goes into `mods/` as `projects-overlay-<version>.jar`. |
| `proto` | The bridge protocol the jar speaks, an integer from 1: its `fabric.mod.json`'s `custom."projects:bridge".proto` (1 today). |
| `file` | A `FileRef` with `sha256`, `sha1` (required here) and `size` (1 byte to 32 MiB); Studio uploads the jar to `files/<sha1>`. |
| `fabricApi`, `commit`, `run`, `testedAt` | Optional, for Studio and the record: the Fabric API version the jar was built and tested with, the open repository's commit it was built from (its GPL source), the CI run Studio took it from, when CI's tests passed. Launchers do not read them. |

Rules:

1. Launchers read `overlay` only while `features.overlayJars` is on. While it is off (the default)
   they fetch no jar from it, so Studio can publish a jar first and turn the flag on after.
2. At most 32 jars; launchers read the first 32. A jar that breaks a rule of the table, or whose
   `minecraft` and `proto` an earlier jar has, is left out on its own: it never refuses the index
   or the other jars. Studio refuses to publish such a list.
3. A launcher uses only jars whose `proto` is its own bridge protocol, and only for the Minecraft
   versions its own jars leave out: the jar it ships wins for every version it covers, so a bad
   publish can only touch versions without one. Among the published jars whose `range` accepts an
   instance's version and whose `range` the launcher can read, the one with the highest `minecraft`
   not above that version is used.
4. A jar is fetched only when a game start needs it (a Fabric instance on a version only it covers,
   with the overlay or the chat's emoji picker on), from the mirrors in order, and kept in the
   content cache. Before every use the launcher checks the whole file against the entry, its size,
   SHA-256 and SHA-1: a copy that does not match is fetched again, and an entry whose hashes do not
   all match the file is never used. Nothing but the signed index vouches for a jar (not the CI
   report, not a mirror).
5. When a jar cannot be fetched or checked, the game starts without the overlay and the next start
   tries again. Taking a jar out of the list makes launchers remove the copies they put in game
   folders at the next start, as they do with their own jars.
6. Studios older than STUDIO3 (`aa95309`) drop `overlay` and `features.overlayJars` when they
   publish: every Studio that publishes must be at that version or later (on 29 Oct 2026 the only
   publishing Studio is beta.1.12 or later, which is).

### overlay-release.json

What CI writes beside the jars of a green run (`scripts/release/overlay-auto.mjs report`) and
Studio imports; it is never published as it is:

<!-- example: OverlayCiRelease -->
```json
{
  "schema": 1,
  "modId": "projects_overlay",
  "commit": "6b892a6a228d36d16b41e7c61b69fe8c0aa6749b",
  "run": "https://github.com/projects-gg/MinecraftLauncher/actions/runs/18877003214",
  "testedAt": "2026-11-02T10:00:00Z",
  "jars": [
    {
      "minecraft": "26.4",
      "range": "~26.4",
      "version": "0.1.0+26.4",
      "proto": 1,
      "file": "projects-overlay-0.1.0+26.4.jar",
      "sha1": "93f9426998f56140c284961bb1bc7781cb4db225",
      "sha256": "b61b8bf1526ca4fe0c67f80d3e7e10bac81e0f97d87e84e5c4d2980b620ae2b8",
      "size": 953397,
      "fabricApi": "0.170.0+26.4",
      "loader": "0.19.5",
      "compat": "mc26_3",
      "tests": {
        "junit": { "passed": 412, "failed": 0, "skipped": 0 },
        "gametest": { "passed": 1, "failed": 0, "skipped": 0 }
      }
    }
  ]
}
```

Where a jar comes from matters as much as what it is: Studio never takes a file the owner picks.
It fetches the artifact itself, with the owner's GitHub connection, from a run of
`.github/workflows/overlay-auto.yml` in `projects-gg/MinecraftLauncher` (not a fork) that finished
with `conclusion: success` on `head_branch` `v2`, started by `push`, `schedule` or
`workflow_dispatch`; the artifact must belong to that run and the report's `commit` must be the
run's `head_sha`. CI uploads artifacts only when it runs on `refs/heads/v2`; anywhere else it is a
dry run.

Studio imports a jar only when, besides, the report has `schema` 1 and `modId` `projects_overlay`,
both test suites ran something and nothing failed, and the jar itself agrees: the file named `file`
lies beside the report in the artifact with that size, SHA-1 and SHA-256; its own `fabric.mod.json`
has the id `projects_overlay`, this `version`, `depends.minecraft` equal to `range` (which accepts
`minecraft`) and `custom."projects:bridge".proto` equal to `proto`; it carries the GPL text
(`LICENSE_projects-overlay`) and no test code (`gg/projects/overlay/dev/`,
`gg/projects/overlay/gametest/`). The report's word is never enough on its own: Studio reads the
protocol and the range from the jar. The index entry records the run (`run`).

## Launcher release channels

`releases/<channel>.json` is Tauri's static updater JSON plus fields Tauri ignores:

<!-- example: ReleaseChannel -->
```json
{
  "version": "2.1.0",
  "notes": "Yeni ana ekran ve daha hızlı indirmeler.",
  "localizedNotes": {
    "tr": "Yeni ana ekran ve daha hızlı indirmeler.",
    "en": "A new home screen and faster downloads."
  },
  "pub_date": "2026-10-15T12:00:00Z",
  "platforms": {
    "windows-x86_64": {
      "signature": "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkK",
      "url": "https://cdn.projects.gg/v1/releases/2.1.0/Projects.Launcher_2.1.0_x64-setup.exe"
    },
    "darwin-aarch64": {
      "signature": "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkK",
      "url": "https://cdn.projects.gg/v1/releases/2.1.0/Projects.Launcher_aarch64.app.tar.gz"
    },
    "linux-x86_64": {
      "signature": "dW50cnVzdGVkIGNvbW1lbnQ6IHNpZ25hdHVyZSBmcm9tIHRhdXJpIHNlY3JldCBrZXkK",
      "url": "https://cdn.projects.gg/v1/releases/2.1.0/projects-launcher_2.1.0_amd64.AppImage"
    }
  },
  "rollout": 25,
  "mandatory": false,
  "minVersion": "2.0.3",
  "channel": "stable"
}
```

- `platforms` keys are Tauri targets (`windows-x86_64`, `darwin-aarch64`, `darwin-x86_64`,
  `linux-x86_64`, …); `signature` is the content of the bundle's minisign `.sig` file.
- `notes`: the release notes (Markdown), the one text Tauri and older launchers read whatever the
  player's language. Writers put the Turkish notes here (the English ones when there are none).
- `localizedNotes` (optional): `{ "tr", "en" }`, the notes per language, written when the release
  has English notes. A launcher shows the notes in its interface language, else the other
  language's, else `notes`; a blank text counts as missing, and an odd value reads as none (display
  text never refuses the file). The update restart's "Yenilikler" keeps the language the player
  read when installing.
- `rollout` (0–100, default 100): an install is offered the release when
  `bucket < rollout`, with `bucket = u32_be(first 4 bytes of SHA-256(install id)) % 100`.
- `mandatory`: eligible installs must update before playing.
- `minVersion`: installs older than this always get a mandatory update, regardless of rollout.
- The launcher fetches the channel file from R2 first, then the GitHub mirror.
- Writers: CI writes `beta.json` for every release tag and `stable.json` on a promotion, on the
  primary mirror only. Studio writes a channel file only when the admin changed that channel since
  the live state Studio last read, and only while the primary still holds exactly that state; a
  later mirror may be moved forward but never to an older version than it offers. A publish that
  would break this writes nothing anywhere. A channel removed from Studio's draft is never deleted
  live.

## Android release channel

The Android app (`gg.projects.mobile`, distributed as a direct APK) updates itself from its own
channel on the same mirrors (APK-UPD, 30 Oct 2026). `android/<channel>.json` names the release,
`android/<channel>.json.sig` signs it, and the APK lives at
`android/<versionName>/projects-launcher-<versionName>.apk`. The app reads `stable`; `beta` is
reserved.

<!-- android-channel example (checked by scripts/release/android-channel.test.mjs) -->
```json
{
  "apk": {
    "sha256": "5f2b0c1d9e8a7b6c5d4e3f2a1b0c9d8e7f6a5b4c3d2e1f0a9b8c7d6e5f4a3b2c",
    "signerSha256": [
      "0aab804584dfccff406c80f982d05b5ffec537a89132e2fb4fd3fedde8108ba3"
    ],
    "size": 159383552,
    "urls": [
      "https://cdn.projects.gg/v1/android/0.4.6/projects-launcher-0.4.6.apk"
    ]
  },
  "applicationId": "gg.projects.mobile",
  "channel": "stable",
  "minSdk": 21,
  "notes": {
    "en": "The app now updates itself.\nSee which version your friends are playing.",
    "tr": "Uygulama artık kendini günceller.\nArkadaşlarının hangi sürümde oynadığını görürsün."
  },
  "pubDate": "2026-11-02T12:00:00Z",
  "schema": 1,
  "source": {
    "tag": "android-0.4.6",
    "url": "https://github.com/projects-gg/projects-mobile/tree/android-0.4.6"
  },
  "versionCode": 22,
  "versionName": "0.4.6"
}
```

| Field | Rule |
| --- | --- |
| `schema` | 1. A reader refuses a higher schema (and offers nothing). |
| `channel` | The file's own channel. |
| `applicationId` | The app's package; an app offers only its own (a debug build's `.debug` package never takes a release). |
| `versionName` | Semver (`0.4.6`): the APK's folder and what the app shows. |
| `versionCode` | Android's version code, 1 to 2,100,000,000. Offered only above the installed one; a channel never moves to a lower one. |
| `minSdk` | The APK's minimum Android API level; a phone below it is not offered the release. |
| `pubDate` | RFC 3339. |
| `apk.urls` | 1 to 4 `https://` addresses of the same file, tried in order (the CDN first; one that answers 404 moves to the next). |
| `apk.size`, `apk.sha256` | The file's size (1 byte to 512 MiB) and SHA-256 (lowercase hex). |
| `apk.signerSha256` | The SHA-256 of each certificate that signs the APK (lowercase hex, `apksigner`'s digest without colons). |
| `notes.tr`, `notes.en` | Release notes, plain text, one item per line, at most 20 lines and 1,500 characters each (writers); readers show the app language's notes (the other's when empty) and drop a leading `- `. |
| `source` | Optional `{ tag, url }`: the source of this exact version (LGPL), the tag `android-<versionName>` of `projects-gg/projects-mobile`. |

Unknown fields are ignored; a broken rule above refuses the whole file. Notes are display text:
readers trim long ones instead of refusing the file.

**Signature.** The channel is signed with the launcher's updater key and scheme (no key of its own):
the `.sig` is what `tauri signer sign --app-version <versionName>` writes for the file named
`android-<channel>.json`, the base64 of minisign's text, prehashed (`ED`: Ed25519 over the
BLAKE2b-512 of the exact bytes), with the trusted comment's own signature. Readers accept `ED` only,
verify both signatures with a key they trust (the app embeds the launcher's
`plugins.updater.pubkey`, key id `260676434E1A5359`) and require the trusted comment's `file:` to
be `android-<channel>.json` and its `version:` to be the file's `versionName`, so a signature made
for anything else, a launcher installer included, never passes. A new key comes as the launcher's
does: an app version that trusts the old and the new key first.

**The app** reads the channel when its home screen opens, with "Güncellemeleri otomatik denetle"
on, at most once a day after a read that verified (an hour after one that failed), never in the
background; on a signature mismatch it reads both files once more with `?t=<ms>`. When every mirror
answers 404 there is no release and its kept copy goes. It keeps the verified file and offers the
update from it. Before downloading it reads the channel again; it installs only a download whose
size and SHA-256 match and that Android reads as this package, this `versionCode` and signed by
exactly the installed app's certificates, all of them listed in `apk.signerSha256`.

**Writers.** `scripts/release/android-channel.mjs`: `make` reads the release APK (`aapt2`,
`apksigner`), writes the file and signs it on the owner's machine; `publish` uploads, in this order,
the APK (immutable, `public, max-age=31536000, immutable`), the `.sig`, then the channel file (both
`public, max-age=60`), each read back, never moving the channel to a lower `versionCode`. Studio's
clean-up (R2-PRUNE) does not manage `android/`: after each publish the script deletes an APK folder
that no channel names once the next newer version's folder is 14 days old (players read a fresh
channel before they download), and nothing when the listing or a channel file cannot be read.

## HTTP caching

| Objects | `Cache-Control` |
| --- | --- |
| `index.json`, `index.json.sig`, `releases/<channel>.json`, `android/<channel>.json`, `android/<channel>.json.sig` | `public, max-age=60` |
| `config/*`, `news/*`, `modsets/*`, `itemart/*`, `emojis/*`, `media/*`, `files/*`, `packs/*/*.json`, `afk/*/*`, `releases/<version>/*`, `android/<version>/*` | `public, max-age=31536000, immutable` |
| Feed mirrors: `feed.json`, `feed.json.sig` | `public, max-age=60` |
| Feed mirrors: `media/*` | `public, max-age=31536000, immutable` |

JSON is served as `application/json; charset=utf-8`. Mirrors must return an `ETag` for
`index.json` (feed mirrors: `feed.json`) and honour `If-None-Match` (clients send it and treat
`304` as "unchanged"). Every mirror must ignore unknown query strings (`?t=`).
GitHub's raw mirror uses its own headers (about 5 minutes), which only delays updates while the
primary is down.

## Publish order

1. Upload new immutable files: media, item art pictures (`itemart/*.png`), `files/<sha1>` (the
   overlay's jars too), AFK builds, release bundles.
2. Upload the documents: `config/…`, `news/…`, `packs/<id>/<version>.json`, `modsets/…`,
   `itemart/items.…`, `emojis/chat.…`.
3. Check that every new object is readable with the expected size and hash.
4. Upload `index.json.sig`, then `index.json` last (the commit point). For updates:
   `releases/<version>/…` first, `releases/<channel>.json` last; for the Android app
   `android/<version>/…` first, then `android/<channel>.json.sig`, `android/<channel>.json` last.
5. Mirror to GitHub in the same order (immutable files and large release assets first, then
   one commit with `index.json` + `.sig`).
6. Keep immutable files referenced by the previous indexes for a while; clients that have not
   refreshed yet still use them. Clean up later.

## Client cache

The launcher keeps the last verified snapshot in `<data>/cache/content/`:

```text
current.json            exact index.json text + signature, ETags per mirror, fetch time
docs/<sha256>.json      config, news, pack manifests (verified on every read)
media/<sha256>.<ext>    media (verified on download, then trusted by size)
overlay/<sha256>.jar    the in-game overlay's jars (fetched when a start needs one, verified in full on every use)
```

Start-up shows the cached snapshot immediately, then refreshes (short timeout). If every mirror
fails, the cached snapshot stays in use with an offline flag; content is never shown unless its
signature verifies against a trusted key. After a refresh that brings a new index, documents,
media and overlay jars referenced by neither the current nor the previous snapshot are deleted.

The news feed has its own cache in `<data>/cache/feed/`, refreshed right after the content index
(no polling of its own) and deleted when the config disables the feed:

```text
current.json            exact feed.json text + signature, ETags per mirror, fetch time
media/<sha256>.<ext>    covers of the current and the previous feed (verified on download)
```
