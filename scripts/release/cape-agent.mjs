#!/usr/bin/env node
// The crew capes of games our overlay mod is not in (mods/cape-agent, CREW-CAPE): one small jar the
// launcher hands to Java (`-javaagent`). `overlay-jars.mjs build` makes it with the overlay's jars, and
// `build --test` runs `test` too.
//
//   node scripts/release/cape-agent.mjs build [--out <dir>]
//   node scripts/release/cape-agent.mjs test [--out <dir>] [--cache <dir>] [--java <java>,<java>...]
//
// build   Compiles the sources for Java 8 (Minecraft 1.7.10 runs on it) and packs them. Needs a JDK 17
//         or newer (`JAVA_HOME`, else the one on the path).
// test    The jar in front of Mojang's own library of each Minecraft version in VERSIONS, read from
//         Mojang into `--cache`; with every Java in `--java`, else with the JDK's own.

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

import { parseArgs, run, UsageError } from "./lib.mjs";

const USAGE = `usage: node scripts/release/cape-agent.mjs build [--out <dir>]
       node scripts/release/cape-agent.mjs test [--out <dir>] [--cache <dir>] [--java <java>,...]`;

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
const AGENT_DIR = join(ROOT, "mods", "cape-agent");
export const AGENT_FILE = "cape-agent.jar";
/** Repository paths the jar is made of (the overlay index's source stamp). */
export const AGENT_SOURCES = ["Agent", "Capes", "Hook", "Patch", "Pictures"].map(
  (name) => `mods/cape-agent/src/gg/projects/capes/${name}.java`,
);
/** Each has an authlib of another shape or age; the newest is the last one tried. */
const VERSIONS = [
  "1.7.10",
  "1.12.2",
  "1.16.5",
  "1.18.2",
  "1.20.1",
  "1.20.2",
  "1.20.6",
  "1.21.8",
  "1.21.11",
  "26.1.2",
  "26.3",
  "26.4.1",
];
const MANIFEST = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
/** What authlib needs of the game's other libraries. */
const LIBRARIES =
  /^(com\.mojang:authlib|com\.google\.|commons-|org\.apache\.|org\.slf4j:|org\.jspecify:)/;

function jdk(tool) {
  return process.env.JAVA_HOME ? join(process.env.JAVA_HOME, "bin", tool) : tool;
}

function java(command, args, options = {}) {
  const result = spawnSync(command, args, { encoding: "utf8", ...options });
  if (result.error) throw new Error(`${basename(command)}: ${result.error.message}`);
  if (result.status !== 0) {
    throw new Error(
      `${basename(command)} failed (${result.status}):\n${result.stdout}${result.stderr}`,
    );
  }
  return result.stdout;
}

function compile(files, out, more = []) {
  const options = ["--release", "8", "-Xlint:-options", "-encoding", "UTF-8", "-d", out];
  java(jdk("javac"), [...options, ...more, ...files]);
}

/** Builds the jar into `out` and returns its index entry. */
export function buildAgent(out) {
  const work = mkdtempSync(join(tmpdir(), "cape-agent-"));
  try {
    const classes = join(work, "classes");
    mkdirSync(classes);
    compile(
      AGENT_SOURCES.map((path) => join(ROOT, path)),
      classes,
    );
    writeFileSync(join(classes, "LICENSE"), readFileSync(join(ROOT, "LICENSE")));
    const manifest = join(work, "manifest");
    writeFileSync(manifest, "Premain-Class: gg.projects.capes.Agent\n");
    mkdirSync(out, { recursive: true });
    const jar = join(out, AGENT_FILE);
    rmSync(jar, { force: true });
    // One date, so that the same sources make the same jar.
    java(jdk("jar"), [
      "--create",
      "--file",
      jar,
      "--manifest",
      manifest,
      "--date",
      "2027-01-01T00:00:00Z",
      "-C",
      classes,
      ".",
    ]);
    return describeAgent(readFileSync(jar));
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

export function describeAgent(bytes) {
  return {
    file: AGENT_FILE,
    sha1: createHash("sha1").update(bytes).digest("hex"),
    size: bytes.length,
  };
}

async function read(url) {
  const answer = await fetch(url);
  if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
  return Buffer.from(await answer.arrayBuffer());
}

/** The libraries of a Minecraft version that authlib runs on, in `cache`. */
async function libraries(manifest, minecraft, cache) {
  const version = manifest.versions.find((entry) => entry.id === minecraft);
  if (!version) throw new Error(`Mojang lists no Minecraft ${minecraft}`);
  const { libraries } = JSON.parse(await read(version.url));
  const files = [];
  for (const library of libraries) {
    const artifact = library.downloads?.artifact;
    if (!artifact || !LIBRARIES.test(library.name)) continue;
    const file = join(cache, `${artifact.sha1}-${basename(artifact.path)}`);
    if (!existsSync(file)) {
      const bytes = await read(artifact.url);
      if (createHash("sha1").update(bytes).digest("hex") !== artifact.sha1) {
        throw new Error(`${artifact.url} is not the file Mojang names`);
      }
      writeFileSync(file, bytes);
    }
    files.push(file);
  }
  return files;
}

export async function testAgent({
  out,
  cache = join(tmpdir(), "cape-agent-libraries"),
  javas = [jdk("java")],
}) {
  const jar = join(out, AGENT_FILE);
  mkdirSync(cache, { recursive: true });
  const manifest = JSON.parse(await read(MANIFEST));
  const work = mkdtempSync(join(tmpdir(), "cape-agent-"));
  try {
    const classes = join(work, "classes");
    mkdirSync(classes);
    compile([join(AGENT_DIR, "test", "gg", "projects", "capes", "Check.java")], classes, [
      "-cp",
      jar,
    ]);
    const digest = (name) =>
      createHash("sha256").update(`projects-cape:${name}`).digest("hex").slice(0, 16);
    for (const [at, minecraft] of VERSIONS.entries()) {
      const files = await libraries(manifest, minecraft, cache);
      for (const command of javas) {
        // A folder of its own each time. Java reads its options in the system's code page, so the
        // launcher gives a folder with other letters no agent.
        const folder = join(work, `Oyun Açık ${minecraft}`.replace("ı", "i"));
        rmSync(folder, { recursive: true, force: true });
        mkdirSync(folder);
        writeFileSync(join(folder, "agent.jar"), readFileSync(jar));
        writeFileSync(join(folder, "00000000000000aa.png"), "00000000000000aa");
        writeFileSync(join(folder, "00000000000000bb.png"), "00000000000000bb");
        writeFileSync(
          join(folder, "list"),
          `${digest("tilki_42")} 00000000000000aa\n${digest("kurt")} 00000000000000bb\n`,
        );
        const newList = at === 0 || at === VERSIONS.length - 1;
        const said = java(command, [
          `-javaagent:${join(folder, "agent.jar")}`,
          `-Dcheck.newList=${newList}`,
          "-cp",
          classes,
          "gg.projects.capes.Check",
          folder,
          ...files,
        ]);
        console.log(
          `cape agent, Minecraft ${minecraft}, ${command}: ${said.trim().split("\n").at(-1)}`,
        );
      }
    }
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(resolve(process.argv[1])).href) {
  run(async () => {
    const [command, ...rest] = process.argv.slice(2);
    const { flags, positional } = parseArgs(rest, {
      out: "string",
      cache: "string",
      java: "string",
    });
    if (positional.length) throw new UsageError(`unexpected ${positional.join(" ")}`);
    const out = resolve(flags.out ?? join(ROOT, "apps", "launcher", "src-tauri", "overlay"));
    if (command === "build") {
      const entry = buildAgent(out);
      console.log(`${join(out, entry.file)} (${entry.size} bytes)`);
    } else if (command === "test") {
      await testAgent({
        out,
        cache: flags.cache ? resolve(flags.cache) : undefined,
        javas: flags.java?.split(","),
      });
    } else throw new UsageError(command ? `unknown command ${command}` : "no command");
  }, USAGE);
}
