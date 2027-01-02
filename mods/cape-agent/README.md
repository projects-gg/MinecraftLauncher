# Crew capes without the overlay mod

A small Java agent the launcher starts a game with when our overlay mod is not in it: vanilla, Forge,
NeoForge, Quilt and Fabric of every Minecraft version from 1.7.6 on (CREW-CAPE). Games with the overlay
draw the capes themselves (`mods/projects-overlay`), since Java uses no AOT cache beside an agent.

## How it works

The game asks Mojang's authlib which skin and cape a player wears. That library is not obfuscated, and
its methods have had two shapes since 1.7.6:

| authlib | Minecraft | Methods |
| --- | --- | --- |
| 1.5 to 5 | 1.7.6 to 1.20.2 | `getTextures(profile, requireSecure)` |
| 6 and newer | 1.20.3 and newer | `getPackedTextures(profile)`, later `unpackTextures(property)` |

`Patch` wraps them while the class loads and `Capes` adds the crew's cape to the answer. The skin stays
as it is. In the newer shape the second method does not know the player, so the cape travels in the
property's name.

The launcher keeps the folder the jar lies in (`<data>/cache/capes/`, `capes/agent.rs`): `list` has
`<digest of a player's name> <cape>` on each line, `<cape>.png` are the pictures. The agent looks at
the list every 10 seconds and hands the pictures to the game on 127.0.0.1, as it reads textures over
HTTP only. A player who changes their cape is seen with the new one after they join again.

Nothing here can stop a game: a class that looks different is left alone, and every failure means no
cape. It sends nothing anywhere.

## Build and test

```
node scripts/release/cape-agent.mjs build --out <dir>
node scripts/release/cape-agent.mjs test --out <dir>
```

The test runs the jar in front of Mojang's own library of twelve Minecraft versions. Releases build it
with the overlay's jars (`scripts/release/overlay-jars.mjs`).
