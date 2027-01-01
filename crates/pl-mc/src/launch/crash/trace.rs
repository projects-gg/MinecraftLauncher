//! A crash's coarse trace for usage data (TELEM-FIX): what kind of code failed, and where, built
//! only from closed lists. It never carries a path, a file name, a player or world name, a server
//! or a stack: an exception class outside the platform's packages, a module or a mod outside the
//! lists below becomes `other` (`mod` for a mod).
//!
//! - `native/<family>`: the JVM died in native code (its `hs_err_pid*.log`): the family of the
//!   module of its problematic frame (`gpu-amd`, `jvm`, `overlay-rtss`, `security-avast`,
//!   `java-code`, `no-module`), and where the game's Java code called it from.
//! - `java/<Exception>/<culprit>`: the game's own crash report: the root exception's simple name
//!   (only the classes of Java, the game, the mod loaders and their libraries), and the known mod
//!   its trace names (`sodium`), `mod` for another mod, `none` for none.
//! - `exit/<name>`: neither: Windows' name for the exit code (`hung`), the number of a small one,
//!   the hex of another of Windows' error statuses, else `other`.
//!
//! [`CrashTrace::phase`] is the crash report's description when the game itself writes it
//! (`Rendering overlay`). [`CrashTrace::opening`] says whether the game's window had shown, and a
//! JVM fatal error's [`NativeFault`] what the JVM reported and what kind of thread it hit, from the
//! closed lists [`FAULT_ERRORS`] and [`FAULT_THREADS`] (TELEM-JVM): never a thread's own name.

use std::sync::LazyLock;

use regex::Regex;

use crate::launch::freeze::Freeze;

use super::{
    CrashKind, CrashSuspect, PLATFORM_CLASSES, PLATFORM_IDS, SuspectReason, config_mod_name,
    missing,
};

/// The coarse trace of one crash (see the module).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CrashTrace {
    /// `native/gpu-amd`, `java/NullPointerException/sodium`, `exit/hung`.
    pub sig: String,
    /// The crash report's description, when it is one of [`PHASES`].
    pub phase: Option<&'static str>,
    /// The game's window had not shown yet: it failed while it opened.
    pub opening: bool,
    /// Where in the game's own code it failed, when no mod is named (`java/…/none`):
    /// `LevelRenderer::update`, never a class outside the game's packages. Of a freeze the
    /// overlay mod watched, what the game was doing then ([`frozen`]); of one it did not,
    /// `unwatched`. Of a native crash, the Java code that called it ([`native_caller`]).
    pub at: Option<String>,
    /// What a JVM fatal error log says about the failure (`native/…` traces only).
    pub fault: Option<NativeFault>,
    /// Java could not load a native library by a path of ours that reached it with a letter
    /// replaced by `?` (the system's code page lacks it): no crash to tell or repair, the data
    /// folder has to move (YOL-HARF, CRASH-DIAG).
    pub path_letters: bool,
    /// Nothing says that the game itself failed: somebody may have closed it ([`closed`]).
    pub closed: bool,
    /// A texture was asked for with more mipmap levels than it has room for.
    pub mipmaps: bool,
    /// The game's own report says it was still loading, however long its window had shown: a slow
    /// computer sits on the loading screen for minutes (TELEM-2224).
    pub loading: bool,
}

impl CrashTrace {
    /// The JVM itself or the code it compiled failed (`native/jvm`, `native/java-code`), not a
    /// driver, a library or another program, nor memory the computer could not give: what Java's
    /// AOT cache could be behind.
    pub fn in_jvm(&self) -> bool {
        matches!(self.sig.as_str(), "native/jvm" | "native/java-code")
            && self.fault.is_none_or(|fault| fault.error() != "oom")
    }

    /// The graphics failed in the shader mod's own drawing (Iris, Oculus): the shader pack goes
    /// first, whatever else is drawn.
    pub fn in_shaders(&self) -> bool {
        self.sig.starts_with("java/") && self.sig.ends_with("/iris")
            || self
                .at
                .as_deref()
                .is_some_and(|at| at.ends_with(" by iris"))
    }

    /// The crash is near the graphics, where a driver update can help (CRASH-ENDS): a native one
    /// in the graphics stack or called from drawing code (`from GL11C::nglDrawElements in …`), or
    /// a report of the game's whose own code failed drawing (`GlCommandEncoder::submit`).
    pub fn near_graphics(&self) -> bool {
        let native = self.sig.strip_prefix("native/");
        if native.is_some_and(graphics_family) {
            return true;
        }
        if native.is_none() && !self.sig.starts_with("java/") {
            return false;
        }
        let Some(at) = self.at.as_deref() else {
            return false;
        };
        let at = at.trim_start();
        let at = at
            .strip_prefix("from ")
            .or_else(|| at.strip_prefix("in "))
            .unwrap_or(at);
        graphics_class(at.split("::").next().unwrap_or_default())
    }
}

/// A class of the graphics: LWJGL's OpenGL, Vulkan and window bindings (`GL11C`, `VK10`, `GLFW`)
/// and the game's own drawing code over them (`GlCommandEncoder`, `GlStateManager`,
/// `RenderSystem`, `Window`).
fn graphics_class(class: &str) -> bool {
    let named = |prefix: &str| {
        class.strip_prefix(prefix).is_some_and(|rest| {
            rest.starts_with(|c: char| c.is_ascii_uppercase() || c.is_ascii_digit())
        })
    };
    ["GL", "Gl", "VK", "Vk"].into_iter().any(named) || matches!(class, "RenderSystem" | "Window")
}

/// A JVM fatal error's error and the kind of thread it hit, from [`FAULT_ERRORS`] and
/// [`FAULT_THREADS`] (kept as their places in the lists: a crash diagnosis travels in events).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeFault {
    error: u8,
    thread: u8,
}

impl NativeFault {
    fn new(error: &str, thread: &str) -> Self {
        let place = |list: &[&str], token: &str| {
            let at = list.iter().position(|known| *known == token);
            u8::try_from(at.unwrap_or(list.len() - 1)).unwrap_or(u8::MAX)
        };
        Self {
            error: place(FAULT_ERRORS, error),
            thread: place(FAULT_THREADS, thread),
        }
    }

    /// One of [`FAULT_ERRORS`].
    pub fn error(self) -> &'static str {
        FAULT_ERRORS
            .get(usize::from(self.error))
            .copied()
            .unwrap_or("other")
    }

    /// One of [`FAULT_THREADS`].
    pub fn thread(self) -> &'static str {
        FAULT_THREADS
            .get(usize::from(self.thread))
            .copied()
            .unwrap_or("other")
    }
}

/// What a JVM fatal error log reports (keep in step with `pl_telemetry::detail`): an access
/// violation (`av`; `av-null` at an address below 64 KiB, a missing null check rather than
/// memory that was overwritten), a stack overflow, an illegal instruction, a page the system
/// could not read in (`inpage`: the disk or the page file), the JVM's own check that failed
/// (`internal`), memory it could not get (`oom`).
pub const FAULT_ERRORS: &[&str] = &[
    "av", "av-null", "stack", "ill", "inpage", "internal", "oom", "other",
];
/// The kind of thread a JVM fatal error hit: the JIT compiler, the garbage collector, the VM's
/// own, the game's render, server and worker threads, another Java thread, a thread outside Java
/// (`native`: a driver's or a library's).
pub const FAULT_THREADS: &[&str] = &[
    "jit", "gc", "vm", "render", "server", "worker", "java", "native", "other",
];

/// Windows ends a program that stopped responding with this code (`0xCFFFFFFF`): the player
/// closed the frozen window ("Close the program") or the system did.
pub const NOT_RESPONDING_EXIT: i32 = -805_306_369;

/// Windows ends the programs still open when the player signs out or shuts down with this code
/// (`0x40010004`, `DBG_TERMINATE_PROCESS`).
pub const SESSION_END_EXIT: i32 = 0x4001_0004;

/// The first line of the game's own crash report.
pub(super) const REPORT_HEADER: &str = "---- Minecraft Crash Report ----";

/// `# Problematic frame:` and the frame below it: its type (`C` native, `V` the JVM, `J`/`j`
/// Java code) and, for a native one, its module (`[atio6axx.dll+0x1b8a0f]`).
static PROBLEMATIC_FRAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^#\s*Problematic frame:[ \t]*\r?\n#[ \t]+([A-Za-z])[ \t]+(?:\[([^\]\s]+?)\+0x[0-9a-fA-F]+\])?")
        .expect("valid regex")
});
/// A thrown class at the start of a line of the crash report's stack (`java.lang.Foo: text`,
/// `Caused by: java.lang.Foo`).
static THROWN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^(Caused by: )?((?:[A-Za-z_$][\w$]*\.)+[A-Za-z_$][\w$]*)(?::|[ \t]*\r?$)")
        .expect("valid regex")
});
/// What follows `ExceptionInInitializerError: ` when the JVM rethrows a class's earlier static
/// initializer failure (JDK 17+): `Exception java.lang.NullPointerException: text [in thread "x"]`.
static EARLIER_INIT_FAILURE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*Exception ((?:[A-Za-z_$][\w$]*\.)+[A-Za-z_$][\w$]*)").expect("valid regex")
});
static DESCRIPTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^Description: ([^\r\n]{1,80})\r?$").expect("valid regex"));
/// A Java stack frame: `at net.caffeinemc.mods.sodium.client.X.method(X.java:12)`, its class and
/// method. Class loader and module prefixes are skipped: FML's `TRANSFORMER/sodium@0.6/`,
/// `java.base/` and Fabric's `knot//` (its class loader, in no module), which every frame of a
/// Fabric game's code carries.
static FRAME_CLASS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^\s*at (?:[\w.\-]*(?:@[^/\s]*)?/)*((?:[a-z_][\w$]*\.)+[A-Za-z_$][\w$]*)\.([\w$<>]+)\(",
    )
    .expect("valid regex")
});
/// A Mixin handler merged into the game's code is named after its mod:
/// `handler$zza000$sodium$onRender`, `wrapMethod$bkn000$dynamic_fps_common$renderFrame`.
static HANDLER_METHOD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[A-Za-z]+\$[a-z]{3}\d{3}\$([a-z][a-z0-9_\-]{1,63})\$").expect("valid regex")
});
/// FML names the mod of a frame's module: `at TRANSFORMER/create@0.5.1.f/com.simibubi...`.
static FML_MODULE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*at TRANSFORMER/([a-z][a-z0-9_]{1,63})@[^/\s]+/").expect("valid regex")
});
/// The lines of a crash report's "Mixins in Stacktrace" section (a mod adds one): a class of the
/// stack (`\tnet.minecraft.client.renderer.LevelRenderer:`) and each mixin mods applied to it, with
/// its config (`\t\tnet.irisshaders.iris.mixin.MixinLevelRenderer (mixins.iris.json)`).
static MIXINS_CLASS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s+([\w.$]+):\s*$").expect("valid regex"));
static MIXINS_ENTRY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s+([\w.$]+) \(([\w\-.]+\.json)\)\s*$").expect("valid regex"));

/// The error line of a JVM fatal error log's header (`#  EXCEPTION_ACCESS_VIOLATION (0xc0000005)
/// at pc=…`, `#  SIGSEGV (0xb) at pc=…`, `#  Internal Error (g1…cpp:12), pid=…`,
/// `#  Out of Memory Error (os_windows.cpp:3600), pid=…`).
static FATAL_ERROR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^#\s+(EXCEPTION_[A-Z_]+|SIG[A-Z]+|Internal Error|Out of Memory Error)\b")
        .expect("valid regex")
});
/// The header of a JVM fatal error, and of one where it could not get memory (that log has no
/// problematic frame).
static FATAL_HEADER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^#\s*A fatal error has been detected by the Java Runtime Environment")
        .expect("valid regex")
});
static NATIVE_OOM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^#\s*There is insufficient memory for the Java Runtime Environment")
        .expect("valid regex")
});
/// The address an access violation touched: `siginfo: EXCEPTION_ACCESS_VIOLATION (0xc0000005),
/// reading address 0x0000000000000008`, `si_addr: 0x0000000000000008`.
static FAULT_ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^siginfo:[^\r\n]*?(?:address|si_addr:)\s*0x([0-9a-fA-F]{1,16})")
        .expect("valid regex")
});
/// The thread a JVM fatal error hit: `Current thread (0x…):  JavaThread "Render thread" daemon
/// [_thread_in_native, …]`, `Current thread (0x…):  GCTaskThread "GC Thread#3" […]`, or `Current
/// thread is native thread`. Its name is only compared, never kept.
static CURRENT_THREAD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?m)^Current thread (?:is (native) thread|\(0x[0-9a-fA-F]+\):[ \t]+([A-Za-z0-9_]+)(?:[ \t]+"([^"\r\n]{0,120})")?)"#,
    )
    .expect("valid regex")
});

/// A Java frame of the thread a JVM fatal error hit, in its log (`j  org.lwjgl.opengl.GL11C.f()V+0`,
/// `J 41234 c2 net.minecraft.client.X.render(I)V (812 bytes) @ 0x…`): its class and method.
static FATAL_JAVA_FRAME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[jJA][ \t].*?((?:[A-Za-z_$][\w$]*\.)+[\w$<>]+)\(").expect("valid regex")
});

/// Module file name prefixes (lower case) and their family, the first that matches. Programs that
/// draw over games come first: their hooks sit in the graphics calls, above the driver; then
/// security programs, whose hooks sit in every call. A prefix comes before a shorter one that
/// would take it for another family (`nahimicosd` before `nahimic`, `libglfw` before `libgl`).
const NATIVE_FAMILIES: &[(&str, &str)] = &[
    // Programs that draw over games.
    ("rtsshooks", "overlay-rtss"),
    ("discordhook", "overlay-discord"),
    ("gameoverlayrenderer", "overlay-steam"),
    ("nvspcap", "overlay-nvidia"),
    ("nvcamera", "overlay-nvidia"),
    ("graphics-hook", "overlay-obs"),
    ("obs-vulkan", "overlay-obs"),
    ("ow-graphics", "overlay-overwolf"),
    ("owclient", "overlay-overwolf"),
    ("eosovh", "overlay-epic"),
    ("fraps", "overlay-fraps"),
    ("nahimicosd", "overlay-nahimic"),
    ("nahimicmsiosd", "overlay-nahimic"),
    ("bdcam", "overlay-bandicam"),
    ("dxtory", "overlay-dxtory"),
    ("action_x", "overlay-action"),
    ("medal", "overlay-medal"),
    ("ts3overlay", "overlay-teamspeak"),
    ("mumble_ol", "overlay-mumble"),
    ("specialk", "overlay-specialk"),
    ("reshade", "overlay-reshade"),
    // Security programs: their hooks watch the game's every call.
    ("aswhook", "security-avast"),
    ("avghook", "security-avg"),
    ("atcuf", "security-bitdefender"),
    ("bdhkm", "security-bitdefender"),
    ("mbae", "security-malwarebytes"),
    ("hmpalert", "security-sophos"),
    ("sophos", "security-sophos"),
    ("sysfer", "security-symantec"),
    ("guard32", "security-comodo"),
    ("guard64", "security-comodo"),
    ("tmumevt", "security-trend"),
    ("tmmon", "security-trend"),
    ("a2hooks", "security-emsisoft"),
    ("wrusr", "security-webroot"),
    ("cymemdef", "security-cylance"),
    ("umppc", "security-crowdstrike"),
    ("payloadrestrictions", "security-windows"),
    // Graphics drivers.
    ("nvoglv", "gpu-nvidia"),
    ("nvwgf2um", "gpu-nvidia"),
    ("nvd3dum", "gpu-nvidia"),
    ("nvgpucomp", "gpu-nvidia"),
    ("nvapi", "gpu-nvidia"),
    ("libnvidia-", "gpu-nvidia"),
    ("nouveau_dri", "gpu-nvidia"),
    ("atio6axx", "gpu-amd"),
    ("atioglxx", "gpu-amd"),
    ("atig6txx", "gpu-amd"),
    ("atig6pxx", "gpu-amd"),
    ("atiumd", "gpu-amd"),
    ("atidxx", "gpu-amd"),
    ("aticfx", "gpu-amd"),
    ("atiadlxx", "gpu-amd"),
    ("amdxx", "gpu-amd"),
    ("amdxc", "gpu-amd"),
    ("amdvlk", "gpu-amd"),
    ("amdihk", "gpu-amd"),
    ("radeonsi", "gpu-amd"),
    ("libdrm_amdgpu", "gpu-amd"),
    ("libvulkan_radeon", "gpu-amd"),
    ("ig9icd", "gpu-intel"),
    ("ig8icd", "gpu-intel"),
    ("ig75icd", "gpu-intel"),
    ("ig7icd", "gpu-intel"),
    ("ig4icd", "gpu-intel"),
    ("igxelpicd", "gpu-intel"),
    ("igd", "gpu-intel"),
    ("igvk", "gpu-intel"),
    ("igc64", "gpu-intel"),
    ("iris_dri", "gpu-intel"),
    ("i965_dri", "gpu-intel"),
    ("crocus_dri", "gpu-intel"),
    ("libvulkan_intel", "gpu-intel"),
    // macOS: drivers are bundles and frameworks, named without an ending.
    ("appleintel", "gpu-intel"),
    ("amdradeon", "gpu-amd"),
    ("amdmtl", "gpu-amd"),
    ("geforce", "gpu-nvidia"),
    ("applemetal", "gpu-apple"),
    ("agx", "gpu-apple"),
    // The window and graphics library, its allocator, and the game's sound library (before `libgl`,
    // which would take `libglfw`).
    ("lwjgl", "lwjgl"),
    ("liblwjgl", "lwjgl"),
    ("glfw", "lwjgl"),
    ("libglfw", "lwjgl"),
    ("jemalloc", "lwjgl"),
    ("libjemalloc", "lwjgl"),
    ("openal", "openal"),
    ("soft_oal", "openal"),
    ("libopenal", "openal"),
    // The graphics interfaces over the drivers: OpenGL, Vulkan's loader, Metal and Direct3D (Windows'
    // OpenGL on Direct3D 12). `libglib` is the system's, not OpenGL's.
    ("libglib", "system"),
    ("opengl32", "opengl"),
    ("opengl", "opengl"),
    ("glu32", "opengl"),
    ("glengine", "opengl"),
    ("libgpusupport", "opengl"),
    ("libgfxshared", "opengl"),
    ("libcvmsplugin", "opengl"),
    ("libllvmcontainer", "opengl"),
    ("libcorefscache", "opengl"),
    ("ioaccelerator", "opengl"),
    ("libgallium", "opengl"),
    ("swrast_dri", "opengl"),
    ("libgl", "opengl"),
    ("vulkan-1", "vulkan"),
    ("libvulkan", "vulkan"),
    ("libmoltenvk", "vulkan"),
    ("metal", "metal"),
    ("mtlcompiler", "metal"),
    ("d3d", "directx"),
    ("dxgi", "directx"),
    ("dxil", "directx"),
    // Libraries.
    ("sdl3", "sdl"),
    ("libsdl3", "sdl"),
    ("jna", "jna"),
    ("libjnidispatch", "jna"),
    ("freetype", "freetype"),
    ("libfreetype", "freetype"),
    // The JVM, and Java's own libraries beside it.
    ("jvm.", "jvm"),
    ("libjvm", "jvm"),
    ("java.", "java-lib"),
    ("javaw.", "java-lib"),
    ("zip.", "java-lib"),
    ("nio.", "java-lib"),
    ("net.", "java-lib"),
    ("jimage.", "java-lib"),
    ("verify.", "java-lib"),
    ("jli.", "java-lib"),
    ("management", "java-lib"),
    ("awt.", "java-lib"),
    ("fontmanager", "java-lib"),
    ("jsound", "java-lib"),
    ("prefs.", "java-lib"),
    ("extnet.", "java-lib"),
    ("libjava.", "java-lib"),
    ("libzip.", "java-lib"),
    ("libnio.", "java-lib"),
    ("libnet.", "java-lib"),
    ("libjimage.", "java-lib"),
    ("libverify.", "java-lib"),
    ("libjli.", "java-lib"),
    ("libmanagement", "java-lib"),
    ("libawt", "java-lib"),
    ("libfontmanager", "java-lib"),
    ("libjsound", "java-lib"),
    ("libprefs.", "java-lib"),
    ("libextnet.", "java-lib"),
    // The system's sound: Windows' audio stack and the sound card's effects (Realtek's, Nahimic's,
    // Waves'), Core Audio, ALSA, PulseAudio and PipeWire.
    ("audioses", "audio"),
    ("mmdevapi", "audio"),
    ("dsound", "audio"),
    ("xaudio2", "audio"),
    ("wdmaud", "audio"),
    ("winmm", "audio"),
    ("rltkapo", "audio"),
    ("rtkapo", "audio"),
    ("nahimic", "audio"),
    ("maxxaudio", "audio"),
    ("coreaudio", "audio"),
    ("audiotoolbox", "audio"),
    ("libasound", "audio"),
    ("libpulse", "audio"),
    ("libpipewire", "audio"),
    // The system's own libraries.
    ("ntdll", "system"),
    ("kernelbase", "system"),
    ("kernel32", "system"),
    ("kernel.appcore", "system"),
    ("ucrtbase", "system"),
    ("msvcrt", "system"),
    ("msvcp", "system"),
    ("vcruntime", "system"),
    ("user32", "system"),
    ("win32u", "system"),
    ("gdi32", "system"),
    ("gdiplus", "system"),
    ("combase", "system"),
    ("ole32", "system"),
    ("oleaut32", "system"),
    ("rpcrt4", "system"),
    ("sechost", "system"),
    ("advapi32", "system"),
    ("bcrypt", "system"),
    ("crypt32", "system"),
    ("cryptbase", "system"),
    ("sspicli", "system"),
    ("dbghelp", "system"),
    ("dbgcore", "system"),
    ("shell32", "system"),
    ("shcore", "system"),
    ("windows.", "system"),
    ("coremessaging", "system"),
    ("imm32", "system"),
    ("msctf", "system"),
    ("textinputframework", "system"),
    ("uxtheme", "system"),
    ("dwmapi", "system"),
    ("comctl32", "system"),
    ("dwrite", "system"),
    ("ws2_32", "system"),
    ("mswsock", "system"),
    ("cfgmgr32", "system"),
    ("setupapi", "system"),
    ("hid.", "system"),
    ("xinput", "system"),
    ("dinput", "system"),
    ("powrprof", "system"),
    ("apphelp", "system"),
    ("libc.", "system"),
    ("libc-", "system"),
    ("libc++", "system"),
    ("libpthread", "system"),
    ("libsystem_", "system"),
    ("libsystem.", "system"),
    ("libdyld", "system"),
    ("libobjc", "system"),
    ("libdispatch", "system"),
    ("libxpc", "system"),
    ("libz.", "system"),
    ("corefoundation", "system"),
    ("foundation", "system"),
    ("appkit", "system"),
    ("hitoolbox", "system"),
    ("skylight", "system"),
    ("quartzcore", "system"),
    ("coregraphics", "system"),
    ("corevideo", "system"),
    ("coredisplay", "system"),
    ("coretext", "system"),
    ("coreservices", "system"),
    ("launchservices", "system"),
    ("carbon", "system"),
    ("iokit", "system"),
    ("iosurface", "system"),
    ("ld-linux", "system"),
    ("libm.", "system"),
    ("libm-", "system"),
    ("libdl.", "system"),
    ("libdl-", "system"),
    ("libstdc++", "system"),
    ("libgcc_s", "system"),
    ("libx11", "system"),
    ("libxcb", "system"),
    ("libxext", "system"),
    ("libxrandr", "system"),
    ("libxi.", "system"),
    ("libwayland", "system"),
    ("libdbus", "system"),
    ("libgobject", "system"),
    ("libgio", "system"),
];

/// Packages whose exception classes may be named: Java's, the game's, the loaders' and the
/// libraries they bring (a mod's own exception is `other`).
const NAMED_EXCEPTION_PACKAGES: &[&str] = &[
    "java.",
    "javax.",
    "jdk.",
    "sun.",
    "com.sun.",
    "net.minecraft.",
    "com.mojang.",
    "net.fabricmc.",
    "org.quiltmc.",
    "net.minecraftforge.",
    "net.neoforged.",
    "cpw.mods.",
    "org.spongepowered.",
    "com.llamalad7.mixinextras.",
    "org.lwjgl.",
    "io.netty.",
    "com.google.",
    "it.unimi.",
    "org.joml.",
    "org.apache.",
];

/// Libraries the game and the loaders bring: a frame of theirs points at no mod.
const LIBRARY_CLASSES: &[&str] = &[
    "com.google.",
    "org.apache.",
    "io.netty.",
    "it.unimi.",
    "org.lwjgl.",
    "org.joml.",
    "org.slf4j.",
    "org.spongepowered.",
    "com.llamalad7.",
    "org.objectweb.asm.",
    "kotlin.",
    "kotlinx.",
    "oshi.",
    "com.sun.",
    "com.ibm.icu.",
    "org.quiltmc.",
];

/// Mods a trace may name (public mods, the official pack's and the most played): the name in
/// the trace, the mod ids they declare and the packages of their code.
const KNOWN_MODS: &[(&str, &[&str], &[&str])] = &[
    (
        "projects-overlay",
        &["projects_overlay"],
        &["gg.projects.overlay."],
    ),
    (
        "sodium",
        &["sodium"],
        &["net.caffeinemc.mods.sodium.", "me.jellysquid.mods.sodium."],
    ),
    (
        "iris",
        &["iris"],
        &["net.irisshaders.iris.", "net.coderbot.iris."],
    ),
    (
        "lithium",
        &["lithium"],
        &[
            "net.caffeinemc.mods.lithium.",
            "me.jellysquid.mods.lithium.",
        ],
    ),
    (
        "sodium-extra",
        &["sodium-extra"],
        &["me.flashyreese.mods.sodiumextra."],
    ),
    (
        "reeses-sodium-options",
        &["reeses-sodium-options"],
        &["me.flashyreese.mods.reeses_sodium_options."],
    ),
    ("indium", &["indium"], &["link.infra.indium."]),
    (
        "fabric-api",
        &["fabric-api", "fabric"],
        &["net.fabricmc.fabric."],
    ),
    ("voicechat", &["voicechat"], &["de.maxhenkel.voicechat."]),
    (
        "xaero",
        &[
            "xaerominimap",
            "xaeroworldmap",
            "xaerobetterpvp",
            "xaeroplus",
            "xaerolib",
        ],
        &["xaero."],
    ),
    ("litematica", &["litematica"], &["fi.dy.masa.litematica."]),
    ("malilib", &["malilib"], &["fi.dy.masa.malilib."]),
    (
        "chesttracker",
        &["chesttracker"],
        &["red.jackf.chesttracker."],
    ),
    ("wi-zoom", &["wi_zoom"], &["net.wimods.zoom."]),
    ("logical-zoom", &["logical_zoom"], &[]),
    (
        "gamma-utils",
        &["gammautils"],
        &["io.github.sjouwer.gammautils."],
    ),
    ("modmenu", &["modmenu"], &["com.terraformersmc.modmenu."]),
    (
        "cloth-config",
        &["cloth-config", "cloth-config2"],
        &["me.shedaniel.clothconfig2.", "me.shedaniel.autoconfig."],
    ),
    (
        "yacl",
        &["yet_another_config_lib_v3", "yet-another-config-lib"],
        &["dev.isxander.yacl3."],
    ),
    (
        "entityculling",
        &["entityculling"],
        &["dev.tr7zw.entityculling."],
    ),
    (
        "skinlayers3d",
        &["skinlayers3d"],
        &["dev.tr7zw.skinlayers."],
    ),
    (
        "notenoughanimations",
        &["notenoughanimations"],
        &["dev.tr7zw.notenoughanimations."],
    ),
    ("ferritecore", &["ferritecore"], &["malte0811.ferritecore."]),
    (
        "immediatelyfast",
        &["immediatelyfast"],
        &["net.raphimc.immediatelyfast."],
    ),
    ("moreculling", &["moreculling"], &["ca.fxco.moreculling."]),
    ("modernfix", &["modernfix"], &["org.embeddedt.modernfix."]),
    ("c2me", &["c2me"], &["com.ishland.c2me."]),
    ("krypton", &["krypton"], &["me.steinborn.krypton."]),
    ("dynamic-fps", &["dynamic_fps"], &["dynamic_fps.impl."]),
    (
        "continuity",
        &["continuity"],
        &["me.pepperbell.continuity."],
    ),
    (
        "entity-texture-features",
        &["entity_texture_features"],
        &["traben.entity_texture_features."],
    ),
    (
        "entity-model-features",
        &["entity_model_features"],
        &["traben.entity_model_features."],
    ),
    ("appleskin", &["appleskin"], &["squeek.appleskin."]),
    ("jade", &["jade"], &["snownee.jade."]),
    ("emi", &["emi"], &["dev.emi.emi."]),
    ("rei", &["roughlyenoughitems"], &["me.shedaniel.rei."]),
    ("jei", &["jei"], &["mezz.jei."]),
    ("journeymap", &["journeymap"], &["journeymap."]),
    ("zoomify", &["zoomify"], &["dev.isxander.zoomify."]),
    (
        "shulkerboxtooltip",
        &["shulkerboxtooltip"],
        &["com.misterpemodder.shulkerboxtooltip."],
    ),
    ("architectury", &["architectury"], &["dev.architectury."]),
    ("geckolib", &["geckolib"], &["software.bernie.geckolib."]),
    ("owo", &["owo"], &["io.wispforest.owo."]),
    (
        "optifine",
        &["optifabric", "optifine"],
        &["net.optifine.", "me.modmuss50.optifabric."],
    ),
    ("create", &["create"], &["com.simibubi.create."]),
    // The rest of the official pack (a trace names our own mods, not only `mod`).
    (
        "badoptimizations",
        &["badoptimizations"],
        &["me.thosea.badoptimizations."],
    ),
    (
        "betteradvancements",
        &["betteradvancements"],
        &["betteradvancements."],
    ),
    // No longer in the pack's jars here, so by its id only.
    ("betterf3", &["betterf3"], &[]),
    (
        "bettermounthud",
        &["bettermounthud"],
        &["me.lortseam.bettermounthud."],
    ),
    (
        "betterstats",
        &["betterstats"],
        &["com.thecsdev.betterstats."],
    ),
    (
        "tcdcommons",
        &["tcdcommons"],
        &["com.thecsdev.common.", "com.thecsdev.commonmc."],
    ),
    ("boatiview", &["boatiview"], &["me.soapsuds.boatiview."]),
    ("capes", &["capes"], &["me.cael.capes."]),
    ("clumps", &["clumps"], &["com.blamejared.clumps."]),
    ("fpsreducer", &["fpsreducer"], &["bre2el.fpsreducer."]),
    ("ias", &["ias"], &["ru.vidtu.ias."]),
    ("mousetweaks", &["mousetweaks"], &["yalter.mousetweaks."]),
    (
        "resourcify",
        &["resourcify"],
        &["dev.dediamondpro.resourcify."],
    ),
    (
        "sodium-extra-information",
        &["sodiumextrainformation"],
        &["net.anvian.sodiumextrainformation."],
    ),
    ("anvianslib", &["anvianslib"], &["net.anvian.anvianslib."]),
    (
        "dynamiclights",
        &["dynamiclights"],
        &["net.tschipcraft.dynamiclights."],
    ),
    (
        "entity-sound-features",
        &["entity_sound_features"],
        &["traben.entity_sound_features."],
    ),
    (
        "fabric-language-kotlin",
        &["fabric-language-kotlin"],
        &["net.fabricmc.language.kotlin."],
    ),
    (
        "language-reload",
        &["languagereload"],
        &["jerozgen.languagereload."],
    ),
    (
        "morechathistory",
        &["morechathistory"],
        &["red.jackf.morechathistory."],
    ),
    ("optigui", &["optigui"], &["opekope2.optigui."]),
    (
        "placeholder-api",
        &["placeholder-api"],
        &["eu.pb4.placeholders."],
    ),
    ("quick-pack", &["quick-pack"], &["me.drex.quickpack."]),
    ("replaymod", &["replaymod"], &["com.replaymod."]),
    ("rrls", &["rrls"], &["org.redlance.dima_dencep.mods.rrls."]),
];

/// Descriptions the game writes in its crash reports (`CrashReport.forThrowable`): one of them
/// says where the game was when it failed.
const PHASES: &[&str] = &[
    // Forge 1.12.2 and older: a mod failed while it loaded.
    "There was a severe problem during mod loading that has caused the game to fail",
    "Unexpected error",
    "Initializing game",
    "Rendering overlay",
    "Rendering screen",
    "Rendering entity in world",
    "Rendering Block Entity",
    "Rendering item",
    "Ticking entity",
    "Ticking block entity",
    "Ticking player",
    "Exception in server tick loop",
    "Exception ticking world",
    "Tesselating block model",
    "Tesselating liquid in world",
    "Updating screen events",
    "mouseClicked event handler",
    "keyPressed event handler",
    "charTyped event handler",
    "Loading entity NBT",
    "Saving entity NBT",
    "Exception generating new chunk",
    "Feature placement",
    "Registering texture",
    "Stitching",
    "Batching chunks",
    "Watching Server",
    "Client shutdown",
    "Manually triggered debug crash",
];

/// The problematic frame of a JVM fatal error log: its type and, for a native frame, its module.
fn problematic_frame(text: &str) -> Option<(char, Option<&str>)> {
    let c = PROBLEMATIC_FRAME.captures(text)?;
    let kind = c.get(1)?.as_str().chars().next()?;
    Some((kind, c.get(2).map(|m| m.as_str())))
}

/// The family of the module a native crash happened in (see [`NATIVE_FAMILIES`]).
fn native_family(frame: char, module: Option<&str>) -> &'static str {
    let Some(module) = module else {
        // `J 1234 c2 net.minecraft...`, `j  ...`: compiled or interpreted Java code; `v  ~…`: a stub
        // the JVM made for it. `C  0x…`: native code outside every module the system knows: a hook
        // whose library was unloaded under it, or code a program wrote into the game.
        return match frame {
            'J' | 'j' | 'A' | 'v' => "java-code",
            'C' => "no-module",
            _ => "other",
        };
    };
    let lower = module.to_ascii_lowercase();
    NATIVE_FAMILIES
        .iter()
        .find(|(prefix, _)| lower.starts_with(*prefix))
        .map_or("other", |&(_, family)| family)
}

/// The family of the module a JVM fatal error happened in (its problematic frame's). Without that
/// frame: the JVM's own (`jvm`) when it could not get memory, `other` for a log cut short; `None`
/// when the JVM did not die of a fatal error.
fn fatal_family(text: &str) -> Option<&'static str> {
    if let Some((frame, module)) = problematic_frame(text) {
        Some(native_family(frame, module))
    } else if NATIVE_OOM.is_match(text) {
        Some("jvm")
    } else if FATAL_HEADER.is_match(text) {
        Some("other")
    } else {
        None
    }
}

/// The family of the module of a JVM fatal error's problematic frame (`gpu-amd`, `overlay-rtss`).
pub(super) fn frame_family(text: &str) -> Option<&'static str> {
    let (frame, module) = problematic_frame(text)?;
    Some(native_family(frame, module))
}

/// The program drawing over the game whose hook crashed it (`overlay-rtss`), from the JVM's
/// fatal error log.
pub(super) fn overlay_crash(text: &str) -> Option<&'static str> {
    frame_family(text).filter(|family| family.starts_with("overlay-"))
}

/// The security program whose hook crashed the game (`security-avast`), from the JVM's fatal
/// error log.
pub(super) fn security_crash(text: &str) -> Option<&'static str> {
    frame_family(text).filter(|family| family.starts_with("security-"))
}

/// A family of the graphics stack: a driver, or the interface over it (OpenGL, Vulkan's loader,
/// Metal, Direct3D).
pub(super) fn graphics_family(family: &str) -> bool {
    family.starts_with("gpu-") || matches!(family, "opengl" | "vulkan" | "metal" | "directx")
}

/// The sound: the game's sound library or the system's audio stack.
pub(super) fn sound_family(family: &str) -> bool {
    matches!(family, "openal" | "audio")
}

/// What a JVM fatal error log reports, as one of [`FAULT_ERRORS`].
fn fault_error(log: &str) -> &'static str {
    let Some(error) = FATAL_ERROR.captures(log) else {
        return if NATIVE_OOM.is_match(log) {
            "oom"
        } else {
            "other"
        };
    };
    match &error[1] {
        "EXCEPTION_ACCESS_VIOLATION" | "SIGSEGV" => {
            let near_null = FAULT_ADDRESS
                .captures(log)
                .and_then(|address| u64::from_str_radix(&address[1], 16).ok())
                .is_some_and(|address| address < 0x1_0000);
            if near_null { "av-null" } else { "av" }
        }
        "EXCEPTION_STACK_OVERFLOW" => "stack",
        "EXCEPTION_ILLEGAL_INSTRUCTION" | "EXCEPTION_PRIV_INSTRUCTION" | "SIGILL" => "ill",
        "EXCEPTION_IN_PAGE_ERROR" | "SIGBUS" => "inpage",
        "Internal Error" => "internal",
        "Out of Memory Error" => "oom",
        _ => "other",
    }
}

/// The kind of thread a JVM fatal error hit, as one of [`FAULT_THREADS`].
fn fault_thread(log: &str) -> &'static str {
    let Some(current) = CURRENT_THREAD.captures(log) else {
        return "other";
    };
    if current.get(1).is_some() {
        return "native";
    }
    let kind = current.get(2).map_or("", |m| m.as_str());
    let name = current.get(3).map_or("", |m| m.as_str());
    if kind == "CompilerThread" || name.contains("CompilerThread") {
        "jit"
    } else if kind == "JavaThread" {
        match name {
            "Render thread" => "render",
            "Server thread" => "server",
            _ if name.starts_with("Worker-Main") => "worker",
            _ => "java",
        }
    } else if matches!(kind, "VMThread" | "WatcherThread") {
        "vm"
    } else if kind.contains("GC")
        || kind.starts_with("G1")
        || kind.starts_with('Z')
        || kind.starts_with("Shenandoah")
        || kind == "WorkerThread"
        || name.starts_with("GC Thread")
        || name.starts_with("G1 ")
    {
        "gc"
    } else {
        "other"
    }
}

/// Windows' name for an exit code (its status), the number of a small one (what a program passed
/// to `exit`; `128 + n` for signal `n` on macOS and Linux), the hex of another of Windows' error
/// statuses (`0xc0000194`: from the system's own list, never a player's), else `other`.
fn exit_name(code: Option<i32>) -> String {
    let name = match code {
        None => "none",
        Some(NOT_RESPONDING_EXIT) => "hung",
        Some(SESSION_END_EXIT) => "session-end",
        Some(code @ -1..=255) => return code.to_string(),
        // Windows' own codes are written in hex everywhere.
        Some(code) => match code.cast_unsigned() {
            0xC000_0001 => "unsuccessful",
            0xC000_0005 => "access-violation",
            0xC000_0006 => "in-page-error",
            0xC000_0008 => "invalid-handle",
            0xC000_0017 => "no-memory",
            0xC000_001D | 0xC000_0096 => "illegal-instruction",
            0xC000_0022 => "access-denied",
            0xC000_0025 | 0xC000_0026 => "bad-exception",
            0xC000_0028 => "bad-stack",
            0xC000_007B => "bad-image",
            0xC000_008C => "array-bounds",
            0xC000_008D..=0xC000_0093 => "float-error",
            0xC000_0094 => "divide-by-zero",
            0xC000_0095 => "int-overflow",
            0xC000_009A => "no-resources",
            0xC000_00FD => "stack-overflow",
            0xC000_012D => "commit-limit",
            0xC000_0135 | 0xC06D_007E => "dll-missing",
            0xC000_0139 | 0xC06D_007F => "dll-mismatch",
            0xC000_013A => "console-closed",
            0xC000_0142 => "dll-init-failed",
            0xC000_0194 => "deadlock",
            0xC000_026B => "logoff",
            0xC000_0374 => "heap-corruption",
            0xC000_0409 | 0xC000_0602 => "buffer-overrun",
            0xC000_0417 => "invalid-parameter",
            0xC000_041D => "callback-exception",
            0xC000_0420 => "assertion",
            0xC000_0428 => "bad-signature",
            0xE06D_7363 => "cpp-exception",
            0x8000_0001 => "guard-page",
            0x8000_0002 => "misalignment",
            0x8000_0003 => "breakpoint",
            0x8000_0004 => "single-step",
            0x4000_0015 => "aborted",
            status if status >> 28 == 0xC => return format!("0x{status:08x}"),
            _ => "other",
        },
    };
    name.to_owned()
}

/// Windows ended the game in native code (an access violation, a buffer overrun or another fail
/// fast, a damaged heap): what Java would have logged, had it seen it.
pub(super) fn native_exit(code: Option<i32>) -> bool {
    code.is_some_and(|code| {
        matches!(
            code.cast_unsigned(),
            0xC000_0005 | 0xC000_0409 | 0xC000_0602 | 0xC000_0374
        )
    })
}

/// A game ended from outside that did not fail: Windows closed it as the player signed out or shut
/// down (`0x40010004`; `0xC000026B` when that came as it started; `0xC000013A` when it closed its
/// console), the JVM ended itself when asked to (`143`: `SIGTERM`, which Java also gets from
/// Windows' shutdown, sign out and closed console; macOS' and Linux's "Quit"), Ctrl+C (`130`) or a
/// closed terminal (`129`), and on macOS "Force Quit" (`137`, `SIGKILL`; on Linux the system's
/// out-of-memory killer sends it, which is a failure).
pub(super) fn ended_from_outside(code: i32) -> bool {
    match code {
        SESSION_END_EXIT | 129 | 130 | 143 => true,
        137 => cfg!(target_os = "macos"),
        code => matches!(code.cast_unsigned(), 0xC000_013A | 0xC000_026B),
    }
}

fn is_named_exception(class: &str) -> bool {
    NAMED_EXCEPTION_PACKAGES
        .iter()
        .any(|package| class.starts_with(package))
}

/// The root exception of the game's crash report, as the trace names it: its simple name for a
/// platform class (`NullPointerException`), else `other`.
fn root_exception(report: &str) -> Option<String> {
    // Only the report's own stack (its sections and system details below quote other things).
    let start = report.find("\nDescription: ").map_or(0, |at| at + 1);
    let head = &report[start..];
    let end = ["\nA detailed walkthrough of the error", "\n-- Head --"]
        .iter()
        .filter_map(|marker| head.find(marker))
        .min()
        .unwrap_or(head.len());
    let stack = &head[..end];
    let mut thrown = THROWN
        .captures_iter(stack)
        .filter(|c| !c[2].starts_with("Description"));
    let first = thrown.next()?;
    let root = thrown
        .filter(|c| c.get(1).is_some())
        .last()
        .unwrap_or(first);
    let mut class = &root[2];
    // A class whose static initializer failed earlier throws `NoClassDefFoundError: Could not
    // initialize class X` from then on, caused by a stackless `ExceptionInInitializerError` that
    // names the original failure on its line: that one is the root.
    if class == "java.lang.ExceptionInInitializerError" {
        let rest = stack[root.get(0).map_or(0, |m| m.end())..]
            .lines()
            .next()
            .unwrap_or("");
        if let Some(earlier) = EARLIER_INIT_FAILURE.captures(rest).and_then(|c| c.get(1)) {
            class = earlier.as_str();
        }
    }
    let below = &stack[root.get(0).map_or(0, |m| m.end())..];
    if let Some(echoed) = missing::loader_echo(class, below, stack) {
        class = echoed;
    }
    let simple = class.rsplit('.').next().unwrap_or(class);
    let named = is_named_exception(class)
        && simple.len() <= 60
        && simple.starts_with(|c: char| c.is_ascii_uppercase())
        && simple.chars().all(|c| c.is_ascii_alphanumeric());
    Some(if named {
        simple.to_owned()
    } else {
        "other".to_owned()
    })
}

/// The known mod an id or a class belongs to.
fn known_mod_by_id(id: &str) -> Option<&'static str> {
    let id = id.to_ascii_lowercase();
    if id.starts_with("fabric-") && id != "fabric-language-kotlin" {
        // Fabric API's modules (`fabric-rendering-v1`).
        return Some("fabric-api");
    }
    KNOWN_MODS
        .iter()
        .find(|(_, ids, _)| ids.contains(&id.as_str()))
        .map(|(key, _, _)| *key)
}

fn known_mod_by_class(class: &str) -> Option<&'static str> {
    KNOWN_MODS
        .iter()
        .find(|(_, _, packages)| packages.iter().any(|package| class.starts_with(package)))
        .map(|(key, _, _)| *key)
}

/// A class of the game, Java, a loader or a library they bring.
fn is_platform_class(class: &str) -> bool {
    PLATFORM_CLASSES
        .iter()
        .chain(LIBRARY_CLASSES)
        .any(|package| class.starts_with(package))
}

/// Frames looked at from the top of each exception of the crash report's stack.
const TOP_FRAMES: usize = 12;

/// The game's main loops (Mojang's names, and Fabric's intermediary names of the client's):
/// every crash of a thread passes through them, and so do the mods that wrap them (a frame rate
/// limiter wraps `renderFrame`). Their frames and the ones below say nothing about the failure.
const MAIN_LOOP: &[(&str, &[&str])] = &[
    (
        "net.minecraft.client.Minecraft",
        &["run", "runTick", "renderFrame", "tick"],
    ),
    (
        "net.minecraft.class_310",
        &["method_1514", "method_1523", "method_1574"],
    ),
    ("net.minecraft.client.renderer.GameRenderer", &["render"]),
    (
        "net.minecraft.server.MinecraftServer",
        &["runServer", "tickServer", "tickChildren"],
    ),
    (
        "net.minecraft.client.server.IntegratedServer",
        &["tickServer"],
    ),
    ("net.minecraft.client.main.Main", &["main"]),
];

/// A frame of a main loop (`renderFrame$mixinextras$wrapped$426` is the original `renderFrame`
/// a mod wrapped).
fn main_loop(class: &str, method: &str) -> bool {
    let method = method.split('$').next().unwrap_or(method);
    MAIN_LOOP
        .iter()
        .any(|(owner, methods)| *owner == class && methods.contains(&method))
}

/// Mods that carry other mods' code: Fabric API's events and hooks, the Kotlin language adapter,
/// config screen libraries and multi-loader layers. A failure in their frames is mostly the code
/// of the mod they called; they are the culprit only when no other mod is named.
const CARRIERS: &[&str] = &[
    "fabric-api",
    "fabric-language-kotlin",
    "cloth-config",
    "yacl",
    "architectury",
    "owo",
    // Wraps other mods' config handlers and the model and resource loading (CRASH-HEAL: a Forge
    // report's "Suspected Mods" named it before the mod whose config event failed).
    "modernfix",
];

/// One of [`CARRIERS`] (by its name in a trace).
fn is_carrier(key: &str) -> bool {
    CARRIERS.contains(&key)
}

/// A mod a frame of the crash report's stack points at: a class of its own code, or its id (a
/// Mixin handler it merged into the game's code, FML's module of the frame).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum StackMod {
    Class(String),
    Id(String),
}

impl StackMod {
    /// The mod's name in a trace, when it is one of [`KNOWN_MODS`].
    fn known(&self) -> Option<&'static str> {
        match self {
            Self::Class(class) => known_mod_by_class(class),
            Self::Id(id) => known_mod_by_id(id),
        }
    }

    /// A mod that carries other mods' code ([`CARRIERS`]).
    pub(super) fn carrier(&self) -> bool {
        self.known().is_some_and(is_carrier)
    }

    /// What tells two frames of one mod apart from two mods: its name, its id, else the first
    /// three parts of its package.
    fn owner(&self) -> String {
        if let Some(key) = self.known() {
            return key.to_owned();
        }
        match self {
            Self::Id(id) => id.clone(),
            Self::Class(class) => class.split('.').take(3).collect::<Vec<_>>().join("."),
        }
    }
}

/// The mod a stack frame points at: FML's module of a mod, a Mixin handler's mod, else the class of
/// a mod's own code (not the game's, Java's, a loader's or a library's).
fn frame_mod(line: &str) -> Option<StackMod> {
    let platform = |id: &str| PLATFORM_IDS.iter().any(|p| p.eq_ignore_ascii_case(id));
    if let Some(module) = FML_MODULE.captures(line)
        && !platform(&module[1])
    {
        return Some(StackMod::Id(module[1].to_owned()));
    }
    let frame = FRAME_CLASS.captures(line)?;
    if let Some(handler) = HANDLER_METHOD.captures(&frame[2]) {
        let id = &handler[1];
        return (!platform(id)).then(|| StackMod::Id(id.to_owned()));
    }
    let class = &frame[1];
    (!is_platform_class(class)).then(|| StackMod::Class(class.to_owned()))
}

/// The mods in the top frames of the crash report's own stack, one entry per mod: the exception
/// that caused the others first (where the failure began), then the ones it caused.
pub(super) fn stack_mods(report: &str) -> Vec<StackMod> {
    let start = report.find("\nDescription: ").map_or(0, |at| at + 1);
    let head = &report[start..];
    let end = head
        .find("\nA detailed walkthrough of the error")
        .unwrap_or(head.len());
    // The thrown exception, then each `Caused by:` and `Suppressed:` (a failure the thrown one
    // carries: Forge's and NeoForge's deferred work throws a bare `RuntimeException` with each
    // mod task's failure attached that way).
    let mut blocks: Vec<Vec<&str>> = vec![Vec::new()];
    for line in head[..end].lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("Caused by:") || trimmed.starts_with("Suppressed:") {
            blocks.push(Vec::new());
        } else if trimmed.starts_with("at ")
            && let Some(block) = blocks.last_mut()
        {
            block.push(line);
        }
    }
    let mut mods: Vec<StackMod> = Vec::new();
    for block in blocks.iter().rev() {
        for line in block.iter().take(TOP_FRAMES) {
            if FRAME_CLASS
                .captures(line)
                .is_some_and(|frame| main_loop(&frame[1], &frame[2]))
            {
                break;
            }
            if let Some(found) = frame_mod(line)
                && !mods.iter().any(|m| m.owner() == found.owner())
            {
                mods.push(found);
            }
        }
    }
    mods
}

/// A Forge or NeoForge frame's jar: `~[aether-redux-2.0.17-1.20.1-neoforge.jar%23163!/:2.0.17]`
/// (`%23163` is the module's place, `!/` its root). Fabric's frames name no jar.
static FRAME_JAR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"~\[([^\[\]%!:/\\\s]+\.jar)(?:%23\d+)?(?:!/)?:").expect("valid regex")
});

/// The crash report's stack: from its description to its detailed walkthrough.
pub(super) fn report_stack(report: &str) -> &str {
    let start = report.find("\nDescription: ").map_or(0, |at| at + 1);
    let head = &report[start..];
    let end = head
        .find("\nA detailed walkthrough of the error")
        .unwrap_or(head.len());
    &head[..end]
}

/// The jar a frame of the crash report's stack in `class` names (Forge and NeoForge do), for a
/// suspect found by its class.
pub(super) fn class_jar(report: &str, class: &str) -> Option<String> {
    report_stack(report)
        .lines()
        .filter(|line| {
            FRAME_CLASS
                .captures(line)
                .is_some_and(|frame| &frame[1] == class)
        })
        .find_map(|line| FRAME_JAR.captures(line).map(|c| c[1].to_owned()))
}

/// The mods whose work failed in the mod loader's deferred work queue (CRASH-HEAL): Forge's and
/// NeoForge's `DeferredWorkQueue.runTasks` throws a bare `RuntimeException` (the report reads
/// `java.lang.RuntimeException: null` and names no mod) and attaches each failed mod task to it
/// as `Suppressed:`. The first mod frame of each suppressed failure, with the jar it names.
pub(super) fn deferred_failures(report: &str) -> Vec<(StackMod, Option<String>)> {
    let stack = report_stack(report);
    if !stack.contains("DeferredWorkQueue.runTasks")
        && !stack.contains("DeferredWorkQueue.lambda$runTasks")
    {
        return Vec::new();
    }
    let mut found: Vec<(StackMod, Option<String>)> = Vec::new();
    let mut open = false;
    for line in stack.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("Suppressed:") {
            open = true;
            continue;
        }
        if !open || !trimmed.starts_with("at ") {
            continue;
        }
        if let Some(stack_mod) = frame_mod(line) {
            open = false;
            if !found.iter().any(|(m, _)| m.owner() == stack_mod.owner()) {
                let jar = FRAME_JAR.captures(line).map(|c| c[1].to_owned());
                found.push((stack_mod, jar));
            }
        }
    }
    found
}

/// The mixins mods applied to the class the crash report's exception was thrown in (its top
/// frame's), from the report's "Mixins in Stacktrace" section: `(mixin class, mixin config)`.
/// Empty without that section.
pub(super) fn thrower_mixins(report: &str) -> Vec<(String, String)> {
    let start = report.find("\nDescription: ").map_or(0, |at| at + 1);
    let Some(thrower) = report[start..]
        .lines()
        .find(|line| line.trim_start().starts_with("at "))
        .and_then(|line| FRAME_CLASS.captures(line))
        .map(|frame| frame[1].to_owned())
    else {
        return Vec::new();
    };
    let Some(at) = report.find("Mixins in Stacktrace:") else {
        return Vec::new();
    };
    let mut mixins = Vec::new();
    let mut thrower_listed = false;
    for line in report[at..].lines().skip(1) {
        if let Some(class) = MIXINS_CLASS.captures(line) {
            if thrower_listed {
                break;
            }
            thrower_listed = class[1] == thrower;
        } else if let Some(mixin) = MIXINS_ENTRY.captures(line) {
            if thrower_listed {
                mixins.push((mixin[1].to_owned(), mixin[2].to_owned()));
            }
        } else {
            break;
        }
    }
    mixins
}

/// The mod the crash points at, for the trace: the first suspect, else the first frame, that is
/// not a carrier ([`CARRIERS`]: one is named only when nothing else is), by name when it is a
/// known one, `mod` for another; `none` for none.
fn culprit(suspects: &[CrashSuspect], frames: &[StackMod]) -> &'static str {
    let named: Vec<Option<&'static str>> = suspects
        .iter()
        .map(|suspect| {
            suspect
                .mod_id
                .as_deref()
                .and_then(known_mod_by_id)
                .or_else(|| suspect.class_name.as_deref().and_then(known_mod_by_class))
                .or_else(|| {
                    suspect
                        .mixin_config
                        .as_deref()
                        .and_then(config_mod_name)
                        .and_then(|id| known_mod_by_id(&id))
                })
        })
        .chain(frames.iter().map(StackMod::known))
        .collect();
    named
        .iter()
        .find(|key| !key.is_some_and(is_carrier))
        .or_else(|| named.first())
        .map_or("none", |key| key.unwrap_or("mod"))
}

/// The game's own code the failure began in: the first frame of Minecraft's (or of Mojang's
/// libraries) under the exception that caused the others, as `Class::method`. These are the names
/// every copy of the game has; a frame with anything else in its name is passed over.
///
/// A check of the graphics layer's own (`FrontendGpuDevice::verifyTextureCreationArgs`) says only
/// that it was asked for something wrong: who asked comes after it, `… in TextureAtlas::upload`.
fn game_frame(report: &str) -> Option<String> {
    let stack = report_stack(report);
    let root = stack
        .rfind("\nCaused by: ")
        .map_or(stack, |at| &stack[at..]);
    let found = |packages| first_frame(root, packages).or_else(|| first_frame(stack, packages));
    let at = found(GAME_CODE)?;
    if found(GRAPHICS_CHECKS).as_ref() != Some(&at) {
        return Some(at);
    }
    Some(match found(&["net.minecraft."]) {
        Some(asked) => format!("{at} in {asked}"),
        None => at,
    })
}

/// The packages of the graphics layer that check what they are asked for: 26.2 and older, 26.3 and
/// later.
const GRAPHICS_CHECKS: &[&str] = &[
    "com.mojang.blaze3d.systems.",
    "com.mojang.renderpearl.frontend.",
];

/// Minecraft's code and Mojang's libraries.
const GAME_CODE: &[&str] = &["net.minecraft.", "com.mojang."];
/// ... and what a thread stands in under them: Java itself and the window and graphics library.
const GAME_AND_BELOW: &[&str] = &[
    "net.minecraft.",
    "com.mojang.",
    "org.lwjgl.",
    "java.",
    "jdk.",
    "sun.",
];

/// The first frame of `stack` in `packages`, as `Class::method`.
fn first_frame(stack: &str, packages: &[&str]) -> Option<String> {
    let plain = |name: &str| {
        (1..=40).contains(&name.len())
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    stack.lines().find_map(|line| {
        let frame = FRAME_CLASS.captures(line)?;
        let (class, method) = (&frame[1], &frame[2]);
        if !packages.iter().any(|package| class.starts_with(package)) {
            return None;
        }
        let class = class.rsplit('.').next()?.split('$').next()?;
        // `lambda$addMainPass$0` is `addMainPass`'s code; `<init>` a constructor.
        let method = match method {
            "<init>" | "<clinit>" => "new",
            _ => method
                .strip_prefix("lambda$")
                .unwrap_or(method)
                .split('$')
                .next()?,
        };
        (plain(class) && plain(method)).then(|| format!("{class}::{method}"))
    })
}

/// What a frozen game was doing, from closed lists as everything here: why it stood (`frozen`
/// while it worked or sat in a driver, `waiting` for another thread, `collecting` memory,
/// `stalled` when the whole game stood with it: the computer was out of memory and moving it to
/// the disk), and where ([`place`]): `frozen at GLFW::glfwSwapBuffers in Window::updateDisplay`,
/// `waiting at Unsafe::park in ChunkMap::tick by sodium`. A lock's owner says more than the thread
/// that waits for it, so its frames are the ones named then.
pub(super) fn frozen(freeze: &Freeze) -> String {
    let why = if freeze.out_of_memory() {
        "collecting"
    } else if freeze.stalled() {
        "stalled"
    } else if freeze.state == "RUNNABLE" {
        "frozen"
    } else {
        "waiting"
    };
    let stack = if freeze.owner.is_empty() {
        &freeze.stack
    } else {
        &freeze.owner
    };
    format!("{why}{}", place("at", stack))
}

/// The mod whose own code a frozen game stood in (or the thread that held the lock it waited for):
/// the innermost frame past Java's own is the mod's. A frame of the game or of a library there says
/// nothing of the mods further out, and neither does a library mod's.
pub(super) fn frozen_mod(freeze: &Freeze) -> Option<StackMod> {
    const JAVA: [&str; 3] = ["java.", "jdk.", "sun."];
    let stack = if freeze.owner.is_empty() {
        &freeze.stack
    } else {
        &freeze.owner
    };
    let inner = stack.lines().find(|line| {
        FRAME_CLASS
            .captures(line)
            .is_some_and(|frame| !JAVA.iter().any(|java| frame[1].starts_with(java)))
    })?;
    frame_mod(inner).filter(|stood_in| !stood_in.carrier())
}

/// Where a stack was: the innermost frame of Java, the graphics library or the game, after `word`
/// (unless it is the game's own), the game's own under it, and the known mod among the top frames
/// (` at Unsafe::park in ChunkMap::tick by sodium`). Each part starts with a space; empty when the
/// stack names none of them.
fn place(word: &str, stack: &str) -> String {
    let mut said = String::new();
    let top = first_frame(stack, GAME_AND_BELOW);
    let game = first_frame(stack, GAME_CODE);
    if let Some(top) = top.filter(|top| Some(top) != game.as_ref()) {
        said.push(' ');
        said.push_str(word);
        said.push(' ');
        said.push_str(&top);
    }
    if let Some(game) = game {
        said.push_str(" in ");
        said.push_str(&game);
    }
    let culprit = culprit(&[], &stack_mods(stack));
    if culprit != "none" {
        said.push_str(" by ");
        said.push_str(culprit);
    }
    said
}

/// The Java code that called into the native code a JVM fatal error hit, from its log's `Java
/// frames:` (else its `Native frames:`, where they stand among the native ones), told as
/// [`place`] tells a freeze: `from GL11C::nglDrawElements in LevelRenderer::renderLevel by sodium`.
/// `None` when the thread ran no Java (a driver's own thread) or names nothing on the lists.
fn native_caller(log: &str) -> Option<String> {
    let section = ["\nJava frames:", "\nNative frames:"]
        .iter()
        .find_map(|header| log.find(header).map(|at| &log[at + 1..]))?;
    let stack: String = section
        .lines()
        .skip(1)
        .take_while(|line| !line.trim().is_empty())
        .filter_map(|line| FATAL_JAVA_FRAME.captures(line))
        .map(|frame| format!("\tat {}(x)\n", &frame[1]))
        .collect();
    let said = place("from", &stack);
    let said = said.trim_start();
    (!said.is_empty()).then(|| said.to_owned())
}

/// Where the game was: the crash report's description, when it is one the game writes.
fn phase(report: &str) -> Option<&'static str> {
    let said = DESCRIPTION.captures(report)?;
    // `Client shutdown from post-main` (26.2 and later) is a `Client shutdown`.
    let said = said[1].split(" from ").next().unwrap_or_default().trim();
    PHASES
        .iter()
        .find(|phase| phase.eq_ignore_ascii_case(said))
        .copied()
}

/// The trace of a crash the analyzer classified as `kind` (see the module). `report` is the
/// crash report or JVM fatal error log of the run, `text` all it read; `opening` when the game's
/// window had not shown.
pub(super) fn trace(
    text: &str,
    report: Option<&str>,
    exit_code: Option<i32>,
    kind: CrashKind,
    suspects: &[CrashSuspect],
    opening: bool,
) -> CrashTrace {
    let game_report = report.filter(|report| report.contains(REPORT_HEADER));
    if game_report.is_none()
        && let Some(family) = fatal_family(text)
    {
        let log = report.unwrap_or(text);
        return CrashTrace {
            sig: format!("native/{family}"),
            phase: None,
            at: native_caller(log),
            opening,
            fault: Some(NativeFault::new(fault_error(log), fault_thread(log))),
            path_letters: false,
            closed: false,
            mipmaps: false,
            loading: false,
        };
    }
    if let Some(report) = game_report {
        let exception = root_exception(report).unwrap_or_else(|| "other".to_owned());
        // A mod failing the loader's checks names the mods it broke: the trace names the mod
        // whose code failed (the analyzer's suspects), never the frames of a healthy one.
        let frames = if matches!(kind, CrashKind::ModCrash | CrashKind::Unknown) {
            stack_mods(report)
        } else {
            Vec::new()
        };
        let named: Vec<CrashSuspect> = suspects
            .iter()
            .filter(|suspect| suspect.reason != SuspectReason::Missing)
            .cloned()
            .collect();
        let culprit = culprit(&named, &frames);
        return CrashTrace {
            sig: format!("java/{exception}/{culprit}"),
            phase: phase(report),
            at: (culprit == "none").then(|| game_frame(report)).flatten(),
            opening,
            fault: None,
            path_letters: false,
            closed: false,
            mipmaps: false,
            loading: false,
        };
    }
    CrashTrace {
        sig: format!("exit/{}", exit_name(exit_code)),
        phase: None,
        at: None,
        opening,
        fault: None,
        path_letters: false,
        closed: false,
        mipmaps: false,
        loading: false,
    }
}

/// What a failure leaves at the end of the output: a stack, or the JVM's own words when it could
/// not start.
static FAILURE_END: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?:^|\s)at [\w$.<>/@-]+\([^)]*\)|\.\.\. \d+ more\b|\bCaused by: |\bException in thread |^\s*Error: |^\s*Error occurred during ",
    )
    .expect("valid regex")
});
/// The JVM's words for a failure nobody logged: they follow any log line.
static OWN_WORDS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\bException in thread |^\s*Error: |^\s*Error occurred during ")
        .expect("valid regex")
});
/// Fabric Loader's words when it does not start the game (its window with them stays open until the
/// player closes it).
const LOADER_GAVE_UP: [&str; 2] = ["Incompatible mods found!", "Incompatible mod set!"];
/// How far from the output's end a failure may stand (a shutdown hook still logs a line or two).
const FAILURE_END_LINES: usize = 6;

/// A log line of a level that says the game went on: a stack below it is only a warning's.
static LIVED_THROUGH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\[[^\]]*\] \[[^\]]*/(?:WARN|INFO|DEBUG|TRACE)\]").expect("valid regex")
});
/// A log line of any level.
static LOGGED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\[[^\]]*\] \[[^\]]*/[A-Z]+\]").expect("valid regex"));

/// Whether the game may have been closed instead of failing (CRASH-2220): it left no crash report
/// (`reported`), it ended with a code Windows' Task Manager and `taskkill` give a program (`1`; `-1`
/// from others; `137` for a signal; the one of a window that stopped responding), and its output does
/// not end in a failure. An error the game logged earlier and lived through says nothing, nor does
/// the stack of a warning at the very end (modded starts print many).
pub(super) fn closed(output: &str, reported: bool, exit_code: Option<i32>) -> bool {
    !reported
        && matches!(exit_code, None | Some(-1..=1 | 137 | NOT_RESPONDING_EXIT))
        && !LOADER_GAVE_UP.iter().any(|said| output.contains(said))
        && !ends_in_failure(output)
}

fn ends_in_failure(output: &str) -> bool {
    let lines: Vec<&str> = output
        .lines()
        .rev()
        .filter(|line| !line.trim().is_empty())
        .collect();
    let mut at = 0;
    while at < lines.len().min(FAILURE_END_LINES) {
        if !FAILURE_END.is_match(lines[at]) {
            at += 1;
            continue;
        }
        // Up to the line that logged it; what no log line starts is the JVM's own.
        let above = &lines[at..];
        let logged = above.iter().position(|line| LOGGED.is_match(line));
        let block = &above[..logged.unwrap_or(above.len())];
        let warned = logged.is_some_and(|i| LIVED_THROUGH.is_match(above[i]))
            && !block.iter().any(|line| OWN_WORDS.is_match(line));
        if !warned {
            return true;
        }
        at += block.len() + 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::{CrashAdvice, CrashInput, SuggestedAction, analyze_crash};
    use super::*;

    fn shown(
        output: &str,
        report: Option<&str>,
        exit_code: Option<i32>,
    ) -> super::super::CrashDiagnosis {
        analyze_crash(&CrashInput {
            output,
            crash_report: report,
            exit_code,
            runtime: Duration::from_secs(1800),
            java_major: Some(25),
            required_java: Some(25),
            window_shown: true,
            ..CrashInput::default()
        })
    }

    fn hs_err(frame: &str) -> String {
        format!(
            "#\n# A fatal error has been detected by the Java Runtime Environment:\n#\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x00007ffe1b2c3d4e, pid=4242, tid=1717\n#\n# JRE version: OpenJDK Runtime Environment (25.0.1+8) (build 25.0.1+8-LTS)\n# Problematic frame:\n# {frame}\n#\n# Core dump will be written. Default location: C:\\Users\\KorAtesi\\AppData\\Roaming\\x\\hs_err_pid4242.mdmp\n"
        )
    }

    const PLAYING: &str = "[18:02:11] [Render thread/INFO]: Loaded 1290 advancements\n";

    fn report(description: &str, stack: &str) -> String {
        format!(
            "---- Minecraft Crash Report ----\n// Shall we play a game?\n\nTime: 2026-11-12 18:31:03\nDescription: {description}\n\n{stack}\n\nA detailed walkthrough of the error, its code path and all known details is as follows:\n---------------------------------------------------------------------------------------\n\n-- Head --\nThread: Render thread\nStacktrace:\n\tat java.base/java.lang.Thread.run(Thread.java:1583)\n\n-- System Details --\nDetails:\n\tMinecraft Version: 26.1.2\n\tOperating System: Windows 11 (amd64) version 10.0\n\tJava Version: 25.0.1, Microsoft\n\tLaunched Version: fabric-loader-0.18.1-26.1.2\n\tBackend Library: LWJGL version 3.3.3\n\tUser: KorAtesi\n"
        )
    }

    #[test]
    fn native_crashes_name_the_family_of_their_module() {
        for (frame, sig) in [
            ("C  [atio6axx.dll+0x1b8a0f]", "native/gpu-amd"),
            ("C  [nvoglv64.dll+0xd5c3a]", "native/gpu-nvidia"),
            ("C  [ig9icd64.dll+0x2a1b3]", "native/gpu-intel"),
            ("V  [jvm.dll+0x3e1f20]", "native/jvm"),
            (
                "J 41234 c2 net.minecraft.client.renderer.LevelRenderer.renderLevel(Lnet/minecraft/client/DeltaTracker;)V (812 bytes) @ 0x00000201",
                "native/java-code",
            ),
            ("C  [lwjgl_opengl.dll+0x12ab]", "native/lwjgl"),
            ("C  [OpenAL.dll+0x9a1c]", "native/openal"),
            ("C  [freetype.dll+0x1f2e3]", "native/freetype"),
            ("C  [ntdll.dll+0xa1b2c]", "native/system"),
            ("C  [RTSSHooks64.dll+0x1b8a0f]", "native/overlay-rtss"),
            ("C  [DiscordHook64.dll+0x3c4d]", "native/overlay-discord"),
            ("C  [KorAtesi_tools.dll+0x10]", "native/other"),
            ("C  0x00007ffe1b2c3d4e", "native/no-module"),
            // A stub the JVM made itself: no module, the JVM's code all the same.
            ("v  ~VtableBlob 0x00000201f3a6cd20", "native/java-code"),
            (
                "v  ~StubRoutines::jbyte_disjoint_arraycopy_avx3 0x1",
                "native/java-code",
            ),
            // macOS names its drivers and frameworks without an ending.
            (
                "C  [AppleIntelKBLGraphicsGLDriver+0x1b8a0f]",
                "native/gpu-intel",
            ),
            ("C  [AMDRadeonX6000GLDriver+0x12ab]", "native/gpu-amd"),
            ("C  [GeForceGLDriver+0x12ab]", "native/gpu-nvidia"),
            ("C  [AppleMetalOpenGLRenderer+0x12ab]", "native/gpu-apple"),
            ("C  [GLEngine+0x9a1c]", "native/opengl"),
            ("C  [libGPUSupportMercury.dylib+0x9a1c]", "native/opengl"),
            ("C  [libobjc.A.dylib+0x1f2e3]", "native/system"),
            ("C  [AppKit+0x1f2e3]", "native/system"),
            ("C  [SDL3.dll+0x1f2e3]", "native/sdl"),
            ("C  [jna8093123456789.dll+0x1f2e3]", "native/jna"),
        ] {
            let d = shown(PLAYING, Some(&hs_err(frame)), Some(1));
            assert_eq!(d.trace.sig, sig, "{frame}");
            assert!(d.trace.phase.is_none());
            assert!(!d.trace.sig.contains("KorAtesi"), "{frame}");
        }
    }

    #[test]
    fn overlay_hooks_are_another_program_not_the_driver() {
        for frame in [
            "C  [RTSSHooks64.dll+0x1b8a0f]",
            "C  [gameoverlayrenderer64.dll+0x8c2f1]",
            "C  [nvspcap64.dll+0x4e21]",
            "C  [graphics-hook64.dll+0x21f0]",
        ] {
            for window in [false, true] {
                let d = analyze_crash(&CrashInput {
                    output: PLAYING,
                    crash_report: Some(&hs_err(frame)),
                    exit_code: Some(1),
                    window_shown: window,
                    ..CrashInput::default()
                });
                assert_eq!(d.kind, CrashKind::OtherProgram, "{frame} window={window}");
                assert!(d.suspects.is_empty());
                assert!(d.mods.is_empty());
            }
        }
        // The driver's own frame stays a driver crash.
        let d = shown(PLAYING, Some(&hs_err("C  [amdvlk64.dll+0x51a2b]")), Some(1));
        assert_eq!(d.kind, CrashKind::GraphicsDriver);
        assert_eq!(d.trace.sig, "native/gpu-amd");
    }

    #[test]
    fn a_frozen_game_windows_closed_is_not_responding() {
        let d = shown(PLAYING, None, Some(NOT_RESPONDING_EXIT));
        assert_eq!(d.kind, CrashKind::NotResponding);
        assert_eq!(d.trace.sig, "exit/hung");
        // No overlay mod watched it: only that it was in a world.
        assert_eq!(d.trace.at.as_deref(), Some("unwatched in world"));
        let menu = shown(
            "[18:01:02] [Render thread/INFO]: Sound engine started
",
            None,
            Some(NOT_RESPONDING_EXIT),
        );
        assert_eq!(menu.trace.at.as_deref(), Some("unwatched"));
        assert!(d.suspects.is_empty());
        for text in [&d.title_tr, &d.hint_tr] {
            assert!(
                !text.contains("0x") && !text.contains("805306369"),
                "{text}"
            );
        }
        // A cause the output names still wins (the game ran out of memory, then hung).
        let d = shown(
            "[18:02:11] [Render thread/ERROR]: java.lang.OutOfMemoryError: Java heap space\n",
            None,
            Some(NOT_RESPONDING_EXIT),
        );
        assert_eq!(d.kind, CrashKind::OutOfMemory);
        assert_eq!(d.trace.sig, "exit/hung");
    }

    #[test]
    fn exit_codes_are_named_from_a_closed_list() {
        for (code, sig) in [
            (Some(-1_073_741_819), "exit/access-violation"),
            (Some(-1_073_740_791), "exit/buffer-overrun"),
            (Some(1), "exit/1"),
            (Some(-1), "exit/-1"),
            (Some(-1_073_741_818), "exit/in-page-error"),
            (Some(-1_073_740_771), "exit/callback-exception"),
            (Some(-529_697_949), "exit/cpp-exception"),
            (Some(-1_066_598_274), "exit/dll-missing"),
            (Some(-1_073_741_502), "exit/dll-init-failed"),
            (Some(-1_073_741_523), "exit/commit-limit"),
            (Some(-2_147_483_645), "exit/breakpoint"),
            (Some(1_073_807_364), "exit/session-end"),
            (Some(31_337), "exit/other"),
            (None, "exit/none"),
        ] {
            let d = shown(PLAYING, None, code);
            assert_eq!(d.trace.sig, sig, "{code:?}");
        }
    }

    #[test]
    fn an_in_game_crash_report_with_a_mod_in_its_stack_is_a_mod_crash() {
        let stack = "java.lang.NullPointerException: Cannot invoke \"Object.toString()\" because \"<local4>\" is null\n\
            \tat net.minecraft.client.gui.Gui.handler$zza000$xaerominimap$onRender(Gui.java:412)\n\
            \tat net.minecraft.client.gui.Gui.render(Gui.java:200)\n\
            \tat net.minecraft.client.renderer.GameRenderer.render(GameRenderer.java:999)";
        let crash = report("Rendering overlay", stack);
        let d = shown(PLAYING, Some(&crash), Some(-1));
        assert_eq!(d.kind, CrashKind::ModCrash);
        assert_eq!(d.mods, ["xaerominimap"]);
        assert_eq!(d.trace.sig, "java/NullPointerException/xaero");
        assert_eq!(d.trace.phase, Some("Rendering overlay"));
        // The player's name in the report never reaches the trace.
        assert!(!d.trace.sig.contains("KorAtesi"));
    }

    #[test]
    fn a_mod_class_at_the_top_of_the_stack_names_its_mod() {
        let stack = "java.lang.IllegalStateException: Buffer is not mapped\n\
            \tat net.caffeinemc.mods.sodium.client.render.chunk.RenderSection.upload(RenderSection.java:88)\n\
            \tat net.minecraft.client.renderer.LevelRenderer.renderLevel(LevelRenderer.java:1100)";
        let d = shown(PLAYING, Some(&report("Unexpected error", stack)), Some(-1));
        assert_eq!(d.kind, CrashKind::ModCrash);
        assert_eq!(
            d.suspects[0].class_name.as_deref(),
            Some("net.caffeinemc.mods.sodium.client.render.chunk.RenderSection")
        );
        assert_eq!(d.trace.sig, "java/IllegalStateException/sodium");
        // A mod outside the list is only `mod`: its package may name its author.
        let stack = "java.lang.IllegalStateException: boom\n\
            \tat com.korates.secretmod.Thing.tick(Thing.java:3)\n\
            \tat net.minecraft.world.entity.Entity.tick(Entity.java:10)";
        let d = shown(PLAYING, Some(&report("Ticking entity", stack)), Some(-1));
        assert_eq!(d.kind, CrashKind::ModCrash);
        assert_eq!(d.trace.sig, "java/IllegalStateException/mod");
        assert_eq!(d.trace.phase, Some("Ticking entity"));
        // A mod's own exception class is `other`; the root cause wins over its wrapper.
        let stack = "net.minecraft.ReportedException: Ticking entity\n\
            \tat net.minecraft.server.MinecraftServer.tickChildren(MinecraftServer.java:1)\n\
            Caused by: com.korates.secretmod.SecretException: no\n\
            \tat com.korates.secretmod.Thing.tick(Thing.java:3)";
        let d = shown(PLAYING, Some(&report("Ticking entity", stack)), Some(-1));
        assert_eq!(d.trace.sig, "java/other/mod");
    }

    #[test]
    fn a_static_initializer_that_failed_earlier_names_its_first_exception() {
        // JDK 17+: the class's first failure, rethrown on every later use without a stack.
        let stack = "java.lang.NoClassDefFoundError: Could not initialize class xaero.common.misc.Misc\n\
            \tat xaero.common.HudMod.tick(HudMod.java:12)\n\
            \tat net.minecraft.client.Minecraft.tick(Minecraft.java:40)\n\
            Caused by: java.lang.ExceptionInInitializerError: Exception java.lang.NullPointerException: Cannot invoke \"Object.getClass()\" [in thread \"Render thread\"]\n\
            \tat xaero.common.misc.Misc.<clinit>(Misc.java:3)";
        let d = shown(PLAYING, Some(&report("Unexpected error", stack)), Some(-1));
        assert_eq!(d.trace.sig, "java/NullPointerException/xaero");
        // A mod's own exception there is `other`, as anywhere.
        let stack = "java.lang.NoClassDefFoundError: Could not initialize class xaero.common.misc.Misc\n\
            \tat xaero.common.HudMod.tick(HudMod.java:12)\n\
            Caused by: java.lang.ExceptionInInitializerError: Exception com.korates.secret.Boom [in thread \"Render thread\"]";
        let d = shown(PLAYING, Some(&report("Unexpected error", stack)), Some(-1));
        assert_eq!(d.trace.sig, "java/other/xaero");
        // A first failure keeps its cause, as before.
        let stack = "java.lang.ExceptionInInitializerError\n\
            \tat xaero.common.HudMod.tick(HudMod.java:12)\n\
            Caused by: java.lang.IllegalStateException: not ready\n\
            \tat xaero.common.misc.Misc.<clinit>(Misc.java:3)";
        let d = shown(PLAYING, Some(&report("Unexpected error", stack)), Some(-1));
        assert_eq!(d.trace.sig, "java/IllegalStateException/xaero");
    }

    #[test]
    fn the_official_packs_mods_are_named() {
        assert_eq!(known_mod_by_id("replaymod"), Some("replaymod"));
        assert_eq!(
            known_mod_by_class("org.redlance.dima_dencep.mods.rrls.Rrls"),
            Some("rrls")
        );
        assert_eq!(
            known_mod_by_class("com.thecsdev.commonmc.api.Thing"),
            Some("tcdcommons")
        );
    }

    #[test]
    fn a_vanilla_stack_names_no_mod_and_stays_unknown() {
        let stack = "java.lang.ArrayIndexOutOfBoundsException: Index 5 out of bounds for length 4\n\
            \tat net.minecraft.world.level.chunk.PalettedContainer.get(PalettedContainer.java:1)\n\
            \tat net.minecraft.client.renderer.chunk.SectionCompiler.compile(SectionCompiler.java:2)";
        let d = shown(PLAYING, Some(&report("Batching chunks", stack)), Some(-1));
        assert_eq!(d.kind, CrashKind::Unknown);
        assert_eq!(d.trace.sig, "java/ArrayIndexOutOfBoundsException/none");
        assert_eq!(d.trace.phase, Some("Batching chunks"));
        // A description the game does not write is not kept.
        let d = shown(
            PLAYING,
            Some(&report("KorAtesi's world exploded", stack)),
            Some(-1),
        );
        assert_eq!(d.trace.phase, None);
    }

    /// TELEM-2224: a slow computer loads for longer than a start is given, its window shown all
    /// along. The game's own report tells it was no game yet.
    #[test]
    fn a_report_from_the_loading_screen_is_a_start_however_long_it_took() {
        let stack = "java.lang.IllegalStateException: boom\n\
            \tat net.minecraft.client.Minecraft.run(Minecraft.java:1)";
        let crash = |output: &str, phase: &str| {
            analyze_crash(&CrashInput {
                output,
                crash_report: Some(&report(phase, stack)),
                exit_code: Some(-1),
                runtime: Duration::from_secs(400),
                window_shown: true,
                ..CrashInput::default()
            })
            .trace
            .loading
        };
        let loading = "[18:02:11] [Render thread/INFO]: Reloading ResourceManager: vanilla\n";
        assert!(crash(loading, "Initializing game"));
        assert!(crash(loading, "Rendering overlay"));
        // A reload while playing shows the same screen.
        assert!(!crash(PLAYING, "Rendering overlay"));
        assert!(!crash(loading, "Unexpected error"));
        assert!(!shown(PLAYING, None, Some(1)).trace.loading);
    }

    #[test]
    fn before_the_window_a_report_with_mods_stays_what_it_was() {
        let stack = "java.lang.IllegalStateException: boom\n\
            \tat net.caffeinemc.mods.sodium.client.SodiumClientMod.onInitialize(SodiumClientMod.java:1)";
        let d = analyze_crash(&CrashInput {
            output: "[18:02:11] [main/INFO]: Loading Minecraft 26.1.2 with Fabric Loader 0.18.1",
            crash_report: Some(&report("Initializing game", stack)),
            exit_code: Some(-1),
            ..CrashInput::default()
        });
        assert_ne!(d.kind, CrashKind::ModCrash);
        assert_eq!(d.trace.sig, "java/IllegalStateException/sodium");
        assert_eq!(d.trace.phase, Some("Initializing game"));
    }

    /// A JVM fatal error log with its thread part and a process part that quotes exceptions the
    /// game caught before.
    fn fatal(error: &str, siginfo: &str, thread: &str, frame: &str) -> String {
        format!(
            "#\n# A fatal error has been detected by the Java Runtime Environment:\n#\n#  {error}\n#\n# JRE version: OpenJDK Runtime Environment Microsoft-12574223 (25.0.1+8) (build 25.0.1+8-LTS)\n# Problematic frame:\n# {frame}\n#\n\n---------------  S U M M A R Y ------------\n\nHost: AMD Ryzen 7 5800X 8-Core Processor, 16 cores, 31G,  Windows 11 , 64 bit Build 26100\n\n---------------  T H R E A D  ---------------\n\n{thread}\n\nStack: [0x0000003a29800000,0x0000003a29900000]\n\n{siginfo}\n\n---------------  P R O C E S S  ---------------\n\nExceptions (2 events):\nEvent: 8601.2 Thread 0x000001b8d0638980 Exception <a 'java/nio/file/AccessDeniedException'{{0x00000007}}: C:\\Users\\KorAtesi\\x> (0x00000007) thrown\nEvent: 8602.0 Thread 0x000001b8d0638980 Exception <a 'java/lang/OutOfMemoryError'{{0x00000008}}> (0x00000008) thrown\n\n---------------  S Y S T E M  ---------------\n\nOS:\n Windows 11 , 64 bit Build 26100\n"
        )
    }

    const AV: &str =
        "EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x00007ffe1b2c3d4e, pid=4242, tid=1717";
    const WILD: &str =
        "siginfo: EXCEPTION_ACCESS_VIOLATION (0xc0000005), reading address 0x00000473000007d4";
    const GC: &str = "Current thread (0x000001b8d0638980):  GCTaskThread \"GC Thread#3\" [id=1717]";

    #[test]
    fn a_fatal_error_names_its_error_and_the_kind_of_thread_it_hit() {
        let null =
            "siginfo: EXCEPTION_ACCESS_VIOLATION (0xc0000005), reading address 0x0000000000000010";
        let thread = |kind: &str, name: &str| {
            format!(
                "Current thread (0x000001b8d0638980):  {kind} \"{name}\" daemon [_thread_in_native, id=1717]"
            )
        };
        for (error, siginfo, current, want) in [
            (AV, WILD, GC.to_owned(), ("av", "gc")),
            (
                AV,
                null,
                thread("JavaThread", "C2 CompilerThread0"),
                ("av-null", "jit"),
            ),
            (
                AV,
                WILD,
                thread("CompilerThread", "C1 CompilerThread0"),
                ("av", "jit"),
            ),
            (
                AV,
                WILD,
                thread("JavaThread", "Render thread"),
                ("av", "render"),
            ),
            (
                AV,
                WILD,
                thread("JavaThread", "Server thread"),
                ("av", "server"),
            ),
            (
                AV,
                WILD,
                thread("JavaThread", "Worker-Main-125"),
                ("av", "worker"),
            ),
            (
                AV,
                WILD,
                thread("JavaThread", "KorAtesi's thread"),
                ("av", "java"),
            ),
            (AV, WILD, thread("VMThread", "VM Thread"), ("av", "vm")),
            (
                AV,
                WILD,
                thread("ConcurrentGCThread", "G1 Conc#0"),
                ("av", "gc"),
            ),
            (
                AV,
                WILD,
                thread("WorkerThread", "GC Thread#0"),
                ("av", "gc"),
            ),
            (
                AV,
                WILD,
                "Current thread is native thread".to_owned(),
                ("av", "native"),
            ),
            (
                "EXCEPTION_STACK_OVERFLOW (0xc00000fd) at pc=0x00007ffe1b2c3d4e, pid=4242, tid=1717",
                "",
                thread("JavaThread", "Render thread"),
                ("stack", "render"),
            ),
            (
                "EXCEPTION_IN_PAGE_ERROR (0xc0000006) at pc=0x00007ffe1b2c3d4e, pid=4242, tid=1717",
                "",
                String::new(),
                ("inpage", "other"),
            ),
            (
                "EXCEPTION_ILLEGAL_INSTRUCTION (0xc000001d) at pc=0x00007ffe1b2c3d4e, pid=4242",
                "",
                String::new(),
                ("ill", "other"),
            ),
            (
                "Internal Error (g1ConcurrentMark.cpp:1234), pid=4242, tid=1717",
                "",
                thread("ConcurrentGCThread", "G1 Conc#0"),
                ("internal", "gc"),
            ),
            (
                "SIGSEGV (0xb) at pc=0x00007f1b2c3d4e5f, pid=4242, tid=1717",
                "siginfo: si_signo: 11 (SIGSEGV), si_code: 1 (SEGV_MAPERR), si_addr: 0x0000000000000008",
                thread("JavaThread", "Render thread"),
                ("av-null", "render"),
            ),
        ] {
            let log = fatal(error, siginfo, &current, "V  [jvm.dll+0x3e1f20]");
            let d = shown(PLAYING, Some(&log), Some(1));
            assert_eq!(d.trace.sig, "native/jvm", "{error} {current}");
            let fault = d.trace.fault.expect("a fatal error's fault");
            assert_eq!((fault.error(), fault.thread()), want, "{error} {current}");
            assert!(FAULT_ERRORS.contains(&fault.error()));
            assert!(FAULT_THREADS.contains(&fault.thread()));
            assert!(!d.trace.opening);
            assert!(d.trace.in_jvm());
        }
        // While the window opened, in a driver.
        let log = fatal(
            AV,
            WILD,
            "Current thread is native thread",
            "C  [atio6axx.dll+0x1b8a0f]",
        );
        let d = analyze_crash(&CrashInput {
            output: PLAYING,
            crash_report: Some(&log),
            exit_code: Some(1),
            ..CrashInput::default()
        });
        assert_eq!(d.trace.sig, "native/gpu-amd");
        assert!(d.trace.opening);
        assert!(!d.trace.in_jvm());
        // Only a fatal error has a fault.
        assert_eq!(shown(PLAYING, None, Some(1)).trace.fault, None);
    }

    #[test]
    fn a_fatal_error_without_a_frame_is_still_the_jvms() {
        // The JVM could not get memory: its log has no problematic frame.
        let oom = "#\n# There is insufficient memory for the Java Runtime Environment to continue.\n# Native memory allocation (mmap) failed to map 65536 bytes. Error detail: committing reserved memory.\n# An error report file with more information is saved as:\n# C:\\Users\\KorAtesi\\hs_err_pid4242.log\n#\n#  Out of Memory Error (os_windows.cpp:3825), pid=4242, tid=1717\n#\n# JRE version: OpenJDK Runtime Environment (25.0.1+8) (build 25.0.1+8-LTS)\n";
        let d = shown(PLAYING, Some(oom), Some(1));
        assert_eq!(d.trace.sig, "native/jvm");
        assert_eq!(d.trace.fault.map(NativeFault::error), Some("oom"));
        // Memory the computer could not give is no reason to suspect an AOT cache.
        assert!(!d.trace.in_jvm());
        // A log cut short before its frame names no module.
        let cut = "#\n# A fatal error has been detected by the Java Runtime Environment:\n#\n#  EXCEPTION_ACCESS_VIOLATION (0xc0000005) at pc=0x00007ffe1b2c3d4e, pid=4242, tid=1717\n#\n";
        let d = shown(PLAYING, Some(cut), Some(1));
        assert_eq!(d.trace.sig, "native/other");
        assert_eq!(d.trace.fault.map(NativeFault::error), Some("av"));
        // Nothing fatal: the exit code.
        assert_eq!(shown(PLAYING, None, Some(1)).trace.sig, "exit/1");
    }

    #[test]
    fn what_a_fatal_errors_process_part_quotes_is_no_reason() {
        // The exceptions the game caught before (the log's events) are not why the JVM died.
        let log = fatal(AV, WILD, GC, "V  [jvm.dll+0x3e1f20]");
        let d = shown(PLAYING, Some(&log), Some(1));
        assert_eq!(d.kind, CrashKind::Unknown);
        assert_eq!(d.trace.sig, "native/jvm");
        assert!(
            d.suggested_actions
                .contains(&SuggestedAction::OpenCrashReport)
        );
    }

    #[test]
    fn a_crash_report_before_the_hang_says_what_happened() {
        let stack = "java.util.ConcurrentModificationException\n\
            \tat java.base/java.util.ArrayList$Itr.checkForComodification(ArrayList.java:1096)\n\
            \tat java.base/java.util.ArrayList$Itr.next(ArrayList.java:1050)\n\
            \tat net.minecraft.client.multiplayer.ClientLevel.tickEntities(ClientLevel.java:300)";
        let crash = report("Unexpected error", stack);
        let d = shown(PLAYING, Some(&crash), Some(NOT_RESPONDING_EXIT));
        assert_eq!(d.kind, CrashKind::Unknown);
        assert_eq!(d.trace.sig, "java/ConcurrentModificationException/none");
        assert_eq!(d.trace.phase, Some("Unexpected error"));
        // A mod in the report's stack is named, as without the hang.
        let stack = "java.util.ConcurrentModificationException\n\
            \tat java.base/java.util.ArrayList$Itr.checkForComodification(ArrayList.java:1096)\n\
            \tat net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.tick(SodiumWorldRenderer.java:88)";
        let crash = report("Unexpected error", stack);
        let d = shown(PLAYING, Some(&crash), Some(NOT_RESPONDING_EXIT));
        assert_eq!(d.kind, CrashKind::ModCrash);
        assert_eq!(d.trace.sig, "java/ConcurrentModificationException/sodium");
        // The server's watchdog reports a freeze: that stays one.
        let stack = "java.lang.Error: Watchdog\n\
            \tat net.minecraft.server.MinecraftServer.tickServer(MinecraftServer.java:1)";
        let crash = report("Watching Server", stack);
        let d = shown(PLAYING, Some(&crash), Some(NOT_RESPONDING_EXIT));
        assert_eq!(d.kind, CrashKind::NotResponding);
    }

    #[test]
    fn known_mods_by_id_and_by_package() {
        assert_eq!(known_mod_by_id("fabric-rendering-v1"), Some("fabric-api"));
        assert_eq!(
            known_mod_by_id("projects_overlay"),
            Some("projects-overlay")
        );
        assert_eq!(known_mod_by_id("Sodium"), Some("sodium"));
        assert_eq!(known_mod_by_id("korates_mod"), None);
        assert_eq!(
            known_mod_by_class("gg.projects.overlay.voice.VoiceHud"),
            Some("projects-overlay")
        );
        assert_eq!(known_mod_by_class("com.korates.Thing"), None);
        // Every name a trace may carry passes the service's location pattern.
        let ok = |s: &str| {
            !s.is_empty()
                && s.len() <= 40
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
        };
        for &(key, _, _) in KNOWN_MODS {
            assert!(ok(key), "{key}");
        }
        for &(_, family) in NATIVE_FAMILIES {
            assert!(ok(family), "{family}");
        }
    }

    /// The JVM's fatal error log of a crash in `frame`, with the thread it hit and its Java frames.
    fn hs_err_in(frame: &str, thread: &str, java_frames: &str) -> String {
        format!(
            "{}\n---------------  T H R E A D  ---------------\n\n{thread}\n\nStack: [0x0000003a29800000,0x0000003a29900000]\nNative frames: (J=compiled Java code, j=interpreted, Vv=VM code, C=native code)\n{frame}\n{java_frames}\n\nJava frames: (J=compiled Java code, j=interpreted, Vv=VM code)\n{java_frames}\n\nsiginfo: EXCEPTION_ACCESS_VIOLATION (0xc0000005), reading address 0x00000473000007d4\n\n---------------  P R O C E S S  ---------------\n\nDynamic libraries:\n0x00007ff6 C:\\Users\\KorAtesi\\AppData\\Roaming\\x\\javaw.exe\n",
            hs_err(frame)
        )
    }

    const RENDER: &str = "Current thread (0x000001b8d0638980):  JavaThread \"Render thread\" [_thread_in_native, id=1717]";

    #[test]
    fn more_modules_are_named_on_both_systems() {
        for (frame, sig) in [
            ("C  [aswhook.dll+0x1f2e3]", "native/security-avast"),
            ("C  [atcuf64.dll+0x1f2e3]", "native/security-bitdefender"),
            ("C  [NahimicOSD.dll+0x1f2e3]", "native/overlay-nahimic"),
            ("C  [NahimicAPO4.dll+0x1f2e3]", "native/audio"),
            ("C  [bdcamvk64.dll+0x1f2e3]", "native/overlay-bandicam"),
            ("C  [vulkan-1.dll+0x1f2e3]", "native/vulkan"),
            ("C  [d3d12core.dll+0x1f2e3]", "native/directx"),
            ("C  [igdgmm64.dll+0x1f2e3]", "native/gpu-intel"),
            ("C  [nvapi64.dll+0x1f2e3]", "native/gpu-nvidia"),
            ("C  [jemalloc.dll+0x1f2e3]", "native/lwjgl"),
            ("C  [AudioSes.dll+0x1f2e3]", "native/audio"),
            ("C  [RltkAPO64.dll+0x1f2e3]", "native/audio"),
            ("C  [java.dll+0x1f2e3]", "native/java-lib"),
            ("C  [zip.dll+0x1f2e3]", "native/java-lib"),
            ("C  [dbghelp.dll+0x1f2e3]", "native/system"),
            ("C  0x00007ffe1b2c3d4e", "native/no-module"),
            // macOS and Linux: GLFW is the window library's, not OpenGL's.
            ("C  [libglfw.dylib+0x1f2e3]", "native/lwjgl"),
            ("C  [libGL.so.1+0x1f2e3]", "native/opengl"),
            ("C  [libglib-2.0.so.0+0x1f2e3]", "native/system"),
            ("C  [Metal+0x1f2e3]", "native/metal"),
            ("C  [AGXMetalG13X+0x1f2e3]", "native/gpu-apple"),
            ("C  [CoreAudio+0x1f2e3]", "native/audio"),
            ("C  [libnio.dylib+0x1f2e3]", "native/java-lib"),
            ("C  [libsystem_kernel.dylib+0x1f2e3]", "native/system"),
            ("C  [libdyld.dylib+0x1f2e3]", "native/system"),
            ("C  [libc++.1.dylib+0x1f2e3]", "native/system"),
            ("C  [libc++abi.dylib+0x1f2e3]", "native/system"),
        ] {
            let d = shown(PLAYING, Some(&hs_err(frame)), Some(1));
            assert_eq!(d.trace.sig, sig, "{frame}");
        }
    }

    #[test]
    fn a_security_programs_hook_is_another_program() {
        for window in [false, true] {
            let d = analyze_crash(&CrashInput {
                output: PLAYING,
                crash_report: Some(&hs_err("C  [aswhook.dll+0x1b8a0f]")),
                exit_code: Some(1),
                window_shown: window,
                ..CrashInput::default()
            });
            assert_eq!(d.kind, CrashKind::OtherProgram, "window={window}");
            assert_eq!(d.advice, Some(CrashAdvice::SecurityProgram));
        }
        // An overlay's hook has the kind's own advice.
        let d = shown(
            PLAYING,
            Some(&hs_err("C  [RTSSHooks64.dll+0x1b8a0f]")),
            Some(1),
        );
        assert_eq!(d.advice, None);
    }

    /// TELEM-2224: a check of the graphics layer's says who asked for the texture, and a texture
    /// with too many mipmap levels is told apart from one that is wrong otherwise.
    #[test]
    fn a_refused_texture_says_who_asked_for_it() {
        let refused = |words: &str, class: &str| {
            let failure = format!(
                "java.lang.IllegalArgumentException: {words}\n\
                 \tat {class}.verifyTextureCreationArgs(FrontendGpuDevice.java:212)\n\
                 \tat {class}.createTexture(FrontendGpuDevice.java:180)\n\
                 \tat net.minecraft.client.renderer.texture.TextureAtlas.upload(TextureAtlas.java:91)"
            );
            shown(
                PLAYING,
                Some(&report("Initializing game", &failure)),
                Some(-1),
            )
        };
        let levels = "mipLevels must be at most 4 for a texture of width 8 and height 8 (asked for 5 mipLevels)";
        for (class, name) in [
            (
                "com.mojang.renderpearl.frontend.FrontendGpuDevice",
                "FrontendGpuDevice",
            ),
            ("com.mojang.blaze3d.systems.GpuDevice", "GpuDevice"),
        ] {
            let d = refused(levels, class);
            assert_eq!(d.trace.sig, "java/IllegalArgumentException/none");
            assert_eq!(
                d.trace.at,
                Some(format!(
                    "{name}::verifyTextureCreationArgs in TextureAtlas::upload"
                ))
            );
            assert!(d.trace.mipmaps);
            assert!(
                !refused("depthOrLayers must be at least 1", class)
                    .trace
                    .mipmaps
            );
        }
    }

    #[test]
    fn the_shader_mods_own_work_is_told_apart() {
        let trace = |sig: &str, at: Option<&str>| CrashTrace {
            sig: sig.to_owned(),
            at: at.map(str::to_owned),
            ..CrashTrace::default()
        };
        assert!(
            trace(
                "native/gpu-intel",
                Some("from GL20C::nglLinkProgram in GlStateManager::glLinkProgram by iris")
            )
            .in_shaders()
        );
        assert!(trace("java/IllegalStateException/iris", None).in_shaders());
        assert!(
            !trace(
                "native/gpu-intel",
                Some("from GL11C::nglDrawElements by sodium")
            )
            .in_shaders()
        );
        assert!(!trace("native/gpu-intel", None).in_shaders());
    }

    #[test]
    fn a_freeze_names_the_mod_it_stood_in() {
        let freeze = |stack: &str, owner: &str| Freeze {
            pid: 1,
            time_ms: 1,
            blocked_ms: 12_000,
            in_world: true,
            heap_used_mb: 0,
            heap_max_mb: 0,
            gc_ms: 0,
            held_ms: 0,
            recovered: false,
            sample_ms: 0,
            state: "RUNNABLE".into(),
            stack: stack.to_owned(),
            owner: owner.to_owned(),
        };
        let game = "\tat net.minecraft.client.Minecraft.runTick(Minecraft.java:1226)";
        let in_mod = format!(
            "\tat java.net.Socket.connect(java.base@25.0.1/Socket.java:633)\n\
             \tat com.example.slowmod.Sync.take(Sync.java:41)\n{game}"
        );
        let class = StackMod::Class("com.example.slowmod.Sync".into());
        assert_eq!(frozen_mod(&freeze(&in_mod, "")), Some(class.clone()));
        // The lock's owner says more than the thread that waits for it.
        assert_eq!(frozen_mod(&freeze(game, &in_mod)), Some(class));
        // The game's own code, or a library's under a mod, blames nobody.
        assert_eq!(frozen_mod(&freeze(&format!("{game}\n{in_mod}"), "")), None);
        let driver = format!("\tat org.lwjgl.glfw.GLFW.glfwSwapBuffers(Native Method)\n{in_mod}");
        assert_eq!(frozen_mod(&freeze(&driver, "")), None);
        assert_eq!(frozen_mod(&freeze("", "")), None);
        // It reaches the diagnosis as a weak suspect.
        let stood = freeze(&in_mod, "");
        let d = analyze_crash(&CrashInput {
            output: PLAYING,
            exit_code: Some(NOT_RESPONDING_EXIT),
            window_shown: true,
            freeze: Some(&stood),
            ..CrashInput::default()
        });
        assert_eq!(d.kind, CrashKind::NotResponding);
        assert_eq!(d.suspects.len(), 1);
        assert_eq!(d.suspects[0].reason, SuspectReason::InStackTrace);
        assert_eq!(
            d.suspects[0].class_name.as_deref(),
            Some("com.example.slowmod.Sync")
        );
    }

    #[test]
    fn the_graphics_stack_is_the_driver_on_every_system() {
        let mac = |frame: &str, window: bool| {
            analyze_crash(&CrashInput {
                output: PLAYING,
                crash_report: Some(&hs_err(frame)),
                exit_code: Some(134),
                window_shown: window,
                macos: true,
                ..CrashInput::default()
            })
        };
        for frame in [
            "C  [AppleIntelKBLGraphicsGLDriver+0x1b8a0f]",
            "C  [GLEngine+0x9a1c]",
            "C  [libGPUSupportMercury.dylib+0x9a1c]",
            "C  [Metal+0x9a1c]",
            "C  [libMoltenVK.dylib+0x9a1c]",
        ] {
            let d = mac(frame, true);
            assert_eq!(d.kind, CrashKind::GraphicsDriver, "{frame}");
            assert_eq!(d.advice, Some(CrashAdvice::MacDriverCrash), "{frame}");
            assert_eq!(mac(frame, false).advice, Some(CrashAdvice::MacGraphics));
        }
        // Windows: a driver on screen says so; Direct3D and Vulkan's loader are the driver's too.
        for frame in [
            "C  [nvoglv64.dll+0xd5c3a]",
            "C  [d3d12core.dll+0x10]",
            "C  [vulkan-1.dll+0x10]",
            "C  [opengl32.dll+0x10]",
        ] {
            let d = shown(PLAYING, Some(&hs_err(frame)), Some(1));
            assert_eq!(d.kind, CrashKind::GraphicsDriver, "{frame}");
            assert_eq!(d.advice, Some(CrashAdvice::DriverCrash), "{frame}");
        }
        // The game's own libraries are not the driver.
        for frame in ["C  [libsystem_kernel.dylib+0x10]", "C  [lwjgl.dll+0x10]"] {
            assert_eq!(mac(frame, true).kind, CrashKind::Unknown, "{frame}");
        }
    }

    #[test]
    fn a_frame_the_graphics_card_never_finished_is_the_driver() {
        for message in [
            "Failed to wait for frame completion",
            "Failed to complete GPU fence: 1285",
        ] {
            let stack = format!(
                "java.lang.IllegalStateException: {message}\n\
                 \tat com.mojang.renderpearl.backend.opengl.GlCommandEncoder.submit(GlCommandEncoder.java:120)\n\
                 \tat com.mojang.blaze3d.systems.RenderSystem.flipFrame(RenderSystem.java:100)\n\
                 \tat net.minecraft.client.Minecraft.runTick(Minecraft.java:1300)"
            );
            let crash = report("Unexpected error", &stack);
            let d = shown(PLAYING, Some(&crash), Some(-1));
            assert_eq!(d.kind, CrashKind::GraphicsDriver, "{message}");
            assert_eq!(d.advice, Some(CrashAdvice::DriverCrash));
            assert_eq!(d.trace.sig, "java/IllegalStateException/none");
            assert_eq!(d.trace.at.as_deref(), Some("GlCommandEncoder::submit"));
            assert!(d.trace.near_graphics());
            // A reload that failed on the packs before it does not make it theirs (CRASH-ENDS).
            let reload = "[12:46:12] [Render thread/INFO]: Caught error loading resourcepacks, removing all selected resourcepacks\njava.util.concurrent.CompletionException: net.minecraft.client.renderer.texture.StitcherException: Unable to fit: minecraft:block/stone - size: 4096x4096 - Maybe try a lower resolution resourcepack?\n\tat knot//net.minecraft.client.renderer.texture.Stitcher.stitch(Stitcher.java:67)\n[12:46:13] [Render thread/INFO]: next\n";
            let d = shown(reload, Some(&crash), Some(-1));
            assert_eq!(d.kind, CrashKind::GraphicsDriver, "{message}");
            assert_eq!(d.trace.at.as_deref(), Some("GlCommandEncoder::submit"));
        }
        // Another failure of the renderer is not.
        let stack = "java.lang.IllegalStateException: Cannot wait on a fence for the current submit\n\
            \tat com.mojang.renderpearl.backend.opengl.GlCommandEncoder.awaitSubmit(GlCommandEncoder.java:130)";
        let d = shown(PLAYING, Some(&report("Unexpected error", stack)), Some(-1));
        assert_eq!(d.kind, CrashKind::Unknown);
    }

    #[test]
    fn drawing_code_is_near_the_graphics() {
        let trace = |sig: &str, at: Option<&str>| CrashTrace {
            sig: sig.to_owned(),
            at: at.map(str::to_owned),
            ..CrashTrace::default()
        };
        assert!(trace("native/gpu-nvidia", None).near_graphics());
        assert!(
            trace(
                "native/lwjgl",
                Some("from GL11C::nglDrawElements in LevelRenderer::renderLevel by sodium")
            )
            .near_graphics()
        );
        assert!(
            trace(
                "native/java-code",
                Some("from GLFW::glfwSwapBuffers in Window::updateDisplay")
            )
            .near_graphics()
        );
        assert!(
            trace(
                "java/IllegalStateException/none",
                Some("RenderSystem::flipFrame")
            )
            .near_graphics()
        );
        assert!(
            trace(
                "java/IllegalStateException/none",
                Some("GlStateManager::_bindTexture")
            )
            .near_graphics()
        );
        // The game's other code, a class that only starts the same way, a freeze.
        assert!(!trace("native/jvm", Some("from Unsafe::park in ChunkMap::tick")).near_graphics());
        assert!(
            !trace(
                "java/NullPointerException/none",
                Some("LevelRenderer::update")
            )
            .near_graphics()
        );
        assert!(!trace("java/StitcherException/none", Some("Stitcher::m_118193_")).near_graphics());
        assert!(!trace("java/IllegalStateException/none", Some("Glowing::tick")).near_graphics());
        assert!(
            !trace(
                "exit/hung",
                Some("frozen at GLFW::glfwSwapBuffers in Window::updateDisplay")
            )
            .near_graphics()
        );
    }

    #[test]
    fn windows_ending_the_game_before_java_could_log_it_is_a_driver_or_an_overlay() {
        for code in [0xC000_0005_u32, 0xC000_0409, 0xC000_0374] {
            let code = code.cast_signed();
            let d = shown(PLAYING, None, Some(code));
            assert_eq!(d.kind, CrashKind::GraphicsDriver, "{code:x}");
            assert_eq!(d.advice, Some(CrashAdvice::DriverOrOverlay), "{code:x}");
            assert!(d.trace.sig.starts_with("exit/"));
        }
        // Java logged it: its log says where.
        let d = shown(
            PLAYING,
            Some(&hs_err("V  [jvm.dll+0x3e1f20]")),
            Some(-1_073_741_819),
        );
        assert_eq!(d.kind, CrashKind::Unknown);
        assert_eq!(d.advice, None);
        // While the window opened it is the driver's, as before.
        let d = analyze_crash(&CrashInput {
            output: PLAYING,
            exit_code: Some(-1_073_741_819),
            ..CrashInput::default()
        });
        assert_eq!(d.kind, CrashKind::GraphicsDriver);
        assert_eq!(d.advice, None);
        // Another exit on screen is no driver's.
        assert_eq!(shown(PLAYING, None, Some(1)).kind, CrashKind::Unknown);
    }

    #[test]
    fn a_mac_logs_window_errors_it_lives_through() {
        // macOS' window library complains of the context it first asks for, then opens one.
        let noise = "[18:02:01] [Render thread/ERROR]: GLFW error 65543: NSGL: The targeted version of macOS only supports forward-compatible core profile contexts for OpenGL 3.2 and above\n[18:02:01] [Render thread/WARN]: GLFW error 65542: Vulkan: Loader not found\n[18:02:11] [Render thread/INFO]: Loaded 1290 advancements\n";
        let mac = |report: &str| {
            analyze_crash(&CrashInput {
                output: noise,
                crash_report: Some(report),
                exit_code: Some(255),
                runtime: Duration::from_secs(1800),
                window_shown: true,
                macos: true,
                ..CrashInput::default()
            })
        };
        let tick = report(
            "Exception in server tick loop",
            "java.lang.NullPointerException: Cannot invoke \"net.minecraft.world.entity.Entity.getId()\" because \"entity\" is null\n\tat net.minecraft.server.level.ServerLevel.tickNonPassenger(ServerLevel.java:800)\n\tat net.minecraft.server.MinecraftServer.tickServer(MinecraftServer.java:900)",
        );
        let d = mac(&tick);
        assert_eq!(d.kind, CrashKind::Unknown);
        assert_eq!(d.trace.phase, Some("Exception in server tick loop"));
        assert_eq!(d.advice, None);
        let overflow = report(
            "Unexpected error",
            "java.lang.StackOverflowError\n\tat java.base/java.util.HashMap.hash(HashMap.java:338)\n\tat net.minecraft.client.gui.Font.width(Font.java:90)",
        );
        assert_eq!(mac(&overflow).kind, CrashKind::Unknown);
    }

    #[test]
    fn a_native_crash_says_which_java_code_called_it() {
        let frames = "j  org.lwjgl.opengl.GL11C.nglDrawElements(IIIJ)V+0\nJ 41234 c2 net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer.drawChunkLayer(Lnet/minecraft/client/renderer/RenderType;)V (812 bytes) @ 0x00000201f3a6cd20 [0x00000201f3a6c000+0x0000000000000d20]\nJ 41235 c1 net.minecraft.client.renderer.LevelRenderer.renderLevel(Lnet/minecraft/client/DeltaTracker;)V java.base@25.0.1 (95 bytes) @ 0x00000201f3a6cd20 [0x00000201f3a6c000+0x0000000000000d20]\nj  net.minecraft.client.Minecraft.runTick(Z)V+120\nv  ~StubRoutines::call_stub 0x000001b8d0638980";
        let log = hs_err_in("C  [atio6axx.dll+0x1b8a0f]", RENDER, frames);
        let d = shown(PLAYING, Some(&log), Some(1));
        assert_eq!(d.trace.sig, "native/gpu-amd");
        assert_eq!(
            d.trace.at.as_deref(),
            Some("from GL11C::nglDrawElements in LevelRenderer::renderLevel by sodium")
        );
        // A mod nobody knows stays unnamed, and so does its class.
        let secret = frames.replace(
            "net.caffeinemc.mods.sodium.client.render.SodiumWorldRenderer",
            "com.korates.secret.Renderer",
        );
        let d = shown(
            PLAYING,
            Some(&hs_err_in("C  [atio6axx.dll+0x1b8a0f]", RENDER, &secret)),
            Some(1),
        );
        let at = d.trace.at.unwrap();
        assert_eq!(
            at,
            "from GL11C::nglDrawElements in LevelRenderer::renderLevel by mod"
        );
        assert!(!at.contains("korates") && !at.contains("KorAtesi"));
        // A driver's own thread ran no Java.
        let log = hs_err_in(
            "C  [atio6axx.dll+0x1b8a0f]",
            "Current thread is native thread",
            "",
        );
        assert_eq!(shown(PLAYING, Some(&log), Some(1)).trace.at, None);
        // The short header the JVM prints has no frames.
        assert_eq!(
            shown(
                PLAYING,
                Some(&hs_err("C  [atio6axx.dll+0x1b8a0f]")),
                Some(1)
            )
            .trace
            .at,
            None
        );
    }

    #[test]
    fn games_ended_from_outside_did_not_fail() {
        use super::super::is_failure;
        let long = Duration::from_secs(1800);
        for code in [
            SESSION_END_EXIT,
            0xC000_013A_u32.cast_signed(),
            0xC000_026B_u32.cast_signed(),
            143,
            130,
            129,
        ] {
            assert!(!is_failure(Some(code), long, false), "{code}");
            // A crash report it left says it failed first.
            assert!(is_failure(Some(code), long, true), "{code}");
        }
        // macOS' "Force Quit"; on Linux the out-of-memory killer's.
        assert_eq!(
            is_failure(Some(137), long, false),
            !cfg!(target_os = "macos")
        );
        for code in [NOT_RESPONDING_EXIT, -1_073_741_819, 1, -1, 134] {
            assert!(is_failure(Some(code), long, false), "{code}");
        }
        assert!(is_failure(None, long, false));
    }

    #[cfg(unix)]
    #[test]
    fn a_signal_reads_as_a_shells_exit_code() {
        use std::os::unix::process::ExitStatusExt;
        let killed = std::process::ExitStatus::from_raw(9);
        assert_eq!(super::super::exit_code(&killed), Some(137));
        let exited = std::process::ExitStatus::from_raw(3 << 8);
        assert_eq!(super::super::exit_code(&exited), Some(3));
    }

    #[test]
    fn more_exit_codes_are_named() {
        for (code, sig) in [
            (0xC000_0094_u32.cast_signed(), "exit/divide-by-zero"),
            (0xC000_026B_u32.cast_signed(), "exit/logoff"),
            (0xC000_0417_u32.cast_signed(), "exit/invalid-parameter"),
            (0xC000_0194_u32.cast_signed(), "exit/deadlock"),
            (0xC000_0428_u32.cast_signed(), "exit/bad-signature"),
            (0xC000_1234_u32.cast_signed(), "exit/0xc0001234"),
            (3, "exit/3"),
            (6, "exit/6"),
            (300, "exit/other"),
            (-2, "exit/other"),
        ] {
            assert_eq!(shown(PLAYING, None, Some(code)).trace.sig, sig, "{code}");
        }
    }

    #[test]
    fn a_freeze_on_a_computer_short_of_memory_says_so() {
        let hung = |total: Option<u64>, max: u32| {
            analyze_crash(&CrashInput {
                output: PLAYING,
                exit_code: Some(NOT_RESPONDING_EXIT),
                runtime: Duration::from_secs(900),
                max_memory_mb: Some(max),
                window_shown: true,
                system_memory_mb: total,
                ..CrashInput::default()
            })
        };
        // A "4 GB" computer: whatever the heap, memory is short; a heap above half of it goes.
        let d = hung(Some(3990), 3072);
        assert_eq!(d.kind, CrashKind::NotResponding);
        assert_eq!(d.advice, Some(CrashAdvice::FreezeMemory));
        assert!(
            d.suggested_actions
                .contains(&SuggestedAction::LowerMaxMemory {
                    suggested_mb: Some(2048)
                })
        );
        let d = hung(Some(3990), 2048);
        assert_eq!(d.advice, Some(CrashAdvice::FreezeMemory));
        assert!(
            !d.suggested_actions
                .iter()
                .any(|a| matches!(a, SuggestedAction::LowerMaxMemory { .. }))
        );
        // A large computer with a heap it can spare: the kind's own advice.
        let d = hung(Some(16_000), 6144);
        assert_eq!(d.advice, None);
        assert_eq!(d.trace.at.as_deref(), Some("unwatched in world"));
        // ... unless the heap is more than it can spare.
        assert_eq!(
            hung(Some(8000), 6144).advice,
            Some(CrashAdvice::FreezeMemory)
        );
        assert_eq!(hung(None, 6144).advice, None);
    }

    #[test]
    fn a_freeze_the_whole_game_stood_through_is_the_computers() {
        let freeze = Freeze {
            pid: 1,
            time_ms: 1,
            blocked_ms: 12_000,
            in_world: true,
            heap_used_mb: 1800,
            heap_max_mb: 4096,
            gc_ms: 40,
            held_ms: 9_000,
            recovered: false,
            sample_ms: 10_000,
            state: "RUNNABLE".into(),
            stack: "\tat knot//net.minecraft.client.renderer.LevelRenderer.renderLevel(LevelRenderer.java:9)\n\tat knot//net.minecraft.client.Minecraft.runTick(Minecraft.java:1226)".into(),
            owner: String::new(),
        };
        let d = analyze_crash(&CrashInput {
            output: PLAYING,
            exit_code: Some(NOT_RESPONDING_EXIT),
            window_shown: true,
            system_memory_mb: Some(16_000),
            max_memory_mb: Some(4096),
            freeze: Some(&freeze),
            ..CrashInput::default()
        });
        assert_eq!(d.kind, CrashKind::NotResponding);
        assert_eq!(
            d.trace.at.as_deref(),
            Some("stalled in LevelRenderer::renderLevel")
        );
        assert_eq!(d.advice, Some(CrashAdvice::FreezeMemory));
    }

    #[test]
    fn the_sound_crashing_the_game_says_so() {
        for frame in [
            "C  [OpenAL.dll+0x9a1c]",
            "C  [AudioSes.dll+0x9a1c]",
            "C  [CoreAudio+0x9a1c]",
        ] {
            let d = shown(PLAYING, Some(&hs_err(frame)), Some(1));
            assert_eq!(d.kind, CrashKind::Unknown, "{frame}");
            assert_eq!(d.advice, Some(CrashAdvice::Sound), "{frame}");
        }
    }
}
