pub mod agent_bridge;
pub mod cdp;
pub mod cef_app;
pub mod config;
pub mod crash;
pub mod d2d;
pub mod default_browser;
pub mod i18n;
pub mod icons;
pub mod ipc;
pub mod pages;
pub mod popups;
pub mod scheme;
pub mod tabs;
pub mod theme;
pub mod tokens;
pub mod uia;
pub mod update;
pub mod window;

#[cfg(all(target_os = "windows", feature = "sandbox"))]
mod win;

use cef::{
    ImplCommandLine, MainArgs, Settings, api_hash, args::Args, execute_process, initialize,
    run_message_loop, shutdown, sys,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

pub fn run_oxyn(main_args: &MainArgs, sandbox_info: *mut u8) -> Result<(), String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    // Initialize the CEF API version before calling any CEF entry points.
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);

    let args = Args::from(main_args.clone());
    let Some(cmd_line) = args.as_cmd_line() else {
        return Err("Failed to parse command-line arguments".to_string());
    };

    let switch = cef::CefString::from("type");
    let is_browser_process = cmd_line.has_switch(Some(&switch)) != 1;
    // Pass OxynApp to execute_process so subprocesses (NetworkService, renderer) also register the custom vela:// scheme.
    let mut app = cef_app::OxynApp::new();
    let ret = execute_process(
        Some(args.as_main_args()),
        Some(&mut app),
        sandbox_info.cast(),
    );

    if is_browser_process {
        if ret != -1 {
            return Err("Unexpected return code from CEF browser process".to_string());
        }
    } else {
        if ret < 0 {
            return Err("Failed to execute CEF subprocess".to_string());
        }
        return Ok(());
    }

    let cfg = config::AppConfig::from_env_and_args();
    if cfg.update_filters {
        let report = oxyn_adblock::update_filter_lists(&config::filters_dir())?;
        println!(
            "Updated EasyList ({} bytes) and EasyPrivacy ({} bytes) in {}",
            report.easylist_bytes,
            report.easyprivacy_bytes,
            config::filters_dir().display()
        );
        return Ok(());
    }

    if cfg.show_audit_log {
        let logger = oxyn_agent::AuditLogger::new(config::audit_log_path());
        for line in logger.read_recent(100) {
            println!("{line}");
        }
        return Ok(());
    }

    let _instance_guard = if !cfg.private_window {
        match ipc::acquire_or_forward(&cfg.start_urls) {
            ipc::InstanceAcquire::Primary(guard) => Some(guard),
            ipc::InstanceAcquire::ForwardedToExisting => return Ok(()),
        }
    } else {
        None
    };

    let sandbox_active = cfg!(all(target_os = "windows", feature = "sandbox"))
        && !sandbox_info.is_null()
        && !cfg.no_sandbox;

    crash::install_panic_hook();
    let unclean_exit = crash::begin_session();

    if !sandbox_active {
        if !cfg!(debug_assertions) && !cfg.no_sandbox {
            crash::record_event(
                "startup_refused",
                "",
                "release build without CEF sandbox; refused to start",
            );
            crash::end_session();
            return Err(
                "Refusing to run release build without CEF sandbox. Run the bundled vela.exe (via bootstrap.exe) or pass --no-sandbox explicitly."
                    .to_string(),
            );
        }
        eprintln!(
            "[oxyn] WARNING: CEF sandbox is DISABLED ({}). Do not browse untrusted sites.",
            if cfg.no_sandbox {
                "--no-sandbox flag"
            } else {
                "unbundled dev build"
            }
        );
    } else {
        eprintln!("[oxyn] CEF sandbox: ACTIVE");
    }
    eprintln!(
        "[oxyn] Chromium {}.{}.{}.{} (release date {})",
        cef::sys::CHROME_VERSION_MAJOR,
        cef::sys::CHROME_VERSION_MINOR,
        cef::sys::CHROME_VERSION_BUILD,
        cef::sys::CHROME_VERSION_PATCH,
        scheme::BUNDLED_CHROMIUM_RELEASE_DATE
    );
    if let Some(days) = scheme::chromium_age_days()
        && days > scheme::DEFAULT_CHROMIUM_STALE_DAYS
    {
        eprintln!(
            "[oxyn] WARNING: Bundled Chromium is {days} days old (> {} days). Update CEF per docs/updating-cef.md.",
            scheme::DEFAULT_CHROMIUM_STALE_DAYS
        );
    }

    let startup_t0 = std::time::Instant::now();
    let profile_startup = std::env::var("OXYN_PROFILE_STARTUP")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    let filters_dir = config::filters_dir();
    let safe_mode = cfg.safe_mode;
    if safe_mode {
        eprintln!("[oxyn] SAFE MODE: persisted settings ignored, bundled filter lists only, agent server disabled.");
    }
    let ab_enabled = cfg.adblock_enabled;
    let ab_allowlist = cfg.allowlist.clone();
    std::thread::Builder::new()
        .name("oxyn-adblock-init".to_string())
        .spawn(move || {
            let custom_filters = if safe_mode {
                None
            } else {
                Some(filters_dir.as_path())
            };
            let (mut adblock_engine, ab_stats) =
                oxyn_adblock::AdblockEngine::from_bundled_and_override_cached(
                    custom_filters,
                    Some(&filters_dir),
                );
            eprintln!(
                "[oxyn] Adblock engine loaded in {} ms ({})",
                ab_stats.elapsed_ms,
                if ab_stats.from_cache {
                    "cached"
                } else {
                    "compiled"
                }
            );
            adblock_engine.set_enabled(ab_enabled);
            adblock_engine.set_allowlist(ab_allowlist.iter().cloned());
            cef_app::init_adblock(adblock_engine);
            if profile_startup {
                eprintln!(
                    "[oxyn][profile] adblock_ready_at={}ms",
                    startup_t0.elapsed().as_millis()
                );
            }
        })
        .ok();
    cef_app::init_cookie_policy(cfg.block_third_party_cookies, cfg.cookie_exceptions.clone());

    let mut cfg = cfg;
    let is_private = cfg.private_window;
    let clear_on_exit = cfg.clear_on_exit;
    let locale = cfg.locale.clone();
    if is_private {
        cfg.agent_enabled = false;
        cfg.history_enabled = false;
    }

    tabs::set_sandbox_active(sandbox_active);
    tabs::init_config(cfg);
    tabs::set_unclean_exit_detected(unclean_exit);
    if profile_startup {
        eprintln!(
            "[oxyn][profile] pre_cef_init={}ms",
            startup_t0.elapsed().as_millis()
        );
    }

    let user_data_dir = config::user_data_dir();
    let root_cache_path = if is_private {
        cef::CefString::default()
    } else {
        let _ = std::fs::create_dir_all(&user_data_dir);
        cef::CefString::from(user_data_dir.to_string_lossy().as_ref())
    };

    // Present a standard Chrome UA and locale so OAuth/SSO providers (Google,
    // Microsoft, etc.) accept the embedded browser instead of rejecting it as
    // an unsupported/embedded client.
    let user_agent = format!(
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{}.0.0.0 Safari/537.36",
        cef::sys::CHROME_VERSION_MAJOR
    );
    let is_indonesian = locale.eq_ignore_ascii_case("id");
    let accept_language = if is_indonesian {
        "id-ID,id;q=0.9,en-US;q=0.8,en;q=0.7"
    } else {
        "en-US,en;q=0.9"
    };
    let locale = if is_indonesian { "id-ID" } else { "en-US" };
    let settings = Settings {
        no_sandbox: i32::from(!sandbox_active),
        root_cache_path,
        persist_session_cookies: i32::from(!is_private),
        user_agent: cef::CefString::from(user_agent.as_str()),
        accept_language_list: cef::CefString::from(accept_language),
        locale: cef::CefString::from(locale),
        log_severity: cef::LogSeverity::from(sys::cef_log_severity_t::LOGSEVERITY_WARNING),
        ..Default::default()
    };

    if initialize(
        Some(args.as_main_args()),
        Some(&settings),
        Some(&mut app),
        sandbox_info.cast(),
    ) != 1
    {
        crash::record_event("cef_init_failed", "", "cef::initialize did not return success");
        crash::end_session();
        return Err("Failed to initialize CEF".to_string());
    }
    if profile_startup {
        eprintln!(
            "[oxyn][profile] cef_initialized={}ms",
            startup_t0.elapsed().as_millis()
        );
    }

    run_message_loop();
    tabs::kill_agent_server();
    shutdown();
    crash::end_session();

    if !is_private && clear_on_exit {
        // Clear browsing data comprehensively: history, saved passwords, session
        // state, cookies/network store, and all web storage/cache directories.
        for path in [
            config::history_path(),
            config::passwords_path(),
            config::session_path(),
        ] {
            let _ = std::fs::remove_file(path);
        }
        for sub in [
            "Cache",
            "Code Cache",
            "GPUCache",
            "DawnCache",
            "ShaderCache",
            "GrShaderCache",
            "Service Worker",
            "Default\\Cache",
            "Default\\Code Cache",
            "Default\\GPUCache",
            "Default\\Network",
            "Default\\Session Storage",
            "Default\\Local Storage",
            "Default\\IndexedDB",
            "Default\\Service Worker",
            "Default\\databases",
            "Default\\blob_storage",
            "Default\\File System",
            "Default\\WebStorage",
            "Default\\Shared Dictionary",
        ] {
            let _ = std::fs::remove_dir_all(user_data_dir.join(sub));
        }
    }
    Ok(())
}
