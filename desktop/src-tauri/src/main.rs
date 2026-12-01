#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "desktop")]
mod desktop;
mod metrics;
mod platform;
#[cfg(feature = "desktop")]
mod store;
#[cfg(feature = "desktop")]
mod weather;

use std::time::Duration;

fn main() {
    if std::env::args().any(|arg| arg == "--sample") {
        let mut sampler = metrics::Sampler::new();
        sampler.tick();
        sampler.load_hardware();
        std::thread::sleep(Duration::from_secs(1));
        let frame = sampler.tick();
        println!(
            "{}",
            serde_json::to_string_pretty(frame).expect("serialize sample")
        );
        return;
    }

    #[cfg(feature = "desktop")]
    desktop::run();
    #[cfg(not(feature = "desktop"))]
    eprintln!("Build with the desktop feature to open the dashboard, or pass --sample.");
}
