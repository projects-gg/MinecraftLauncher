//! Projects Launcher application shell: window, plugins and the typed command bridge.

mod ahead;
mod aot;
mod capes;
mod commands;
mod error;
mod fastpack;
mod host;
mod ias;
mod identity;
mod main_window;
mod native_dialog;
mod notify;
mod overlay;
mod prepare;
mod reset;
mod session_warm;
mod shell;
mod shot_copy;
#[cfg(target_os = "macos")]
mod single_instance_macos;
mod state;
mod telemetry;
mod voice;
#[cfg(windows)]
mod webview_repair;
mod webview_rest;

use tauri::Manager;

/// Tauri's runtime as it would make it, with 8 MiB of stack a thread instead of tokio's 2 MiB:
/// command futures are large in a release build, like the handler on the main thread (build.rs).
/// The stack is reserved address space; pages are committed as they are touched. Set before
/// anything uses `tauri::async_runtime`.
fn async_runtime() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_stack_size(8 << 20)
        .build()
        .unwrap_or_else(|error| start_failed("runtime", &error.to_string()));
    tauri::async_runtime::set(runtime.handle().clone());
    // Tauri keeps only the handle: the runtime lives as long as the process.
    std::mem::forget(runtime);
}

pub fn run() {
    // Usage data's startup time counts from here (TELEMETRY; nothing is counted while it is off).
    telemetry::process_started();
    async_runtime();
    // Debug builds run under an identity of their own (identifier, keychain service, data
    // folder): they never forward to, read from or write over an installed launcher.
    identity::check();
    // "Launcher'ı sıfırla" asked for at the last run: it runs before anything opens the data
    // folder, the keychain or the page, and before the log opens (the logs go too).
    let reset_done = reset::run_pending();
    init_logging();
    if let Some(done) = &reset_done {
        reset::log(done);
        commands::updates::show_after_reset();
    }
    // Windows: windows and notifications under the identity's AppUserModelID, the one the
    // installer's shortcuts carry, before any window exists (notify).
    notify::adopt_app_id();

    let specta = specta_builder();
    #[cfg(debug_assertions)]
    export_bindings(&specta);

    // Until the UI names the language, the backend speaks the player's last pick (kept by
    // `app_set_language`), else the automatic one: Turkish in Turkey or on a Turkish system,
    // English otherwise (pl_lang). AFK accounts that start automatically connect before the page
    // has run, so they need it now.
    let signals = pl_lang::Signals::system();
    let pick = pl_lang::read_pick(&state::default_root().join(pl_lang::PICK_FILE));
    pl_lang::resolve(pick, &signals).set_current();

    // WebView2 is there before Tauri looks for it (once, when the app is built), or the player has
    // it installed now; else the launcher ends (webview_repair, WIN-SHELL).
    #[cfg(windows)]
    if !webview_repair::preflight() {
        return;
    }

    let mut builder = tauri::Builder::default();

    #[cfg(desktop)]
    {
        use tauri_plugin_window_state::StateFlags;
        // Single instance must be the first plugin so a second launch only focuses us.
        builder = builder
            .plugin(single_instance())
            .plugin(
                tauri_plugin_window_state::Builder::new()
                    .with_state_flags(
                        StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED,
                    )
                    .with_filename(shell::window_state_file())
                    // The voice window is never shown: nothing of it to keep.
                    .with_denylist(&[pl_voice::VOICE_WINDOW])
                    .build(),
            )
            .plugin(tauri_plugin_updater::Builder::new().build())
            .plugin(shell::autostart_plugin())
            // The close button, Alt+F4 and the taskbar's "Close window" never close the main
            // window itself: the shell quits, goes to the tray, or goes to the tray and quits once
            // the player's jobs are done (shell::close_requested).
            .on_window_event(|window, event| {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event
                    && window.label() == "main"
                {
                    api.prevent_close();
                    shell::close_requested(window.app_handle());
                }
                // SHARE-LIVE: a main window back in front may have a new taskbar button (from the
                // tray, after Explorer restarted): the live mark again while the player is live.
                if let tauri::WindowEvent::Focused(true) = event
                    && window.label() == "main"
                {
                    voice::live::refresh(window.app_handle());
                }
                // The hidden voice window went without the launcher closing it: as a crash
                // (VOICE: a call opens it again).
                if let tauri::WindowEvent::Destroyed = event
                    && window.label() == pl_voice::VOICE_WINDOW
                {
                    voice::window_destroyed(window.app_handle());
                }
                // SHARE: the "Yayın" window closed: watching moves back to the main window.
                if let tauri::WindowEvent::Destroyed = event
                    && window.label() == pl_voice::share::SHARE_WINDOW
                {
                    voice::share::popout_destroyed(window.app_handle());
                }
            });
    }
    // ...and the page clears its own storage on its first load.
    if let Some(done) = &reset_done {
        builder = builder.plugin(reset::page_storage(done.id));
    }

    // Every command passes one check first (VOICE-0's L1 decision, `pl_voice::guard`): the hidden
    // voice window may call only its own two, and no other window may call those.
    let handler = specta.invoke_handler();
    let app = builder
        .plugin(language_plugin(&signals))
        .plugin(tauri_plugin_deep_link::init())
        // Without the plugin's click script: the page opens its links itself (`lib/links.ts`:
        // https:// pages in the browser, projects:// ones inside). The script gave a Ctrl- or
        // Shift-click on one of the launcher's own links (http://tauri.localhost/...) to the opener,
        // whose https-only scope refused it: nothing opened, and the page reported an error.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .invoke_handler(move |invoke| {
            let window = invoke.message.webview_ref().label().to_owned();
            if !pl_voice::guard::allowed(&window, invoke.message.command()) {
                tracing::warn!(
                    window,
                    command = invoke.message.command(),
                    "a window called a command it may not"
                );
                invoke.resolver.reject("not allowed");
                return true;
            }
            // Usage data counts the feature commands (TELEMETRY, `pl_telemetry::feature`).
            telemetry::command(invoke.message.command());
            handler(invoke)
        })
        .setup(move |app| {
            // A second copy on macOS hands over to the running launcher now that AppKit has
            // finished launching it, without touching the data folder (single_instance_macos).
            #[cfg(target_os = "macos")]
            if single_instance_macos::is_secondary() {
                single_instance_macos::hand_over(app.handle());
                return Ok(());
            }
            // First, as Tauri would make it: the page loads while the rest is set up. Windows made
            // it before the event loop ran (`run` below).
            #[cfg(not(windows))]
            if let Err(error) = main_window::create(app) {
                start_failed("window", &error.to_string());
            }
            specta.mount_events(app);
            let version = app.package_info().version.to_string();
            let state = state::AppState::init(app.handle(), &version)
                .unwrap_or_else(|error| start_failed("state", &format!("{error:#}")));
            // Usage data's recorder, before the content (and its flag) is applied (TELEMETRY).
            telemetry::open(app.handle(), &state.root);
            main_window::report();
            #[cfg(windows)]
            webview_repair::report();
            // Cached news art and instance files are shown through the asset protocol.
            if let Err(error) = app
                .asset_protocol_scope()
                .allow_directory(state.root.join("cache"), true)
            {
                tracing::warn!(%error, "cached pictures cannot be shown");
            }
            app.manage(state);
            // A game the last start left running when it quit ("Kapansın") is followed again, or
            // its session counted, before anything else could touch its files.
            commands::launch::adopt_detached(app.handle());
            // A data folder move finishes once this start succeeded: the old folder goes.
            commands::data::finish_pending_move(app.handle());
            shell::setup_deep_links(app);
            // The page's choice for the close button (Settings → Genel).
            shell::setup_close(app);
            // Without the tray icon the launcher still runs: a second start brings the window back.
            #[cfg(desktop)]
            if let Err(error) = shell::setup_tray(app) {
                tracing::warn!(%error, "no tray icon");
            }
            // First start: a window size that suits the screen; later starts: the player's own
            // size, set exactly (shell::fit_main_window).
            #[cfg(desktop)]
            shell::fit_main_window(app);
            // While the window is out of sight the page rests: hidden for WebView2, little
            // memory, suspended when it has nothing to do (webview_rest).
            webview_rest::install(app);
            // The main page never gets the microphone or the camera; only the hidden voice
            // window asks, for the launcher's own page (VOICE).
            voice::guard_main(app);
            // Windows shows the launcher's notifications with its name and picture (notify).
            notify::register(app.handle());
            // After an update restart, the AFK accounts it stopped come back (commands::updates).
            let resumed_afk = commands::updates::take_restart_note(app.handle());
            start_auto_afk(app.handle().clone(), resumed_afk);
            // A version switch a crash interrupted is finished before anything uses the folders.
            commands::versions::recover_unfinished_switches(app.handle().clone());
            // A crash search start's folder a launcher left behind goes (CRASH-HEAL).
            commands::crash_heal::remove_left_folders(app.handle());
            // Trash limits and leftovers: shortly after start, then daily (pl_data::housekeeping).
            commands::cleanup::start_housekeeping(app.handle());
            // The launcher's Java runtimes: newer builds staged and swapped in while no game runs.
            commands::java::start_java_updates(app.handle());
            // The chosen instance's files, downloaded gently while the launcher is idle (prepare).
            prepare::start(app.handle());
            // OYNA's own first steps, done at the moments before it (ahead).
            app.manage(ahead::Ahead::default());
            // The selected account's Microsoft session, refreshed now when it expires within
            // hours, so OYNA does not wait for Microsoft (LIGHT, session_warm).
            session_warm::warm(app.handle(), "start");
            // Java AOT caches whose recordings wait from an earlier run get made (AOT-CACHE).
            aot::start(app.handle());
            // VOICE-0's probe of the voice window (debug builds asked for it); voice chat itself
            // opens its window only for a call (`voice`).
            voice::install(app);
            // Started at login: stay in the tray until the user opens the launcher (not after an
            // update the player installed from the open window).
            if !commands::updates::start_hidden() {
                reveal_window_fallback(app.handle().clone());
            }
            Ok(())
        })
        .build(identity::context())
        .unwrap_or_else(|error| start_failed("build", &error.to_string()));
    #[cfg(windows)]
    {
        guard_session_end(app.handle());
        // The main window before the event loop runs: its tries and dialogs never run inside one
        // of tao's events (main_window). It comes back only with the window.
        if let Err(error) = main_window::create(&app) {
            start_failed("window", &error.to_string());
        }
    }
    app.run(|_app, event| {
        // A voice stay in progress ends and usage data's waiting counts are written.
        if matches!(event, tauri::RunEvent::Exit) {
            telemetry::flush();
        }
        #[cfg(target_os = "macos")]
        single_instance_macos::on_run_event(_app, &event, shell::focus_main_window);
    });
}

/// A step the launcher cannot start without failed (WIN-SHELL): the player is told in a native
/// dialog instead of the process ending without a word (a panic), the reason goes to usage data
/// with the next start, and the launcher ends.
fn start_failed(step: &str, error: &str) -> ! {
    tracing::error!(step, error, "the launcher could not start");
    telemetry::start_failed(step, error);
    native_dialog::ask(&native_dialog::pages::start_failed(error));
    std::process::exit(1);
}

/// Windows ending the session (shut down, restart, sign out) or Restart Manager closing the
/// launcher: the launcher's own last steps, then the end, before tao gets the message. tao's own
/// way panics when the message comes during one of its events (`pl_desktop::session_end`), and
/// its last event (`RunEvent::Exit`) would bring the same steps.
#[cfg(windows)]
fn guard_session_end(app: &tauri::AppHandle) {
    use pl_desktop::session_end::{TAO_THREAD_TARGET, guard};

    let app = app.clone();
    let guarded = guard(
        TAO_THREAD_TARGET,
        std::sync::Arc::new(move || {
            tracing::info!("the session ends");
            // The window's size and place, as the window-state plugin keeps them at exit.
            let saved = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                commands::updates::save_window_state(&app);
            }));
            if saved.is_err() {
                tracing::warn!("window state not saved at the end of the session");
            }
            telemetry::flush();
            std::process::exit(0);
        }),
    );
    if guarded == 0 {
        tracing::warn!("the end of the session goes to tao unguarded");
    }
}

/// A second launch only focuses us; `projects://` links it carried reach the deep-link handler
/// through the plugin's deep-link feature.
#[cfg(all(desktop, not(target_os = "macos")))]
fn single_instance() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri_plugin_single_instance::init(|app, _args, _cwd| {
        shell::focus_main_window(app);
    })
}

/// On macOS a second copy hands over only after its launch finished (single_instance_macos);
/// links arrive there as Apple events, not as arguments.
#[cfg(target_os = "macos")]
fn single_instance() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    single_instance_macos::init(shell::focus_main_window)
}

/// Hands the page the computer's language signals before its first script runs
/// (`window.__PL_SYSTEM__`, read by `lib/i18n.ts`), so it resolves the language exactly like the
/// backend and its first paint is already in it. The OS display language matters here: WebView2's
/// own language can differ from it.
fn language_plugin(signals: &pl_lang::Signals) -> tauri::plugin::TauriPlugin<tauri::Wry> {
    let json = serde_json::to_string(signals).unwrap_or_else(|_| "{}".to_owned());
    tauri::plugin::Builder::new("pl-language")
        .js_init_script(format!("window.__PL_SYSTEM__ = {json};"))
        .build()
}

fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        // Byte counts, timestamps and play time are u64 but stay far below 2^53.
        .dangerously_cast_bigints_to_number()
        // Emitted as plain Tauri events ("afk-event"), so export the payload type explicitly.
        .typ::<pl_afk::AfkEvent>()
        // Emitted as the plain "deep-link" event (tray actions and projects:// links).
        .typ::<shell::DeepLink>()
        // Emitted as the plain "game-log" event (live log of the running game).
        .typ::<commands::launch::GameLogEvent>()
        // Emitted as the plain "adopted-game-exited" event (a game an earlier start left running).
        .typ::<commands::launch::AdoptedGameExit>()
        // Emitted as the plain "java-progress" event (a Java runtime update downloading).
        .typ::<commands::java::JavaProgressEvent>()
        // Emitted as the plain "prepare-status" event (background preparation).
        .typ::<prepare::PrepareStatusView>()
        // Emitted as the plain "social-view" / "social-notice" events (friends feature).
        .typ::<pl_social::SocialView>()
        .typ::<pl_social::SocialNotice>()
        .typ::<pl_social::ChatChangeView>()
        // "social-chat-typing" (someone writes in a conversation, CHAT2).
        .typ::<pl_social::ChatTypingView>()
        // "social-tag-off" (the crew's leader hid the crew whose tag the player wore, TEAM6).
        .typ::<pl_social::TagOffView>()
        // "projects-skin-changed" (SKIN1: a job closed, a link made elsewhere, read again).
        .typ::<pl_social::ProjectsSkinChange>()
        // Emitted as the plain "overlay-status" event (the in-game overlay's mod connected).
        .typ::<pl_overlay::OverlayStatus>()
        // "overlay-people" (a favourite or an online notice changed from the game, OVL-UX2).
        .typ::<pl_overlay::PeopleChange>()
        // Emitted as the plain "cloud-afk-live" event (a watched 7/24 Bulut console).
        .typ::<pl_cloud_afk::CloudLiveEvent>()
        // "host-changed" / "host-notice" (world sharing, HOST1).
        .typ::<pl_worlds::HostView>()
        .typ::<pl_worlds::HostNotice>()
        // "voice-state", "voice-notice", "voice-speaking", "voice-level" (voice chat, VOICE).
        .typ::<pl_voice::view::VoiceState>()
        .typ::<pl_voice::view::VoiceNotice>()
        .typ::<pl_voice::view::VoiceSpeaking>()
        .typ::<pl_voice::view::VoiceLevel>()
        // "voice-levels": the live meters (VOICE-CALL).
        .typ::<pl_voice::view::VoiceLevels>()
        // "share-notice": screen sharing's toasts (SHARE).
        .typ::<pl_voice::share::ShareNotice>()
        // SQOL: "share-stats", "share-preview", "share-audio" (the "Yayın" window), "voice-chat".
        .typ::<pl_voice::share::ShareStatsView>()
        .typ::<pl_voice::share::SharePreviewView>()
        .typ::<pl_voice::share::PopoutAudio>()
        .typ::<pl_voice::rchat::VoiceChatEvent>()
        .commands(tauri_specta::collect_commands![
            commands::app::app_info,
            commands::app::app_set_language,
            commands::app::app_tray_in_game,
            commands::accounts::accounts_list,
            commands::accounts::account_add_offline,
            // SRV-ACC "Hepsini Ekle" and its "Geri Al"
            commands::accounts::accounts_add_offline_many,
            commands::accounts::accounts_remove_added,
            commands::accounts::account_login_microsoft,
            commands::accounts::account_cancel_login,
            commands::accounts::account_set_active,
            commands::accounts::account_remove,
            commands::accounts::account_undo_remove,
            commands::accounts::account_forget_removed,
            commands::accounts::account_rename,
            commands::accounts::account_set_pinned,
            commands::accounts::accounts_reorder_pinned,
            commands::accounts::account_set_avatar,
            commands::accounts::account_check_session,
            commands::accounts::accounts_ensure_heads,
            commands::accounts::account_import_legacy,
            commands::content::content_home,
            commands::content::content_status,
            commands::content::content_recheck,
            commands::discord::discord_update,
            commands::discord::discord_set_enabled,
            commands::instances::instances_list,
            commands::instances::instance_create,
            commands::instances::instance_delete,
            commands::instances::instance_restore,
            commands::instances::instance_duplicate,
            commands::instances::instance_open_folder,
            commands::instances::instance_detail,
            commands::instances::instance_update_settings,
            commands::instances::instance_graphics,
            commands::instances::instance_set_graphics,
            commands::instances::instance_switch_graphics,
            commands::instances::instance_undo_graphics,
            commands::instances::instance_shader,
            commands::instances::instance_set_shader,
            commands::instances::mod_set_enabled,
            commands::instances::instance_servers_edit,
            commands::subservers::instance_sub_servers,
            commands::subservers::sub_servers_tester,
            commands::instances::minecraft_versions,
            commands::instances::loader_versions,
            commands::custom_versions::custom_versions,
            commands::custom_versions::custom_versions_open_folder,
            commands::launch::launch_instance,
            commands::launch::launch_cancel,
            commands::launch::game_kill,
            commands::launch::game_close,
            commands::launch::game_running,
            commands::launch::game_adopted,
            commands::launch::game_memory_fits,
            commands::launch::game_world_open,
            commands::launch::game_copy_screenshots,
            prepare::prepare_configure,
            prepare::prepare_status,
            ahead::launch_ahead,
            // the in-game overlay (Settings → Genel "Oyun içi katman")
            overlay::overlay_configure,
            overlay::overlay_state,
            overlay::overlay_connect_in_game,
            // Settings → Genel "Hızlı kaynak paketi yükleme" (FASTPACK; shown only while the signed
            // config's features.fastPacks is on)
            fastpack::fast_packs_configure,
            fastpack::fast_packs_remember,
            fastpack::fast_packs_state,
            // Settings → Genel "Hesapları Oyun İçi Hesap Değiştiriciye Ekle" (SRV-ACC; shown
            // only while the signed config's features.iasSync is on)
            ias::ias_sync_configure,
            // Settings → Veri "Kullanım verisi gönder" (TELEMETRY; shown only while the signed
            // config's features.telemetry is on), the start's time and the page's errors
            telemetry::telemetry_state,
            telemetry::telemetry_configure,
            telemetry::telemetry_page_ready,
            telemetry::telemetry_page_error,
            // world sharing (HOST1; shown only while the signed config and the service offer it)
            commands::host::host_state,
            commands::host::host_place,
            commands::host::host_open,
            commands::host::host_cancel_open,
            commands::host::host_invite,
            commands::host::host_remove,
            commands::host::host_stop,
            commands::host::host_dismiss_failure,
            commands::host::host_meet_on_projects,
            commands::host::host_join,
            commands::host::host_answer,
            commands::host::host_cancel_join,
            commands::host::host_dismiss_invite,
            commands::host::host_connect_in_game,
            // voice chat (VOICE; shown only while the signed config and the service offer it)
            commands::voice::voice_state,
            commands::voice::voice_call,
            commands::voice::voice_accept,
            commands::voice::voice_decline,
            commands::voice::voice_dismiss_missed,
            commands::voice::voice_join_crew,
            commands::voice::voice_new_crew_room,
            commands::voice::voice_crew_change,
            commands::voice::voice_leave,
            commands::voice::voice_retry,
            commands::voice::voice_set_mute,
            commands::voice::voice_set_deaf,
            commands::voice::voice_set_volume,
            commands::voice::voice_set_muted_for_me,
            commands::voice::voice_invite,
            commands::voice::voice_cancel_invite,
            commands::voice::voice_moderate,
            commands::voice::voice_settings,
            commands::voice::voice_save_settings,
            commands::voice::voice_check_key,
            commands::voice::voice_discord_offer,
            commands::voice::voice_discord_answer,
            commands::voice::voice_setup,
            commands::voice::voice_self_test,
            commands::voice::voice_open_mic_settings,
            commands::voice::voice_backup,
            commands::voice::voice_restore,
            commands::voice::voice_levels,
            commands::voice::voice_ignored,
            // SQOL: typing in the launcher; the voice room's own chat
            commands::voice::voice_typing,
            commands::voice::voice_chat_send,
            commands::voice::voice_chat_delete,
            commands::voice::voice_chat_report,
            commands::voice::voice_chat_log,
            // the hidden voice window's page only (`pl_voice::guard`)
            commands::voice::voice_page_attach,
            commands::voice::voice_page_report,
            // SHARE: screen sharing (the "Yayın" window may call only these and `voice_state`).
            commands::share::share_sources,
            commands::share::share_start,
            commands::share::share_stop,
            commands::share::share_watch,
            commands::share::share_unwatch,
            commands::share::share_watch_layer,
            commands::share::share_watch_attach,
            commands::share::share_watch_report,
            commands::share::share_watch_visible,
            commands::share::share_watch_still,
            commands::share::share_popout,
            commands::share::share_popout_on_top,
            commands::share::share_fullscreen,
            commands::share::share_stream_volume,
            commands::share::share_unshare,
            commands::share::share_set_sharers,
            commands::share::share_thumb,
            // SQOL: a live share changes; the "Yayın" window's sound and watching choices
            commands::share::share_switch,
            commands::share::share_update,
            commands::share::share_hold,
            commands::share::share_preview,
            commands::share::share_popout_audio,
            commands::share::share_view_prefs,
            commands::server::server_status,
            commands::troubleshoot::troubleshoot_run,
            commands::troubleshoot::troubleshoot_crash,
            commands::troubleshoot::troubleshoot_open_clock,
            commands::afk::afk_overview,
            commands::afk::afk_add,
            commands::afk::afk_remove,
            commands::afk::afk_connect,
            commands::afk::afk_disconnect,
            commands::afk::afk_connect_all,
            commands::afk::afk_stop_all,
            commands::afk::afk_send,
            commands::afk::afk_console,
            commands::afk::afk_dialog,
            commands::afk::afk_dialog_menus,
            commands::afk::afk_dialog_press,
            commands::afk::afk_any_active,
            commands::afk::afk_reconnect,
            commands::afk::afk_settings,
            commands::afk::afk_save_settings,
            commands::afk::afk_check_pattern,
            commands::afk::afk_global_settings,
            commands::afk::afk_set_show_script_commands,
            commands::afk::afk_open_folder,
            // 7/24 Bulut (cloud AFK accounts; shown only while the service answers)
            commands::cloud_afk::cloud_afk_overview,
            commands::cloud_afk::cloud_afk_start,
            commands::cloud_afk::cloud_afk_stop,
            commands::cloud_afk::cloud_afk_restart,
            commands::cloud_afk::cloud_afk_send,
            commands::cloud_afk::cloud_afk_dialog,
            commands::cloud_afk::cloud_afk_logs,
            commands::cloud_afk::cloud_afk_watch,
            commands::cloud_afk::cloud_afk_unwatch,
            commands::cloud_afk::cloud_afk_edit,
            commands::cloud_afk::cloud_afk_save,
            commands::cloud_afk::cloud_afk_reveal,
            commands::cloud_afk::cloud_afk_report_refusal,
            commands::cloud_afk::cloud_afk_suggest_pattern,
            commands::cloud_afk::cloud_afk_suggest_pattern_here,
            commands::cloud_afk::cloud_afk_move_plan,
            commands::cloud_afk::cloud_afk_move,
            commands::cloud_afk::cloud_afk_connect_here,
            commands::cloud_afk::cloud_afk_open,
            commands::cloud_afk_feat::cloud_afk_inventory_watch,
            commands::cloud_afk_feat::cloud_afk_inventory_unwatch,
            commands::cloud_afk_feat::cloud_afk_inv_op,
            commands::cloud_afk_feat::cloud_afk_movement_watch,
            commands::cloud_afk_feat::cloud_afk_movement_unwatch,
            commands::cloud_afk_feat::cloud_afk_movement_op,
            commands::cloud_afk_feat::cloud_afk_auto_watch,
            commands::cloud_afk_feat::cloud_afk_auto_unwatch,
            commands::cloud_afk_feat::cloud_afk_auto_op,
            commands::cloud_afk_feat::cloud_afk_set_inventory,
            commands::cloud_afk_feat::cloud_afk_try_reply,
            commands::cloud_afk_feat::cloud_afk_console_download,
            commands::cloud_afk_feat::cloud_afk_show_download,
            commands::cloud_afk_feat::cloud_afk_copy_source,
            commands::cloud_afk_feat::cloud_afk_copy_settings,
            commands::cloud_afk_plus::cloud_afk_plus_panel,
            commands::cloud_afk_plus::cloud_afk_plus_settings,
            commands::cloud_afk_plus::cloud_afk_plus_item_data,
            commands::cloud_afk_plus::cloud_afk_plus_save,
            commands::cloud_afk_plus::cloud_afk_plus_restore,
            commands::cloud_afk_plus::cloud_afk_plus_control,
            commands::cloud_afk_plus::cloud_afk_plus_check,
            commands::cloud_afk_plus::cloud_afk_plus_order_create,
            commands::cloud_afk_plus::cloud_afk_plus_order_patch,
            commands::cloud_afk_plus::cloud_afk_plus_order_delete,
            commands::cloud_afk_plus::cloud_afk_plus_pick,
            commands::cloud_afk_plus::cloud_afk_plus_audit,
            commands::cloud_afk_plus::cloud_afk_plus_audit_kept,
            commands::cloud_afk_plus::cloud_afk_plus_audit_keep,
            commands::cloud_afk_plus::cloud_afk_plus_audit_prune,
            commands::cloud_afk_plus::cloud_afk_plus_receipts,
            commands::cloud_afk_plus::cloud_afk_plus_approvals,
            commands::cloud_afk_plus::cloud_afk_plus_answer,
            commands::cloud_afk_plus::cloud_afk_plus_quota,
            commands::cloud_afk_plus::cloud_afk_plus_inbox,
            commands::cloud_afk_plus::cloud_afk_plus_thread,
            commands::cloud_afk_plus::cloud_afk_plus_reply,
            commands::cloud_afk_plus::cloud_afk_plus_read,
            commands::cloud_afk_plus::cloud_afk_plus_hand_back,
            commands::cloud_afk_plus::cloud_afk_plus_history,
            commands::cloud_afk_plus::cloud_afk_plus_summary,
            commands::cloud_afk_plus::cloud_afk_plus_report,
            commands::cloud_afk_plus::cloud_afk_plus_export,
            commands::cloud_afk_plus::cloud_afk_plus_show_export,
            commands::cloud_afk_plus::cloud_afk_notify_prefs,
            commands::cloud_afk_plus::cloud_afk_set_notify_prefs,
            commands::cloud_afk_plus::cloud_afk_notice_seen,
            commands::cloud_afk_plus::cloud_afk_plus_watch,
            commands::cloud_afk_plus::cloud_afk_plus_unwatch,
            commands::items::items_atlas,
            commands::items::items_overlay,
            commands::migrate::legacy_scan,
            commands::migrate::legacy_import,
            commands::import::import_scan,
            commands::import::import_measure,
            commands::import::import_start,
            commands::import::import_undo_settings,
            commands::updates::update_check,
            commands::updates::update_download,
            commands::updates::update_apply,
            commands::updates::app_restart,
            commands::updates::update_restart_info,
            commands::updates::update_beta_join,
            commands::updates::update_beta_keep,
            // official pack & desktop shell
            commands::official::official_status,
            commands::official::official_instance_ensure,
            commands::official::official_family,
            shell::deep_link_pending,
            shell::app_quit,
            shell::launcher_leave_for_game,
            shell::window_bring_forward,
            notify::desktop_notify,
            notify::desktop_notify_clear,
            // small conveniences: dropped files, "Devam et", desktop shortcuts
            commands::drop::files_classify,
            commands::drop::files_drop,
            commands::resume::resume_target,
            commands::shortcut::instance_shortcut_create,
            // mods & modpacks
            commands::modrinth::modrinth_search,
            commands::modrinth::modrinth_categories,
            commands::modrinth::modrinth_project,
            commands::modrinth::modrinth_versions,
            commands::modrinth::content_scan,
            commands::modrinth::content_install,
            commands::modrinth::content_update,
            commands::modrinth::content_remove,
            commands::modrinth::content_add_files,
            commands::modrinth::content_cancel,
            commands::modpack::modpack_preview,
            commands::modpack::modpack_import,
            commands::modpack::modpack_install,
            commands::modpack::modpack_export,
            commands::modpack_update::modpack_info,
            commands::modpack_update::modpack_update_check,
            commands::modpack_update::modpack_update_plan,
            commands::modpack_update::modpack_update_apply,
            commands::modpack_update::modrinth_project_briefs,
            commands::datapacks::datapacks_list,
            commands::datapacks::datapack_install,
            commands::datapacks::datapack_remove,
            // mod center and per-version sets
            commands::modcenter::mod_center,
            commands::modcenter::mod_center_preview,
            commands::modcenter::mod_center_apply,
            commands::modcenter::mod_center_mark_seen,
            commands::modsets::mod_sets_catalog,
            commands::modsets::mod_sets_instance,
            commands::modsets::mod_set_preview,
            commands::modsets::mod_set_apply,
            commands::modsets::mod_set_remove,
            commands::modsets::mod_set_mark_seen,
            commands::modsets::instance_create_from_set,
            commands::versions::instance_versions,
            commands::versions::instance_switch_preview,
            commands::versions::instance_switch_version,
            commands::versions::instance_restore_trashed_set,
            commands::versions::mods_migration_plan,
            commands::versions::mods_migration_check,
            commands::versions::mods_migrate,
            // mod health: pre-launch check, repairs, set reinstall
            commands::modhealth::mods_check,
            commands::modhealth::mods_repair,
            commands::modhealth::mods_reinstall_preview,
            commands::modhealth::mods_reinstall,
            commands::modhealth::instance_set_max_memory,
            commands::modhealth::instance_set_jvm_args,
            commands::modhealth::instance_crash_options_fix,
            commands::modhealth::instance_crash_options_undo,
            commands::modhealth::crash_driver_vendor,
            commands::modhealth::mods_fix_keys,
            commands::modhealth::mods_undo_keys,
            commands::modhealth::mods_undo_duplicates,
            commands::packedit::pack_item_versions,
            commands::packedit::pack_item_use_version,
            commands::rollback::mods_rollback,
            commands::rollback::mods_rollback_undo,
            commands::rollback::crash_open_file,
            commands::crash_heal::crash_search_start,
            commands::crash_heal::crash_search_state,
            commands::crash_heal::crash_search_end,
            commands::crash_heal::crash_check_files,
            // Java: Settings → Java, runtime updates (the pre-launch check is part of the launch)
            commands::java::java_overview,
            commands::java::java_runtime_update,
            commands::java::java_runtime_remove,
            commands::java::java_use_auto,
            commands::java::java_open_folder,
            commands::java::java_check,
            // skins
            commands::skins::skin_appearance,
            commands::skins::skin_texture,
            commands::skins::skin_file_preview,
            commands::skins::skin_upload,
            commands::skins::skin_set_variant,
            commands::skins::skin_set_cape,
            commands::skins::skin_reset,
            commands::skins::skin_history,
            commands::skins::skin_history_prepare,
            commands::skins::skin_history_wear,
            commands::skins::skin_history_set_favorite,
            commands::skins::skin_history_remove,
            commands::skins::skin_history_restore,
            // data folder (Settings → Veri)
            commands::data::data_overview,
            commands::data::data_open_folder,
            commands::data::data_support_bundle,
            commands::data::data_move_plan,
            commands::data::data_move_suggestion,
            commands::data::data_room_advice,
            commands::data::data_open_storage_settings,
            commands::data::data_move_start,
            commands::data::data_move_cancel,
            commands::data::data_reset,
            // cleanup (Settings → Veri → Temizlik)
            commands::cleanup::cleanup_status,
            commands::cleanup::cleanup_old_sets,
            commands::cleanup::cleanup_remove_sets,
            commands::cleanup::cleanup_restore_sets,
            commands::cleanup::cleanup_shared_files,
            commands::cleanup::cleanup_delete_shared,
            commands::cleanup::cleanup_leftovers,
            commands::cleanup::cleanup_clean_leftovers,
            commands::cleanup::cleanup_trash,
            commands::cleanup::cleanup_empty_trash,
            commands::cleanup::cleanup_delete_trashed_set,
            commands::cleanup::cleanup_summary,
            commands::cleanup::cleanup_auto,
            commands::cleanup::cleanup_set_auto,
            // instance page: logs, worlds, screenshots; library groups
            commands::library::game_logs,
            commands::library::game_log_read,
            commands::library::game_log_share,
            commands::library::game_log_reveal,
            commands::library::worlds_list,
            commands::library::world_backups,
            commands::library::world_backup,
            commands::library::world_restore,
            commands::library::world_delete,
            commands::library::world_backup_delete,
            commands::library::library_cancel,
            commands::library::trash_list,
            commands::library::trash_restore,
            commands::library::trash_delete,
            commands::library::screenshots_list,
            commands::library::screenshot_thumbnail,
            commands::library::screenshot_copy,
            commands::library::screenshot_open,
            commands::library::screenshot_delete,
            commands::library::instance_reveal_file,
            commands::library::instance_set_group,
            commands::library::instance_disk_usage,
            commands::library::instance_disk_usage_cancel,
            // friends (optional feature, off until the signed config turns it on)
            commands::social::social_state,
            commands::social::social_sign_in,
            commands::social::social_sign_in_cancel,
            // SOC-ID: the ways into the account and the profile name
            commands::social::social_refresh_providers,
            commands::social::social_link_identity,
            commands::social::social_unlink_identity,
            commands::social::social_identity_cancel,
            commands::social::social_merge_accounts,
            commands::social::social_merge_dismiss,
            commands::social::social_set_name,
            commands::social::social_sign_out,
            commands::social::social_refresh,
            commands::social::social_lookup,
            commands::social::social_send_request,
            commands::social::social_request_crewmate,
            commands::social::social_accept,
            commands::social::social_decline,
            commands::social::social_cancel_request,
            commands::social::social_remove_friend,
            commands::social::social_block,
            commands::social::social_unblock,
            commands::social::social_rotate_code,
            commands::social::social_set_status,
            commands::social::social_set_privacy,
            commands::social::social_set_avatar,
            commands::social::social_set_marks_hidden,
            commands::social::social_invite,
            commands::social::social_dismiss_invite,
            commands::social::social_open_in_discord,
            commands::social::social_sessions,
            // SRV-ACC "Sunucu Hesapların"
            commands::social::social_server_accounts,
            commands::social::social_revoke_session,
            commands::social::social_revoke_other_sessions,
            commands::social::social_delete_account,
            commands::social::social_backup_upload,
            commands::social::social_backup_download,
            commands::social::social_backup_delete,
            commands::social::social_groups_save,
            commands::social::social_team_create,
            commands::social::social_team_edit,
            commands::social::social_team_moderator,
            commands::social::social_team_notifications,
            commands::social::social_team_mute,
            commands::social::social_team_order,
            commands::social::social_team_call,
            commands::social::social_team_call_answer,
            commands::social::social_team_call_end,
            commands::social::social_team_disband,
            commands::social::social_team_leave,
            commands::social::social_team_rotate_code,
            commands::social::social_team_invite,
            commands::social::social_team_remove,
            commands::social::social_team_transfer,
            commands::social::social_team_lookup,
            commands::social::social_team_join,
            commands::social::social_team_accept,
            commands::social::social_team_decline,
            commands::social::social_team_lookup_link,
            commands::social::social_team_join_link,
            commands::social::social_team_request_withdraw,
            commands::social::social_team_request_answer,
            commands::social::social_team_link,
            commands::social::social_team_join_mode,
            commands::social::social_plan_make,
            commands::social::social_plan_answer,
            commands::social::social_plan_cancel,
            commands::social::social_plan_note,
            // SOC-NOTE.
            commands::social::social_status_note,
            commands::social::social_chat_pin,
            commands::social::social_chat_unpin,
            commands::social::social_together,
            commands::social::social_together_clear,
            commands::social::social_chat_page,
            commands::social::social_chat_send,
            commands::social::social_chat_retry,
            commands::social::social_chat_discard,
            commands::social::social_chat_edit,
            commands::social::social_chat_delete,
            commands::social::social_chat_read,
            commands::social::social_chat_clear,
            // SOC-NEXT: "Yayıncı modu" asks whether a streaming program runs
            commands::social::social_streaming_app,
            commands::social::social_chat_reply,
            commands::social::social_chat_sticker,
            commands::social::social_chat_react,
            commands::social::social_chat_typing,
            commands::social::social_chat_unfurl,
            commands::social::social_chat_link_card,
            commands::social::social_set_chat_privacy,
            commands::social::social_set_play_time_privacy,
            commands::social::social_set_badge,
            commands::social::social_team_hidden,
            commands::social::social_team_badge_requests,
            commands::social::social_team_slow,
            commands::social::social_request_from_badge,
            // CREW-DISCOVER: "Ekip bul" and the leader's "Keşif" block
            commands::social_discover::social_discover_list,
            commands::social_discover::social_discover_join,
            commands::social_discover::social_discover_status,
            commands::social_discover::social_discover_set,
            commands::social_discover::social_discover_off,
            // CREW-CAPE: the crew's cape and Premium Club
            commands::capes::crew_cape,
            commands::capes::crew_cape_designs,
            commands::capes::crew_cape_draw,
            commands::capes::crew_cape_choose,
            commands::capes::crew_cape_wear,
            commands::capes::crew_cape_read,
            commands::capes::crew_cape_send,
            commands::capes::crew_cape_drop,
            commands::capes::premium_club,
            commands::capes::premium_club_buy,
            commands::social::social_crew_greet,
            commands::social::social_report,
            commands::social::social_notices_seen,
            // SKIN1: Projects skins of username accounts and the game account link
            commands::projects_skin::projects_skin_overview,
            commands::projects_skin::projects_skin_state,
            commands::projects_skin::projects_skin_default,
            commands::projects_skin::projects_skin_pick_file,
            commands::projects_skin::projects_skin_lookup,
            commands::projects_skin::projects_skin_save,
            commands::projects_skin::projects_skin_cancel,
            commands::projects_skin::projects_link,
            commands::projects_skin::projects_unlink,
            commands::projects_skin::projects_link_check,
        ])
}

/// Writes the typed command/event bindings used by the React app. Runs automatically in debug
/// builds; `cargo run -p projects-launcher --features export-bindings --bin export-bindings` does
/// it without a window.
pub fn export_typescript_bindings(path: &std::path::Path) -> Result<(), String> {
    specta_builder()
        .export(specta_typescript::Typescript::default(), path)
        .map_err(|error| error.to_string())
}

pub fn default_bindings_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/bindings.ts")
}

#[cfg(debug_assertions)]
fn export_bindings(_builder: &tauri_specta::Builder<tauri::Wry>) {
    if let Err(error) = export_typescript_bindings(&default_bindings_path()) {
        tracing::error!(%error, "failed to export TypeScript bindings");
    }
}

/// Logs go to daily files in `<data root>/logs` (`launcher.<local date>.log`, the last 7 kept;
/// support bundles include them, see `pl_data::logfile`) and, in debug builds, to the terminal.
fn init_logging() {
    use tracing_subscriber::prelude::*;
    use tracing_subscriber::{EnvFilter, fmt};

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,projects_launcher_lib=debug,pl_=debug"));
    // The WebSocket library logs whole handshakes at trace level: the session's token and the
    // voice room's ticket would reach the log (and support bundles) under RUST_LOG=trace.
    let filter = ["tungstenite=info", "tokio_tungstenite=info"]
        .into_iter()
        .filter_map(|directive| directive.parse().ok())
        .fold(filter, EnvFilter::add_directive);
    // Written synchronously: the last lines before a crash are the ones support needs.
    let file = pl_data::logfile::DailyLog::new(state::default_root().join("logs"))
        .map_err(|error| eprintln!("launcher log file unavailable: {error}"))
        .ok()
        .map(|log| {
            fmt::layer()
                .with_ansi(false)
                .with_timer(LocalTime)
                .with_writer(std::sync::Mutex::new(log))
        });
    let stdout = cfg!(debug_assertions).then(fmt::layer);
    let _ = tracing_subscriber::registry()
        .with(filter)
        .with(file)
        .with(stdout)
        .try_init();

    // Panics reach the log file too (the default hook only prints to stderr), and usage data as a
    // scrubbed summary while it is on (TELEMETRY).
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!(panic = %info, "the launcher panicked");
        telemetry::panicked(info);
        default_hook(info);
    }));
}

/// Local time in log files: what players and support talk in.
struct LocalTime;

impl tracing_subscriber::fmt::time::FormatTime for LocalTime {
    fn format_time(&self, w: &mut tracing_subscriber::fmt::format::Writer<'_>) -> std::fmt::Result {
        write!(
            w,
            "{}",
            jiff::Zoned::now().strftime("%Y-%m-%d %H:%M:%S%.3f")
        )
    }
}

/// AFK accounts marked "start automatically" connect when the launcher starts (staggered), with
/// the client build and game versions of the cached content index (the UI may not have asked for
/// content yet, for example when the launcher starts minimized). `resumed`: the accounts an update
/// restart stopped, which join the same queue.
fn start_auto_afk(app: tauri::AppHandle, resumed: Vec<String>) {
    tauri::async_runtime::spawn(async move {
        let state = app.state::<state::AppState>();
        if let Ok(cached) = state.content.load_cached().await {
            commands::content::apply_snapshot(&state, &cached);
        }
        if let Err(error) = state.afk.auto_start_with(&resumed).await {
            tracing::warn!(%error, "AFK auto-start failed");
        }
    });
}

/// The window starts hidden and the frontend reveals it after first paint.
/// If the frontend fails to load, show it anyway so the user is never left with nothing.
fn reveal_window_fallback(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
        if let Some(window) = app.get_webview_window("main")
            && !window.is_visible().unwrap_or(true)
        {
            let _ = window.show();
        }
    });
}
