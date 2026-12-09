#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agent_bridge;
mod cdp;
mod cef_app;
mod config;
mod tabs;
mod window;

use cef::{
    ImplCommandLine, Settings, api_hash, args::Args, execute_process, initialize, run_message_loop,
    shutdown, sys,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};

fn main() -> Result<(), String> {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }

    // Initialize the CEF API version before calling any CEF entry points.
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);

    let args = Args::new();
    let Some(cmd_line) = args.as_cmd_line() else {
        return Err("Failed to parse command-line arguments".to_string());
    };

    let switch = cef::CefString::from("type");
    let is_browser_process = cmd_line.has_switch(Some(&switch)) != 1;
    let ret = execute_process(Some(args.as_main_args()), None, std::ptr::null_mut());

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

    let mut adblock_engine =
        oxyn_adblock::AdblockEngine::from_bundled_and_override(Some(&config::filters_dir()));
    adblock_engine.set_enabled(cfg.adblock_enabled);
    adblock_engine.set_allowlist(cfg.allowlist.iter().cloned());
    cef_app::init_adblock(adblock_engine);

    tabs::init_config(cfg);

    let user_data_dir = config::user_data_dir();
    let _ = std::fs::create_dir_all(&user_data_dir);
    let root_cache_path = cef::CefString::from(user_data_dir.to_string_lossy().as_ref());

    let mut app = cef_app::OxynApp::new();
    let settings = Settings {
        no_sandbox: 1,
        root_cache_path,
        log_severity: cef::LogSeverity::from(sys::cef_log_severity_t::LOGSEVERITY_WARNING),
        ..Default::default()
    };

    if initialize(
        Some(args.as_main_args()),
        Some(&settings),
        Some(&mut app),
        std::ptr::null_mut(),
    ) != 1
    {
        return Err("Failed to initialize CEF".to_string());
    }

    run_message_loop();
    tabs::kill_agent_server();
    shutdown();
    Ok(())
}
