use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Mutex, mpsc},
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, State, WindowEvent,
    menu::{MenuBuilder, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as AutostartExt};
use tauri_plugin_notification::NotificationExt;

use crate::{
    metrics::{Frame, Sampler},
    platform::BatteryState,
    store::{self, Language, Mode, Preferences, Theme},
    weather::{self, Place, Weather},
};

const WINDOW: &str = "main";
const TRAY: &str = "resmon";

#[derive(Clone, Default, Serialize)]
struct Dashboard {
    frame: Frame,
    preferences: Preferences,
    weather: Weather,
    weather_loading: bool,
    autostart: bool,
    history_error: bool,
}

struct AppState {
    data_dir: PathBuf,
    dashboard: Mutex<Dashboard>,
    weather_requests: mpsc::SyncSender<()>,
    tray_summary: Mutex<Option<MenuItem<tauri::Wry>>>,
}

impl AppState {
    fn change(&self, update: impl FnOnce(&mut Preferences)) -> Result<(), String> {
        let mut state = self.dashboard.lock().unwrap();
        let mut next = state.preferences.clone();
        update(&mut next);
        store::save(&self.data_dir.join("preferences.json"), &next)
            .map_err(|err| err.to_string())?;
        if next.city != state.preferences.city
            || next.network_location != state.preferences.network_location
        {
            state.weather = Weather::default();
            let _ = self.weather_requests.try_send(());
        }
        state.preferences = next;
        Ok(())
    }
}

#[tauri::command]
fn snapshot(state: State<AppState>) -> Dashboard {
    state.dashboard.lock().unwrap().clone()
}

#[tauri::command]
fn set_mode(app: AppHandle, mode: Mode) -> Result<(), String> {
    change_mode(&app, mode)
}

#[derive(Deserialize)]
struct PreferenceChanges {
    language: Option<Language>,
    theme: Option<Theme>,
    keep_bar_on_top: Option<bool>,
    network_location: Option<bool>,
    city: Option<Place>,
    #[serde(default)]
    clear_city: bool,
}

#[tauri::command]
fn set_preferences(app: AppHandle, changes: PreferenceChanges) -> Result<(), String> {
    if changes.city.as_ref().is_some_and(|city| !city.valid()) {
        return Err("Invalid weather location".into());
    }
    let state = app.state::<AppState>();
    state.change(|prefs| {
        prefs.language = changes.language.unwrap_or(prefs.language);
        prefs.theme = changes.theme.unwrap_or(prefs.theme);
        prefs.keep_bar_on_top = changes.keep_bar_on_top.unwrap_or(prefs.keep_bar_on_top);
        prefs.network_location = changes.network_location.unwrap_or(prefs.network_location);
        if changes.clear_city || changes.city.is_some() {
            prefs.city = changes.city;
        }
    })?;
    if changes.language.is_some() {
        rebuild_menu(&app);
    }
    if let Some(window) = app.get_webview_window(WINDOW) {
        let on_top = {
            let preferences = &state.dashboard.lock().unwrap().preferences;
            preferences.mode == Mode::Bar && preferences.keep_bar_on_top
        };
        let _ = window.set_always_on_top(on_top);
    }
    Ok(())
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    let auto = app.autolaunch();
    if enabled {
        auto.enable()
    } else {
        auto.disable()
    }
    .map_err(|err| err.to_string())?;
    app.state::<AppState>().dashboard.lock().unwrap().autostart = enabled;
    Ok(())
}

#[tauri::command]
fn open_history(state: State<AppState>) -> Result<(), String> {
    let path = store::history_dir(&state.data_dir).map_err(|err| err.to_string())?;
    open::that_detached(path).map_err(|err| err.to_string())
}

#[tauri::command]
fn refresh_weather(state: State<AppState>) {
    let _ = state.weather_requests.try_send(());
}

#[tauri::command]
async fn search_city(query: String, language: Language) -> Result<Vec<Place>, String> {
    let query = query.trim().to_owned();
    if !(2..=80).contains(&query.chars().count()) {
        return Err("City must be between 2 and 80 characters".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        weather::search(&weather::client(), &query, language).map_err(|err| err.to_string())
    })
    .await
    .map_err(|err| err.to_string())?
}

#[tauri::command]
fn hide_to_tray(app: AppHandle) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        if can_hide_to_tray(&app) {
            let _ = window.hide();
        } else {
            let _ = window.minimize();
        }
    }
}

fn can_hide_to_tray(app: &AppHandle) -> bool {
    app.tray_by_id(TRAY).is_some() && tray_host_available()
}

fn tray_host_available() -> bool {
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--timeout",
                "1",
                "--dest",
                "org.kde.StatusNotifierWatcher",
                "--object-path",
                "/StatusNotifierWatcher",
                "--method",
                "org.freedesktop.DBus.Properties.Get",
                "org.kde.StatusNotifierWatcher",
                "IsStatusNotifierHostRegistered",
            ])
            .output()
            .is_ok_and(|reply| reply.status.success() && reply.stdout.starts_with(b"(<true>"))
    }
    #[cfg(not(target_os = "linux"))]
    true
}

fn change_mode(app: &AppHandle, mode: Mode) -> Result<(), String> {
    app.state::<AppState>().change(|prefs| prefs.mode = mode)?;
    show_view(app, mode != Mode::Panel || !can_hide_to_tray(app))?;
    update_tray(app);
    Ok(())
}

fn show_view(app: &AppHandle, show: bool) -> Result<(), String> {
    let window = app
        .get_webview_window(WINDOW)
        .ok_or("Dashboard window is missing")?;
    let (mode, keep_on_top) = {
        let state = app.try_state::<AppState>().ok_or("Dashboard is starting")?;
        let settings = &state.dashboard.lock().unwrap().preferences;
        (settings.mode, settings.keep_bar_on_top)
    };
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());
    let (width, height) = match mode {
        Mode::Full => (1330.0_f64, 806.0_f64),
        Mode::Bar => (690.0, 72.0),
        Mode::Tray | Mode::Panel => (480.0, 630.0),
    };
    let factor = monitor.as_ref().map_or(1.0, |m| m.scale_factor());
    let mut w = width;
    let mut h = height;
    if let Some(monitor) = &monitor {
        w = w
            .min(f64::from(monitor.work_area().size.width) / factor - 20.0)
            .max(360.0);
        h = h
            .min(f64::from(monitor.work_area().size.height) / factor - 55.0)
            .max(60.0);
    }

    let bar = mode == Mode::Bar;
    // Some Linux compositors manage window decorations/placement themselves.
    let _ = window.set_decorations(!bar);
    let _ = window.set_resizable(!bar);
    let _ = window.set_always_on_top(bar && keep_on_top);
    window
        .set_size(LogicalSize::new(w, h))
        .map_err(|err| err.to_string())?;
    if let Some(monitor) = monitor {
        if mode == Mode::Full {
            let _ = window.center();
        } else {
            let work = monitor.work_area();
            let bottom = work.position.y + work.size.height as i32;
            let y = if bar {
                bottom - ((h + 10.0) * factor) as i32
            } else {
                work.position.y + (14.0 * factor) as i32
            };
            let x = work.position.x + work.size.width as i32 - ((w + 10.0) * factor) as i32;
            let _ = window.set_position(PhysicalPosition::new(x, y));
        }
    }
    if show {
        let _ = window.unminimize();
        window.show().map_err(|err| err.to_string())?;
        let _ = window.set_focus();
    } else {
        let _ = window.hide();
    }
    Ok(())
}

fn make_menu(app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    let state = app.state::<AppState>();
    let language = state.dashboard.lock().unwrap().preferences.language;
    let t = |id, en| language.text(id, en);
    let summary = MenuItem::with_id(
        app,
        "readings",
        "SAZAI Resource Monitor",
        false,
        None::<&str>,
    )?;
    let menu = MenuBuilder::new(app)
        .item(&summary)
        .separator()
        .text("full", t("Dashboard penuh", "Full dashboard"))
        .text("bar", t("Bar ringkas", "Compact bar"))
        .text("tray", t("Ringkasan tray", "Tray summary"))
        .text(
            "panel",
            if cfg!(target_os = "macos") {
                t("Bar menu", "Menu bar")
            } else {
                t("Panel", "Panel")
            },
        )
        .separator()
        .text("history", t("Buka riwayat (CSV)", "Open history (CSV)"))
        .text(
            "language",
            t("Switch to English", "Ganti ke Bahasa Indonesia"),
        )
        .separator()
        .text("exit", t("Keluar", "Quit"))
        .build()?;
    *state.tray_summary.lock().unwrap() = Some(summary);
    Ok(menu)
}

fn rebuild_menu(app: &AppHandle) {
    if let Some(tray) = app.tray_by_id(TRAY)
        && let Ok(menu) = make_menu(app)
    {
        let _ = tray.set_menu(Some(menu));
        update_tray(app);
    }
}

fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let mut builder = TrayIconBuilder::with_id(TRAY)
        .menu(&make_menu(app)?)
        .show_menu_on_left_click(!cfg!(target_os = "macos"))
        .tooltip("SAZAI Resource Monitor")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "full" => {
                let _ = change_mode(app, Mode::Full);
            }
            "bar" => {
                let _ = change_mode(app, Mode::Bar);
            }
            "tray" => {
                let _ = change_mode(app, Mode::Tray);
            }
            "panel" => {
                let _ = change_mode(app, Mode::Panel);
            }
            "history" => {
                let _ = open_history(app.state());
            }
            "language" => {
                let _ = app.state::<AppState>().change(|prefs| {
                    prefs.language = if prefs.language == Language::Id {
                        Language::En
                    } else {
                        Language::Id
                    };
                });
                rebuild_menu(app);
            }
            "exit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                let mode = app
                    .state::<AppState>()
                    .dashboard
                    .lock()
                    .unwrap()
                    .preferences
                    .mode;
                if matches!(mode, Mode::Tray | Mode::Panel)
                    && app
                        .get_webview_window(WINDOW)
                        .is_some_and(|w| w.is_visible().unwrap_or(false))
                {
                    hide_to_tray(app.clone());
                } else if mode == Mode::Panel {
                    let _ = show_view(app, true);
                } else {
                    let _ = change_mode(app, Mode::Tray);
                }
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

fn update_tray(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY) else {
        return;
    };
    let state = app.state::<AppState>();
    let (text, mode) = {
        let view = state.dashboard.lock().unwrap();
        let frame = &view.frame;
        let value =
            |n: Option<f64>, unit: &str| n.map_or_else(|| "—".into(), |x| format!("{x:.0}{unit}"));
        let ram =
            (frame.ram_total > 0).then(|| 100.0 * frame.ram_used as f64 / frame.ram_total as f64);
        let text = format!(
            "↑ {} ↓ {} · CPU {} · RAM {} · {}",
            frame
                .network
                .rate
                .map_or("—".into(), |rate| short_rate(rate.tx)),
            frame
                .network
                .rate
                .map_or("—".into(), |rate| short_rate(rate.rx)),
            value(frame.cpu.map(f64::from), "%"),
            value(ram, "%"),
            value(frame.thermal.cpu_celsius, "°C"),
        );
        (text, view.preferences.mode)
    };
    let _ = tray.set_tooltip(Some(&text));
    if cfg!(target_os = "macos") {
        let _ = tray.set_title((mode == Mode::Panel).then_some(text.as_str()));
    }
    let summary = state.tray_summary.lock().unwrap().clone();
    if let Some(item) = summary {
        let _ = item.set_text(text);
    }
}

fn short_rate(bytes_per_second: f64) -> String {
    if bytes_per_second < 1000.0 {
        format!("{bytes_per_second:.0} B/s")
    } else if bytes_per_second < 1_000_000.0 {
        format!("{:.0} kB/s", bytes_per_second / 1000.0)
    } else {
        format!("{:.1} MB/s", bytes_per_second / 1_000_000.0)
    }
}

fn start_sampler(app: AppHandle) {
    std::thread::spawn(move || {
        let mut sampler = Sampler::new();
        let mut inventory_pending = true;
        let mut last_logged = None;
        let mut alerts = HashMap::new();
        loop {
            let now = Instant::now();
            let frame = sampler.tick();
            let state = app.state::<AppState>();
            let language = {
                let mut dashboard = state.dashboard.lock().unwrap();
                dashboard.frame = frame.clone();
                dashboard.preferences.language
            };
            let minute = chrono::Local::now().timestamp() / 60;
            if last_logged != Some(minute) && frame.cpu.is_some() {
                last_logged = Some(minute);
                let error = store::log_sample(&state.data_dir, frame).is_err();
                state.dashboard.lock().unwrap().history_error = error;
            }
            send_alerts(&app, frame, language, &mut alerts);
            update_tray(&app);
            let delay = Duration::from_secs(1).saturating_sub(now.elapsed());
            if inventory_pending {
                inventory_pending = false;
                sampler.load_hardware();
            }
            std::thread::sleep(delay);
        }
    });
}

fn send_alerts(
    app: &AppHandle,
    frame: &Frame,
    language: Language,
    last: &mut HashMap<&'static str, Instant>,
) {
    let t = |id, en| language.text(id, en);
    let ram = (frame.ram_total > 0).then(|| 100.0 * frame.ram_used as f64 / frame.ram_total as f64);
    let battery = frame.battery.as_ref().and_then(|b| {
        matches!(b.status, BatteryState::Discharging)
            .then_some(b.percent)
            .flatten()
    });
    let conditions = [
        (
            "SUHU",
            frame.thermal.cpu_celsius.filter(|x| *x >= 85.0),
            600,
            t("Suhu CPU tinggi", "High CPU temperature"),
            "°C",
        ),
        (
            "RAM",
            ram.filter(|x| *x >= 90.0),
            600,
            t("RAM hampir penuh", "Memory almost full"),
            "%",
        ),
        (
            "BATERAI",
            battery.filter(|x| *x <= 15.0),
            1800,
            t("Baterai lemah", "Battery low"),
            "%",
        ),
    ];
    for (key, value, cooldown, title, unit) in conditions {
        if let Some(value) = value
            && last
                .get(key)
                .is_none_or(|time| time.elapsed() >= Duration::from_secs(cooldown))
        {
            last.insert(key, Instant::now());
            let state = app.state::<AppState>();
            let _ = store::log_alert(&state.data_dir, key, value);
            let _ = app
                .notification()
                .builder()
                .title(title)
                .body(format!("{value:.1}{unit}"))
                .show();
        }
    }
}

fn location_matches(options: &Preferences, data: &Weather) -> bool {
    data.city == options.city && data.network_location == options.network_location
}

fn start_weather(app: AppHandle, requests: mpsc::Receiver<()>) {
    std::thread::spawn(move || {
        let client = weather::client();
        loop {
            let state = app.state::<AppState>();
            let (prefs, old) = {
                let mut dashboard = state.dashboard.lock().unwrap();
                dashboard.weather_loading = true;
                (dashboard.preferences.clone(), dashboard.weather.clone())
            };
            let result = weather::refresh(&client, &prefs, &old);
            {
                let mut dashboard = state.dashboard.lock().unwrap();
                dashboard.weather_loading = false;
                if location_matches(&dashboard.preferences, &result) {
                    let _ = store::save(&state.data_dir.join("weather.json"), &result);
                    dashboard.weather = result;
                }
            }
            if let Err(mpsc::RecvTimeoutError::Disconnected) =
                requests.recv_timeout(Duration::from_secs(300))
            {
                break;
            }
        }
    });
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            let _ = show_view(app, true);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![
            snapshot,
            set_mode,
            set_preferences,
            open_history,
            search_city,
            refresh_weather,
            set_autostart,
            hide_to_tray,
        ])
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event
                && can_hide_to_tray(window.app_handle())
            {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let preferences: Preferences =
                store::load(&data_dir.join("preferences.json")).unwrap_or_default();
            let weather = store::load(&data_dir.join("weather.json"))
                .filter(|cached| location_matches(&preferences, cached))
                .unwrap_or_default();
            let mode = preferences.mode;
            let autostart = app.autolaunch().is_enabled().unwrap_or(false);
            let (weather_requests, requests) = mpsc::sync_channel(1);
            app.manage(AppState {
                data_dir,
                weather_requests,
                tray_summary: Mutex::new(None),
                dashboard: Mutex::new(Dashboard {
                    preferences,
                    weather,
                    autostart,
                    ..Dashboard::default()
                }),
            });
            let _ = create_tray(app.handle());
            let hidden = matches!(mode, Mode::Tray | Mode::Panel) && can_hide_to_tray(app.handle());
            show_view(app.handle(), !hidden)?;
            start_sampler(app.handle().clone());
            start_weather(app.handle().clone(), requests);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("start SAZAI Resource Monitor")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen {
                has_visible_windows: false,
                ..
            } = event
            {
                let _ = show_view(app, true);
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}
