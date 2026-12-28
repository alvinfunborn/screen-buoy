#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use log::{error, info};
use screen_buoy::config;
use screen_buoy::element;
use screen_buoy::hint;
use screen_buoy::hint::create_overlay_windows;
use screen_buoy::utils::logger::init_logger;
use screen_buoy::input;
use screen_buoy::monitor::monitor;
use screen_buoy::set_auto_start;
use screen_buoy::setup_panic_handler;
use screen_buoy::setup_shortcut;
use screen_buoy::setup_tray;
use tauri::Manager;
#[cfg(target_os = "windows")]
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};

fn main() {
    #[cfg(target_os = "macos")]
    if input::hook::run_caps_lock_helper() {
        return;
    }

    // 自动切换到 exe 所在目录, 为了解决windows自动启动时workding directory读取不到配置文件的问题
    if !cfg!(debug_assertions) {
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(exe_dir) = exe_path.parent() {
                let _ = std::env::set_current_dir(exe_dir);
            }
        }
    }
    // Initialize config first
    config::init_config();
    let config = config::get_config().unwrap();
    let config_for_manage = config.clone();
    let beaconhop_requested =
        screen_buoy::beaconhop::is_requested(&std::env::args().collect::<Vec<_>>());

    // Initialize logger
    let _ = init_logger(config.system.logging_level.clone());
    
    #[cfg(target_os = "windows")]
    unsafe {
        let result = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if result.is_err() {
            error!("COM initialize failed: {:?}", result.message());
        } else {
            info!("COM initialized (APARTMENTTHREADED)");
        }
    }

    // Initialize app
    let mut builder = screen_buoy::create_app_builder();
    // Setup application
    builder = builder.setup(move |app| {
        info!("=== application started ===");
        info!("debug mode: {}", cfg!(debug_assertions));

        #[cfg(target_os = "macos")]
        if !beaconhop_requested {
            screen_buoy::set_app_activation_policy_accessory();
        }

        let app_handle = app.handle();

        // Setup system tray
        setup_tray(&app_handle, &config).expect("Failed to setup system tray");

        // Setup main window
        let main_window = app_handle.get_webview_window("main").unwrap();

        // Handle window visibility
        if config.system.start_in_tray || beaconhop_requested {
            if let Err(e) = main_window.hide() {
                error!("[✗] hide main window failed: {}", e);
            }
            info!("[✓] minimized to tray (if show_tray_icon is true)");
        } else {
            if let Err(e) = main_window.show() {
                error!("[✗] show main window failed: {}", e);
            }
        }

        // Initialize panic handler
        setup_panic_handler(app_handle.clone());
        info!("[✓] panic handler initialized");

        #[cfg(target_os = "macos")]
        {
            screen_buoy::macos_access::log_executable_identity();
            screen_buoy::macos_access::log_accessibility_status();
            if !beaconhop_requested && !screen_buoy::macos_access::is_accessibility_trusted() {
                main_window.show()?;
                main_window.set_focus()?;
            }
        }

        // Initialize input hook
        input::hook::init(app_handle.clone());
        info!("input hook installation requested");

        // Initialize hints
        hint::init_hint_text_list_storage();
        info!("[✓] hints text list storage initialized");

        monitor::init_monitors(&main_window);
        info!("[✓] monitors initialized");

        // Setup UI collection
        element::setup_ui_collection(&config);
        info!("[✓] UI elements collection thread started");

        // Create overlay windows
        create_overlay_windows(&app_handle);
        info!("[✓] overlay windows created");
        hint::setup_visibility_cache(app_handle.clone());

        // Setup shortcuts
        setup_shortcut(&app_handle, &config, main_window.clone())
            .expect("Failed to setup shortcuts");
        info!("[✓] shortcuts setup");

        // set autostart
        set_auto_start(&app_handle, &config).expect("Failed to setup auto start");
        info!("[✓] auto start setup");

        #[cfg(target_os = "macos")]
        if beaconhop_requested {
            // Wry activates the app while constructing each webview, including
            // hidden ones. Keep activation prohibited until all overlays exist.
            screen_buoy::set_app_activation_policy_accessory();
            if !screen_buoy::macos_access::is_accessibility_trusted() {
                main_window.show()?;
                main_window.set_focus()?;
            }
        }

        info!("=== application initialized ===");
        screen_buoy::beaconhop::initialized(app_handle);
        Ok(())
    });

    // Build and run application
    let app = builder
        .build(tauri::generate_context!("Tauri.toml"))
        .expect("error while building tauri application");

    #[cfg(target_os = "macos")]
    let app = {
        let mut app = app;
        if beaconhop_requested {
            // Tao activates the application before Tauri calls setup, even
            // when Launch Services used `open -g`. Set its launch policy now.
            app.set_activation_policy(tauri::ActivationPolicy::Prohibited);
            // The setter above only changes Tao's policy for
            // applicationDidFinishLaunching. AppKit can activate the process
            // before that callback, so also apply the native policy now.
            app.handle()
                .set_activation_policy(tauri::ActivationPolicy::Prohibited)
                .expect("failed to suppress handoff launch activation");
        }
        app
    };

    app.manage(config_for_manage);

    app.run(|_app_handle, event| {
        // LaunchServices (Finder, Dock, launchers such as uTools) reopens the
        // existing process rather than starting a second instance. Visible
        // overlays do not mean the settings window is visible.
        #[cfg(target_os = "macos")]
        if let tauri::RunEvent::Reopen { .. } = event {
            info!("[settings] macOS reopen requested settings");
            screen_buoy::show_settings_window(_app_handle);
        }
        if let tauri::RunEvent::Exit = event {
            info!("application is exiting, cleaning up resources...");
            input::hook::cleanup();
            info!("[✓] keyboard hook cleaned up");

            #[cfg(target_os = "windows")]
            unsafe {
                CoUninitialize();
                info!("[✓] COM uninitialized");
            }
        }
    });
}
