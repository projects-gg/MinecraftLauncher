//! The crashes players of 2.2.19 had (Analytics Engine, 21-24 Dec 2026), each written as the game
//! writes it and taken through the dialog's whole way: the analyzer, the mods folder, the streak
//! and the step. The texts are made up after the formats of the game, the loaders and the JVM (no
//! player's log); each case first checks that it leaves the trace usage data had.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use super::next::checks_files_too;
use super::*;
use crate::instance::crash_options::{CrashOptions, OptionsFix};
use crate::mods::check::{CheckEnvironment, check_mods};
use crate::mods::repair::RepairContext;
use crate::mods::rollback::HeldFiles;
use crate::mods::scan::test_jars::fabric_json;
use crate::mods::scan::{ModSnapshot, ScannedJar};
use crate::mods::test_support::zip_bytes;

struct Case {
    row: &'static str,
    output: String,
    report: Option<String>,
    exit: i32,
    /// The window had shown.
    shown: bool,
    /// It never left its loading.
    startup: bool,
    macos: bool,
    env: CheckEnvironment,
    /// File name, contents.
    jars: Vec<(&'static str, Vec<u8>)>,
    packs: u32,
    /// Forge's own loading screen is on.
    splash: bool,
    /// The mod that causes it, by file: off, the game works.
    culprit: Option<&'static str>,
    /// The kind and the trace usage data had.
    trace: &'static str,
    /// What the player gets, crash after crash.
    steps: &'static str,
}

fn env(loader: LoaderKind, minecraft: &str) -> CheckEnvironment {
    CheckEnvironment {
        minecraft: minecraft.to_owned(),
        loader,
        loader_version: Some(
            match loader {
                LoaderKind::Fabric => "0.18.4",
                LoaderKind::Forge => "14.23.5.2860",
                _ => "21.1.200",
            }
            .to_owned(),
        ),
        java_major: Some(if minecraft == "1.12.2" { 8 } else { 25 }),
    }
}

fn jar(id: &str, version: &str, extra: &str, files: &[&str]) -> Vec<u8> {
    let json = fabric_json(id, version, extra);
    let mut entries: Vec<(&str, &[u8])> = vec![("fabric.mod.json", json.as_bytes())];
    entries.extend(files.iter().map(|f| (*f, &b"x"[..])));
    zip_bytes(&entries)
}

fn report(description: &str, stack: &str) -> String {
    format!(
        "---- Minecraft Crash Report ----\n// Oops.\n\nTime: 2026-12-23 07:57:28\nDescription: {description}\n\n{stack}\n\n\nA detailed walkthrough of the error, its code path and all known details is as follows:\n---------------------------------------------------------------------------------------\n\n-- System Details --\nDetails:\n\tMinecraft Version: 26.1.2\n"
    )
}

/// A JVM fatal error log on macOS, on a Java thread of the game's.
fn mac_fatal(address: &str, java_frames: &str) -> String {
    format!(
        "#\n# A fatal error has been detected by the Java Runtime Environment:\n#\n#  SIGSEGV (0xb) at pc=0x00007ff80c3a1d1d, pid=812, tid=0x0000000000002803\n#\n# JRE version: Java(TM) SE Runtime Environment (8.0_51-b16) (build 1.8.0_51-b16)\n# Java VM: Java HotSpot(TM) 64-Bit Server VM (25.51-b03 mixed mode bsd-amd64 compressed oops)\n# Problematic frame:\n# C  [libobjc.A.dylib+0x5d1d]  objc_msgSend+0x1d\n#\n\n---------------  T H R E A D  ---------------\n\nCurrent thread (0x00007fa1d3808800):  JavaThread \"Client thread\" [_thread_in_native, id=10243, stack(0x000070000be4e000,0x000070000bf4e000)]\n\nsiginfo: si_signo: 11 (SIGSEGV), si_code: 1 (SEGV_MAPERR), si_addr: {address}\n\nNative frames: (J=compiled Java code, j=interpreted, Vv=VM code, C=native code)\nC  [libobjc.A.dylib+0x5d1d]  objc_msgSend+0x1d\nC  [liblwjgl.dylib+0x1a2b]  Java_org_lwjgl_opengl_MacOSXContextImplementation_setView+0x8f\n\nJava frames: (J=compiled Java code, j=interpreted, Vv=VM code)\n{java_frames}\n\n---------------  P R O C E S S  ---------------\n"
    )
}

const SET_VIEW: &str = "j  org.lwjgl.opengl.MacOSXContextImplementation.setView(Ljava/nio/ByteBuffer;Ljava/nio/ByteBuffer;)V+0\nj  org.lwjgl.opengl.MacOSXContextImplementation.makeCurrent(Lorg/lwjgl/opengl/PeerInfo;Ljava/nio/ByteBuffer;)V+7\nj  org.lwjgl.opengl.ContextGL.makeCurrent()V+38\n";

fn cases() -> Vec<Case> {
    let forge_1122 = || env(LoaderKind::Forge, "1.12.2");
    let fabric = || env(LoaderKind::Fabric, "26.1.2");
    let own = |id: &str| jar(id, "1.0.0", "", &[]);
    let launchwrapper = "[12:00:01] [main/INFO] [LaunchWrapper]: Loading tweak class name org.spongepowered.asm.launch.MixinTweaker\n[12:00:02] [Client thread/INFO] [minecraft/Minecraft]: LWJGL Version: 2.9.2\n";
    vec![
        Case {
            row: "A setView in init",
            output: launchwrapper.to_owned(),
            report: Some(mac_fatal(
                "0x0000000000000010",
                &format!("{SET_VIEW}j  org.lwjgl.opengl.DrawableGL.makeCurrent()V+11\nj  org.lwjgl.opengl.SharedDrawable.makeCurrent()V+1\nj  net.minecraftforge.fml.client.SplashProgress.start()V+594\nj  net.minecraftforge.fml.client.FMLClientHandler.beginMinecraftLoading(Lnet/minecraft/client/Minecraft;)V+31\nj  net.minecraft.client.Minecraft.func_71384_a()V+412\nj  net.minecraft.client.Minecraft.func_99999_d()V+6\nj  net.minecraft.client.main.Main.main([Ljava/lang/String;)V+1119\n"),
            )),
            exit: 134,
            shown: true,
            startup: true,
            macos: true,
            env: forge_1122(),
            jars: vec![("foo-1.0.jar", own("foo"))],
            packs: 0,
            culprit: None,
            splash: true,
            trace: "Unknown | native/system | from MacOSXContextImplementation::setView in Minecraft::func_71384_a",
            steps: "cover Splash -> play again -> play again -> left Support -> left Support",
        },
        Case {
            row: "A setView in createDisplay",
            output: launchwrapper.to_owned(),
            report: Some(mac_fatal(
                "0x00007fa200000001",
                &format!("{SET_VIEW}j  org.lwjgl.opengl.DrawableGL.makeCurrent()V+11\nj  org.lwjgl.opengl.Display.makeCurrentAndSetSwapInterval()V+0\nj  org.lwjgl.opengl.Display.create(Lorg/lwjgl/opengl/PixelFormat;)V+9\nj  net.minecraft.client.Minecraft.func_175609_am()V+28\nj  net.minecraft.client.Minecraft.func_71384_a()V+230\nj  net.minecraft.client.main.Main.main([Ljava/lang/String;)V+1119\n"),
            )),
            exit: 134,
            shown: true,
            startup: true,
            macos: true,
            env: forge_1122(),
            jars: vec![("foo-1.0.jar", own("foo"))],
            packs: 0,
            culprit: None,
            splash: false,
            trace: "Unknown | native/system | from MacOSXContextImplementation::setView in Minecraft::func_175609_am",
            steps: "cover Again -> play again -> play again -> left Support -> left Support",
        },
        Case {
            row: "A class LaunchWrapper did not find",
            output: launchwrapper.to_owned(),
            report: Some(report(
                "There was a severe problem during mod loading that has caused the game to fail",
                "net.minecraftforge.fml.common.LoaderException: java.lang.NoClassDefFoundError: baubles/api/IBauble\n\tat net.minecraftforge.fml.common.LoadController.transition(LoadController.java:163)\n\tat net.minecraftforge.fml.common.Loader.preinitializeMods(Loader.java:559)\n\tat net.minecraftforge.fml.client.FMLClientHandler.beginMinecraftLoading(FMLClientHandler.java:233)\n\tat net.minecraft.client.Minecraft.func_71384_a(Minecraft.java:480)\n\tat net.minecraft.client.main.Main.main(SourceFile:113)\nCaused by: java.lang.NoClassDefFoundError: baubles/api/IBauble\n\tat java.lang.ClassLoader.defineClass1(Native Method)\n\tat java.lang.ClassLoader.defineClass(ClassLoader.java:760)\n\tat net.minecraft.launchwrapper.LaunchClassLoader.findClass(LaunchClassLoader.java:182)\n\t... 31 more\nCaused by: java.lang.ClassNotFoundException: baubles.api.IBauble\n\tat net.minecraft.launchwrapper.LaunchClassLoader.findClass(LaunchClassLoader.java:191)\n\tat java.lang.ClassLoader.loadClass(ClassLoader.java:424)\n\t... 35 more\nCaused by: java.lang.NullPointerException\n\tat net.minecraft.launchwrapper.LaunchClassLoader.findClass(LaunchClassLoader.java:182)\n\t... 37 more",
            ) + "\tFML: MCP 9.42 Powered by Forge 14.23.5.2860 5 mods loaded, 5 mods active\n\tStates: 'U' = Unloaded 'L' = Loaded 'C' = Constructed 'H' = Pre-initialized 'I' = Initialized 'J' = Post-initialized 'A' = Available 'D' = Disabled 'E' = Errored\n\n\t| State | ID | Version | Source | Signature |\n\t|:----- |:-- |:------- |:------ |:--------- |\n\t| LC | minecraft | 1.12.2 | minecraft.jar | None |\n\t| LCE | foo | 1.0.0 | foo-1.0.jar | None |\n"),
            exit: 1,
            shown: true,
            startup: true,
            macos: true,
            env: forge_1122(),
            jars: vec![("foo-1.0.jar", own("foo"))],
            packs: 0,
            culprit: Some("foo-1.0.jar"),
            splash: false,
            trace: "ModError | java/ClassNotFoundException/mod | There was a severe problem during mod loading that has caused the game to fail",
            steps: "Repair -> TurnOff -> ok",
        },
        Case {
            row: "A LaunchWrapper gave up",
            output: "[12:00:01] [main/INFO] [LaunchWrapper]: Loading tweak class name org.spongepowered.asm.launch.MixinTweaker\n[12:00:03] [main/ERROR] [LaunchWrapper]: Unable to launch\njava.lang.reflect.InvocationTargetException\n\tat sun.reflect.NativeMethodAccessorImpl.invoke0(Native Method)\n\tat net.minecraft.launchwrapper.Launch.launch(Launch.java:135)\n\tat net.minecraft.launchwrapper.Launch.main(Launch.java:28)\nCaused by: java.lang.NullPointerException\n\tat org.spongepowered.asm.service.mojang.MixinServiceLaunchWrapper.init(MixinServiceLaunchWrapper.java:140)\n\tat com.example.foo.core.FooTweaker.injectIntoClassLoader(FooTweaker.java:22)\n".to_owned(),
            report: None,
            exit: 1,
            shown: false,
            startup: true,
            macos: true,
            env: forge_1122(),
            jars: vec![("foo-1.0.jar", jar("foo", "1.0", "", &["com/example/foo/core/FooTweaker.class"]))],
            packs: 0,
            culprit: Some("foo-1.0.jar"),
            splash: false,
            trace: "ModError | exit/1 | mixin NullPointerException",
            steps: "play again -> TurnOff -> ok",
        },
        Case {
            row: "B a mixin that no longer fits",
            output: "[12:00:01] [main/INFO]: Loading Minecraft 26.1.2 with Fabric Loader 0.18.4\n".to_owned(),
            report: Some(report(
                "Initializing game",
                "java.lang.RuntimeException: Mixin transformation of net.minecraft.client.renderer.LevelRenderer failed\n\tat net.fabricmc.loader.impl.launch.knot.KnotClassDelegate.getPostMixinClassByteArray(KnotClassDelegate.java:427)\n\tat net.minecraft.client.Minecraft.<init>(Minecraft.java:601)\nCaused by: org.spongepowered.asm.mixin.transformer.throwables.MixinTransformerError: An unexpected critical error was encountered\n\tat org.spongepowered.asm.mixin.transformer.MixinProcessor.applyMixins(MixinProcessor.java:392)\nCaused by: org.spongepowered.asm.mixin.throwables.MixinApplyError: Mixin [foo.mixins.json:LevelRendererMixin from mod foo] from phase [DEFAULT] in config [foo.mixins.json] FAILED during APPLY\n\tat org.spongepowered.asm.mixin.transformer.MixinProcessor.handleMixinError(MixinProcessor.java:638)\nCaused by: org.spongepowered.asm.mixin.injection.throwables.InvalidInjectionException: Critical injection failure: @Inject annotation on onRender could not find any targets matching 'renderLevel' in net.minecraft.client.renderer.LevelRenderer. [PREINJECT Applicator Phase -> foo.mixins.json:LevelRendererMixin from mod foo -> Prepare Injections]\n\tat org.spongepowered.asm.mixin.injection.struct.InjectionInfo.validateTargets(InjectionInfo.java:656)",
            )),
            exit: -1,
            shown: true,
            startup: true,
            macos: false,
            env: fabric(),
            jars: vec![
                ("foo-1.0.jar", jar("foo", "1.0.0", r#""mixins": ["foo.mixins.json"]"#, &["foo.mixins.json"])),
                ("bar-1.0.jar", own("bar")),
            ],
            packs: 1,
            culprit: Some("foo-1.0.jar"),
            splash: false,
            trace: "ModError | java/InvalidInjectionException/mod | Initializing game",
            steps: "Repair -> TurnOff -> ok",
        },
        Case {
            row: "B a mod in the server's loop",
            output: "[12:00:01] [Render thread/INFO]: Loaded 1290 advancements\n".to_owned(),
            report: Some(report(
                "Exception in server tick loop",
                "com.example.foo.FooException: bad state\n\tat com.example.foo.FooTicker.tick(FooTicker.java:41)\n\tat net.minecraft.server.MinecraftServer.tickChildren(MinecraftServer.java:1034)\n\tat net.minecraft.server.MinecraftServer.runServer(MinecraftServer.java:761)",
            )),
            exit: -1,
            shown: true,
            startup: false,
            macos: false,
            env: fabric(),
            jars: vec![
                ("foo-1.0.jar", jar("foo", "1.0.0", "", &["com/example/foo/FooTicker.class"])),
                ("bar-1.0.jar", own("bar")),
            ],
            packs: 1,
            culprit: Some("foo-1.0.jar"),
            splash: false,
            trace: "ModCrash | java/other/mod | Exception in server tick loop",
            steps: "play again -> TurnOff -> ok",
        },
        Case {
            row: "C a mod's own start",
            output: "[12:00:01] [main/INFO]: Loading Minecraft 26.1.2 with Fabric Loader 0.18.4\n".to_owned(),
            report: Some(report(
                "Initializing game",
                "java.lang.RuntimeException: Could not execute entrypoint stage 'client' due to errors, provided by 'foo' at 'com.example.foo.FooClient'!\n\tat net.fabricmc.loader.impl.FabricLoaderImpl.lambda$invokeEntrypoints$0(FabricLoaderImpl.java:403)\n\tat net.minecraft.client.Minecraft.<init>(Minecraft.java:601)\nCaused by: java.lang.RuntimeException: no config\n\tat com.example.foo.FooClient.onInitializeClient(FooClient.java:12)",
            )),
            exit: -1,
            shown: true,
            startup: true,
            macos: false,
            env: fabric(),
            jars: vec![
                ("foo-1.0.jar", jar("foo", "1.0.0", "", &["com/example/foo/FooClient.class"])),
                ("bar-1.0.jar", own("bar")),
            ],
            packs: 1,
            culprit: Some("foo-1.0.jar"),
            splash: false,
            trace: "ModError | java/RuntimeException/mod | Initializing game",
            steps: "Repair -> TurnOff -> ok",
        },
        Case {
            row: "D a class no jar has",
            output: "[12:00:01] [main/INFO]: Loading Minecraft 26.1.2 with Fabric Loader 0.18.4\n".to_owned(),
            report: Some(report(
                "Initializing game",
                "java.lang.RuntimeException: Could not execute entrypoint stage 'client' due to errors, provided by 'foo' at 'com.example.foo.FooClient'!\n\tat net.fabricmc.loader.impl.FabricLoaderImpl.lambda$invokeEntrypoints$0(FabricLoaderImpl.java:403)\n\tat net.minecraft.client.Minecraft.<init>(Minecraft.java:601)\nCaused by: java.lang.NoClassDefFoundError: me/shedaniel/clothconfig2/api/ConfigBuilder\n\tat com.example.foo.FooClient.onInitializeClient(FooClient.java:12)\nCaused by: java.lang.ClassNotFoundException: me.shedaniel.clothconfig2.api.ConfigBuilder\n\tat net.fabricmc.loader.impl.launch.knot.KnotClassDelegate.loadClass(KnotClassDelegate.java:226)\n\t... 9 more",
            )),
            exit: -1,
            shown: true,
            startup: true,
            macos: false,
            env: fabric(),
            jars: vec![
                ("foo-1.0.jar", jar("foo", "1.0.0", "", &["com/example/foo/FooClient.class"])),
                ("bar-1.0.jar", own("bar")),
            ],
            packs: 1,
            culprit: Some("foo-1.0.jar"),
            splash: false,
            trace: "MissingDependency | java/ClassNotFoundException/mod | Initializing game",
            steps: "cover Repair -> ok",
        },
        Case {
            row: "D Xaero's file",
            output: "[12:00:01] [Render thread/INFO]: Loaded 1290 advancements\n".to_owned(),
            report: Some(report(
                "Unexpected error",
                "java.lang.RuntimeException: java.io.FileNotFoundException: C:\\Users\\x\\xaero\\minimap\\w\\waypoints.txt (The system cannot find the path specified)\n\tat xaero.hud.minimap.world.io.MinimapWorldManagerIO.saveWorld(MinimapWorldManagerIO.java:142)\n\tat xaero.common.XaeroMinimapSession.tryCleanup(XaeroMinimapSession.java:110)\n\tat net.minecraft.client.Minecraft.runTick(Minecraft.java:1400)\nCaused by: java.io.FileNotFoundException: C:\\Users\\x\\xaero\\minimap\\w\\waypoints.txt (The system cannot find the path specified)\n\tat java.base/java.io.FileOutputStream.open0(Native Method)\n\tat xaero.hud.minimap.world.io.MinimapWorldManagerIO.saveWorld(MinimapWorldManagerIO.java:120)",
            )),
            exit: -1,
            shown: true,
            startup: false,
            macos: false,
            env: fabric(),
            jars: vec![
                ("xaerominimap-25.jar", jar("xaerominimap", "25.2.0", "", &["xaero/hud/minimap/world/io/MinimapWorldManagerIO.class", "xaero/common/XaeroMinimapSession.class"])),
                ("bar-1.0.jar", own("bar")),
            ],
            packs: 0,
            culprit: Some("xaerominimap-25.jar"),
            splash: false,
            trace: "ModCrash | java/FileNotFoundException/xaero | Unexpected error",
            steps: "play again -> TurnOff -> ok",
        },
        Case {
            row: "E a mod in the game's loop",
            output: "[12:00:01] [Render thread/INFO]: Loaded 1290 advancements\n".to_owned(),
            report: Some(report(
                "Unexpected error",
                "java.lang.IndexOutOfBoundsException: Index 3 out of bounds for length 3\n\tat java.base/jdk.internal.util.Preconditions.outOfBounds(Preconditions.java:100)\n\tat com.example.foo.FooScreen.pick(FooScreen.java:88)\n\tat net.minecraft.client.gui.screens.Screen.render(Screen.java:120)\n\tat net.minecraft.client.Minecraft.runTick(Minecraft.java:1400)",
            )),
            exit: -1,
            shown: true,
            startup: false,
            macos: false,
            env: fabric(),
            jars: vec![
                ("foo-1.0.jar", jar("foo", "1.0.0", "", &["com/example/foo/FooScreen.class"])),
                ("bar-1.0.jar", own("bar")),
            ],
            packs: 1,
            culprit: Some("foo-1.0.jar"),
            splash: false,
            trace: "ModCrash | java/IndexOutOfBoundsException/mod | Unexpected error",
            steps: "play again -> TurnOff -> ok",
        },
        Case {
            row: "E Architectury at the start",
            output: "[12:00:01] [main/INFO]: Loading Minecraft 26.1.2 with Fabric Loader 0.18.4\n".to_owned(),
            report: Some(report(
                "Initializing game",
                "java.lang.RuntimeException: Could not execute entrypoint stage 'main' due to errors, provided by 'architectury' at 'dev.architectury.init.fabric.ArchitecturyFabric'!\n\tat net.fabricmc.loader.impl.FabricLoaderImpl.lambda$invokeEntrypoints$0(FabricLoaderImpl.java:403)\n\tat net.minecraft.client.Minecraft.<init>(Minecraft.java:601)\nCaused by: java.lang.UnsupportedOperationException\n\tat java.base/java.util.ImmutableCollections.uoe(ImmutableCollections.java:142)\n\tat dev.architectury.registry.fabric.Tabs.append(Tabs.java:30)",
            )),
            exit: 1,
            shown: true,
            startup: true,
            macos: true,
            env: fabric(),
            jars: vec![
                ("architectury-20.jar", jar("architectury", "20.0.1", "", &["dev/architectury/registry/fabric/Tabs.class"])),
                ("foo-1.0.jar", jar("foo", "1.0.0", r#""depends": {"architectury": "*"}"#, &[])),
            ],
            packs: 0,
            culprit: Some("architectury-20.jar"),
            splash: false,
            trace: "ModError | java/UnsupportedOperationException/architectury | Initializing game",
            steps: "Repair -> Search -> ok",
        },
        Case {
            row: "C the computer's memory",
            output: "[12:00:01] [Render thread/INFO]: Loaded 1290 advancements\n".to_owned(),
            report: Some("#\n# There is insufficient memory for the Java Runtime Environment to continue.\n# Native memory allocation (mmap) failed to map 262144 bytes. Error detail: G1 virtual space\n# Possible reasons:\n#   The system is out of physical RAM or swap space\n#\n#  Out of Memory Error (os_windows.cpp:3707), pid=4242, tid=5555\n#\n# JRE version: OpenJDK Runtime Environment (25.0.1+8) (build 25.0.1+8-LTS)\n# Java VM: OpenJDK 64-Bit Server VM (25.0.1+8-LTS, mixed mode, sharing, tiered, compressed oops, g1 gc, windows-amd64)\n".to_owned()),
            exit: 1,
            shown: true,
            startup: false,
            macos: false,
            env: fabric(),
            jars: vec![("foo-1.0.jar", own("foo"))],
            packs: 1,
            culprit: None,
            splash: false,
            trace: "MemoryReserve | native/jvm",
            steps: "options Packs -> left FewerMods -> left FewerMods -> left FewerMods -> left FewerMods",
        },
        Case {
            row: "E a mod that needs another",
            output: "[12:00:01] [main/ERROR]: Incompatible mods found!\nnet.fabricmc.loader.impl.FormattedException: Some of your mods are incompatible with the game or each other!\nA potential solution has been determined, this may resolve your problem:\n\t - Install bar, version 2.0 or later.\nMore details:\n\t - Mod 'foo name' (foo) 1.0.0 requires version 2.0 or later of bar, which is missing!\n".to_owned(),
            report: None,
            exit: 1,
            shown: false,
            startup: true,
            macos: true,
            env: fabric(),
            jars: vec![("foo-1.0.jar", jar("foo", "1.0.0", r#""depends": {"bar": ">=2.0"}"#, &[]))],
            packs: 0,
            culprit: Some("foo-1.0.jar"),
            splash: false,
            trace: "MissingDependency | exit/1",
            // A mod the launcher does not know by its id: offered, not taken.
            steps: "Repair -> TurnOff -> ok",
        },
        Case {
            row: "E the sound device",
            output: "[12:00:01] [Render thread/INFO]: Setting user: Steve\n".to_owned(),
            report: None,
            exit: NOT_RESPONDING_EXIT,
            shown: true,
            startup: true,
            macos: false,
            env: fabric(),
            jars: vec![("foo-1.0.jar", own("foo"))],
            packs: 0,
            culprit: None,
            splash: false,
            trace: "NotResponding | exit/hung | frozen at JNI::invokePPP in Library::init",
            steps: "play again -> left Sound -> left Support -> left Support -> left Support",
        },
    ]
}

/// The mods folder of a case, without the files in `off`.
fn folder(case: &Case, off: &[String]) -> ModSnapshot {
    ModSnapshot::new(
        "mods",
        case.jars
            .iter()
            .map(|(name, bytes)| {
                let name = if off.iter().any(|f| f == name) {
                    format!("{name}.disabled")
                } else {
                    (*name).to_owned()
                };
                ScannedJar::from_bytes(&name, bytes)
            })
            .collect(),
    )
}

fn diagnose(case: &Case, mods: &ModSnapshot) -> (CrashDiagnosis, ModAnswer) {
    let hung = Freeze {
        pid: 1,
        time_ms: 1_000_000,
        blocked_ms: 20_000,
        in_world: false,
        heap_used_mb: 300,
        heap_max_mb: 4096,
        gc_ms: 0,
        held_ms: 0,
        recovered: false,
        sample_ms: 10_000,
        state: "RUNNABLE".to_owned(),
        stack: "\tat org.lwjgl.system.JNI.invokePPP(Native Method)\n\tat org.lwjgl.openal.ALC10.nalcOpenDevice(ALC10.java:100)\n\tat com.mojang.blaze3d.audio.Library.init(Library.java:90)\n\tat net.minecraft.client.sounds.SoundEngine.loadLibrary(SoundEngine.java:180)\n".to_owned(),
        owner: String::new(),
    };
    let mut d = analyze_crash(&CrashInput {
        output: &case.output,
        crash_report: case.report.as_deref(),
        exit_code: Some(case.exit),
        runtime: Duration::from_secs(40),
        java_major: case.env.java_major,
        required_java: case.env.java_major,
        window_shown: case.shown,
        freeze: (case.exit == NOT_RESPONDING_EXIT).then_some(&hung),
        system_memory_mb: Some(16 * 1024),
        macos: case.macos,
        ..CrashInput::default()
    });
    let names_none = matches!(
        d.kind,
        CrashKind::GraphicsDriver | CrashKind::NotResponding | CrashKind::MemoryReserve
    );
    if names_none {
        return (d, ModAnswer::default());
    }
    attribute_crash(&mut d, mods, &case.env);
    let origins = HashMap::new();
    let held = HeldFiles::default();
    let ctx = RepairContext {
        env: &case.env,
        origins: &origins,
        has_pack: false,
        pack_upgrades: false,
        held: &held,
    };
    let check = check_mods(mods, &case.env, &origins);
    let answer = mods_answer(&d, mods, &check, &ctx, &HashSet::new());
    (d, answer)
}

fn facts(
    case: &Case,
    d: &CrashDiagnosis,
    answer: &ModAnswer,
    repeated: u32,
    options: CrashOptions,
    tried: CrashTried,
) -> StepFacts {
    StepFacts {
        kind: d.kind,
        advice: d.advice,
        graphics: d.trace.near_graphics(),
        shaders: d.trace.in_shaders(),
        mipmaps: d.trace.mipmaps,
        java_report: d.trace.sig.starts_with("java/"),
        opening: d.trace.opening,
        startup: case.startup,
        repeated,
        macos: case.macos,
        modded: true,
        own_mods: true,
        search_on: true,
        rollback: false,
        repair: answer.repair,
        repair_sure: answer.repair_sure,
        issues_ignored: false,
        turn_off: answer.turn_off.is_some(),
        turn_off_needed: answer.turn_off_needed,
        turn_off_weak: answer.turn_off_weak.is_some(),
        one_off: d.advice == Some(CrashAdvice::MacWindow),
        closed: d.trace.closed,
        reset_args: false,
        memory: false,
        custom_java: false,
        options,
        tried,
    }
}

/// What the player gets, crash after crash, when they press the dialog's main button each time and
/// Modrinth has no newer version of any mod (it has the libraries): the steps up to the one that
/// ends it (`ok`), at most five.
fn walk(case: &Case) -> Vec<String> {
    let mut off: Vec<String> = Vec::new();
    let mut options = CrashOptions {
        packs: case.packs,
        splash: case.splash,
        ..CrashOptions::default()
    };
    let mut tried = CrashTried::default();
    let (mut seen, mut repeated) = (String::new(), 0);
    let mut said = Vec::new();
    for _ in 0..5 {
        let mods = folder(case, &off);
        let (d, answer) = diagnose(case, &mods);
        // The launcher's streak: the same crash is its kind, trace, place and first suspect.
        let first = d.suspects.first().and_then(|s| s.mod_id.clone());
        let signature = format!("{:?}|{}|{:?}|{first:?}", d.kind, d.trace.sig, d.trace.phase);
        if signature == seen {
            repeated += 1;
        } else {
            (seen, repeated) = (signature, 1);
            tried = CrashTried {
                covered: tried.covered,
                ..CrashTried::default()
            };
        }
        let facts = facts(case, &d, &answer, repeated, options, tried);
        let step = next_step(&facts);
        if checks_files_too(&facts, step) {
            tried.files = true;
        }
        said.push(match step {
            CrashStep::PlayAgain { left: None } => "play again".to_owned(),
            CrashStep::PlayAgain { left: Some(left) } => format!("left {left:?}"),
            CrashStep::Options { fix, .. } => format!("options {fix:?}"),
            CrashStep::Cover { by } => format!("cover {by:?}"),
            step => format!("{step:?}"),
        });
        let mut ended = false;
        match step {
            CrashStep::TurnOff => {
                let file = answer.turn_off.or(answer.turn_off_weak).expect("a file");
                ended = case.culprit == Some(file.as_str());
                off.push(file);
            }
            CrashStep::Search => {
                tried.search = true;
                ended = case.culprit.is_some();
            }
            CrashStep::Files => tried.files = true,
            CrashStep::Repair => tried.repair = true,
            CrashStep::Cover { by } => {
                tried.covered = true;
                match by {
                    CoverBy::Again => {}
                    CoverBy::Repair => ended = true,
                    CoverBy::Splash => options.splash = false,
                }
            }
            CrashStep::Options {
                fix: OptionsFix::Packs,
                ..
            } => options.packs = 0,
            CrashStep::PlayAgain {
                left: Some(CrashLeft::Driver | CrashLeft::MacUpdate),
            } => tried.driver = true,
            _ => {}
        }
        if ended {
            said.push("ok".to_owned());
            break;
        }
    }
    said
}

/// The trace each crash of 2.2.19 left, and what the player gets for it now.
#[test]
fn every_crash_of_2_2_19_ends() {
    let mut wrong = Vec::new();
    for case in cases() {
        let (d, _) = diagnose(&case, &folder(&case, &[]));
        let trace = [
            Some(d.trace.sig.as_str()),
            d.trace.phase,
            d.trace.at.as_deref(),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" | ");
        let trace = format!("{:?} | {trace}", d.kind);
        let steps = walk(&case).join(" -> ");
        if trace != case.trace || steps != case.steps {
            wrong.push(format!("{}\n    {trace}\n    {steps}", case.row));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// A start of a Fabric game with one mod of the player's, `foo`, that needs `needs`.
fn start(needs: &str, output: &str) -> Case {
    Case {
        row: "",
        output: output.to_owned(),
        report: None,
        exit: 1,
        shown: false,
        startup: true,
        macos: false,
        env: env(LoaderKind::Fabric, "1.21.1"),
        jars: vec![(
            "foo-1.0.jar",
            jar(
                "foo",
                "1.0.0",
                &format!(r#""depends": {{"{needs}": "*"}}"#),
                &[],
            ),
        )],
        packs: 0,
        splash: false,
        culprit: None,
        trace: "",
        steps: "",
    }
}

fn first_step(case: &Case) -> (ModAnswer, CrashStep) {
    let (d, answer) = diagnose(case, &folder(case, &[]));
    let facts = facts(
        case,
        &d,
        &answer,
        1,
        CrashOptions::default(),
        CrashTried::default(),
    );
    (answer, next_step(&facts))
}

const OPENING: &str = "[12:00:01] [main/INFO]: Loading Minecraft 1.21.1 with Fabric Loader 0.18.4\n[12:00:02] [main/INFO]: Loading 2 mods:\n[12:00:05] [Render thread/INFO]: Setting user: Steve\n";

/// What Fabric Loader leaves when `foo` misses `needs`.
fn loader_failure(needs: &str) -> String {
    format!(
        "[12:00:01] [main/INFO]: Loading Minecraft 1.21.1 with Fabric Loader 0.18.4\n[12:00:01] [main/ERROR]: Incompatible mods found!\nnet.fabricmc.loader.impl.FormattedException: Some of your mods are incompatible with the game or each other!\nA potential solution has been determined, this may resolve your problem:\n\t - Install {needs}, any version.\nMore details:\n\t - Mod 'Foo' (foo) 1.0.0 requires any version of {needs}, which is missing!\n\tat net.fabricmc.loader.impl.FormattedException.ofLocalized(FormattedException.java:51)\n\tat net.fabricmc.loader.impl.FabricLoaderImpl.load(FabricLoaderImpl.java:198)\n\tat net.fabricmc.loader.impl.launch.knot.KnotClient.main(KnotClient.java:23)\n"
    )
}

/// A library the launcher knows comes back unasked; an id it does not know could be anybody's mod
/// on Modrinth, so that repair is offered in the dialog.
#[test]
fn only_a_known_library_comes_unasked() {
    let cover = CrashStep::Cover {
        by: CoverBy::Repair,
    };
    for (needs, step) in [
        ("cloth-config", cover),
        ("fabric-events-interaction-v0", cover),
        ("geckolib", cover),
        ("somelib", CrashStep::Repair),
    ] {
        let (answer, got) = first_step(&start(needs, &loader_failure(needs)));
        assert!(answer.repair, "{needs}");
        assert_eq!(answer.repair_sure, step == cover, "{needs}");
        assert_eq!(got, step, "{needs}");
    }
}

/// A game closed in Windows' Task Manager while it opens ends with 1 and says nothing: whatever
/// the mods folder looks like and whatever the game logged on its way, it does not start again by
/// itself.
#[test]
fn a_game_closed_from_outside_never_starts_again_by_itself() {
    let lived_through = format!(
        "[12:00:03] [main/WARN]: Could not load an optional integration\njava.lang.ClassNotFoundException: me.shedaniel.clothconfig2.api.ConfigBuilder\n\tat net.fabricmc.loader.impl.launch.knot.KnotClassDelegate.loadClass(KnotClassDelegate.java:226)\n{}{}",
        OPENING,
        "[12:00:06] [Render thread/INFO]: Backend library: LWJGL version 3.3.3\n".repeat(6)
    );
    // Killed right after a warning with its stack: modded starts print many.
    let warned = format!(
        "{OPENING}[12:00:07] [Worker-Main-3/WARN]: Could not load an optional integration\njava.lang.ClassNotFoundException: me.shedaniel.clothconfig2.api.ConfigBuilder\n\tat net.fabricmc.loader.impl.launch.knot.KnotClassDelegate.loadClass(KnotClassDelegate.java:226)\n\tat net.fabricmc.loader.impl.launch.knot.KnotClassLoader.loadClass(KnotClassLoader.java:119)\nCaused by: java.io.IOException: gone\n\t... 9 more\n"
    );
    for output in [OPENING, "", &lived_through, &warned] {
        for needs in ["minecraft", "cloth-config"] {
            let case = start(needs, output);
            let (d, answer) = diagnose(&case, &folder(&case, &[]));
            assert!(d.trace.closed, "{needs}: {output}");
            // The repair is still offered where there is one.
            assert_eq!(answer.repair, needs == "cloth-config", "{:?}", d.kind);
            let (_, step) = first_step(&case);
            assert!(
                !matches!(step, CrashStep::Cover { .. }),
                "{needs}: {step:?}"
            );
        }
    }
    // The same code, but the game said why: with the failure's stack, or in the loader's own words.
    let said = loader_failure("cloth-config");
    let (words, _) = said.split_once("\tat ").unwrap();
    // The JVM's own words follow whatever was logged last, also a warning's stack.
    let uncaught = format!(
        "{warned}Exception in thread \"main\" java.lang.NoClassDefFoundError: me/shedaniel/clothconfig2/api/ConfigBuilder\n\tat foo.Main.main(Main.java:3)\n"
    );
    for output in [said.as_str(), words, &uncaught] {
        let case = start("cloth-config", output);
        assert!(!diagnose(&case, &folder(&case, &[])).0.trace.closed);
    }
}

/// "Bu Modu Kapatın" names a file: never one other mods need, whatever else the crash points at.
#[test]
fn the_mod_that_goes_off_is_never_one_others_need() {
    let snapshot = ModSnapshot::new(
        "mods",
        vec![
            ScannedJar::from_bytes("lib.jar", &jar("lib", "1.0.0", "", &[])),
            ScannedJar::from_bytes(
                "user.jar",
                &jar("user", "1.0.0", r#""depends": {"lib": "*"}"#, &[]),
            ),
            ScannedJar::from_bytes("weak.jar", &jar("weak", "1.0.0", "", &[])),
        ],
    );
    let suspect = |id: &str, reason| {
        let mut suspect = CrashSuspect::new(reason).id(id);
        suspect.file = Some(format!("{id}.jar"));
        suspect
    };
    let env = env(LoaderKind::Fabric, "1.21.1");
    let origins = HashMap::new();
    let held = HeldFiles::default();
    let ctx = RepairContext {
        env: &env,
        origins: &origins,
        has_pack: false,
        pack_upgrades: false,
        held: &held,
    };
    let report = check_mods(&snapshot, &env, &origins);
    let named = |suspects| {
        let mut d = analyze_crash(&CrashInput {
            output: OPENING,
            exit_code: Some(-1),
            ..CrashInput::default()
        });
        d.suspects = suspects;
        mods_answer(&d, &snapshot, &report, &ctx, &HashSet::new())
    };
    let strong = named(vec![
        suspect("lib", SuspectReason::MixinFailed),
        suspect("weak", SuspectReason::InStackTrace),
    ]);
    assert!(strong.turn_off_needed && strong.turn_off.is_none());
    for repeated in 1..=3 {
        for changed in [None, Some("lib.jar"), Some("weak.jar")] {
            assert_eq!(strong.turns_off(repeated, changed, &snapshot), None);
        }
    }
    let only_weak = named(vec![suspect("weak", SuspectReason::InStackTrace)]);
    assert_eq!(only_weak.turns_off(1, None, &snapshot), None);
    assert_eq!(
        only_weak.turns_off(2, None, &snapshot).as_deref(),
        Some("weak.jar")
    );
    // A mod that changed and cannot go back.
    assert_eq!(only_weak.turns_off(1, Some("lib.jar"), &snapshot), None);
    assert_eq!(
        only_weak
            .turns_off(1, Some("user.jar"), &snapshot)
            .as_deref(),
        Some("user.jar")
    );
}
