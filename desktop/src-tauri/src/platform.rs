#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(target_os = "macos")]
pub use macos::*;

use serde::Serialize;

use crate::metrics::{BytePair, Sensor};

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BatteryState {
    Charging,
    Discharging,
    Full,
    Plugged,
    Unknown,
}

#[derive(Clone, Serialize)]
pub struct Battery {
    pub status: BatteryState,
    pub percent: Option<f64>,
    pub watts: Option<f64>,
    pub volts: Option<f64>,
    pub energy_mwh: Option<f64>,
    pub full_mwh: Option<f64>,
    pub design_mwh: Option<f64>,
    pub health: Option<f64>,
    pub cycles: Option<u64>,
    pub remaining_seconds: Option<u64>,
}

impl Battery {
    pub fn estimate(&mut self) {
        if self.remaining_seconds.is_some() {
            return;
        }
        let energy = match self.status {
            BatteryState::Discharging => self.energy_mwh,
            BatteryState::Charging => self
                .full_mwh
                .zip(self.energy_mwh)
                .map(|(full, now)| full - now),
            _ => None,
        };
        if let Some((energy, rate)) = energy.zip(self.watts.map(f64::abs))
            && energy > 0.0
            && rate > 0.0
        {
            self.remaining_seconds = Some((3.6 * energy / rate) as u64).filter(|s| *s <= 172_800);
        }
    }
}

#[derive(Clone, Default, Serialize)]
pub struct Controller {
    pub name: String,
    pub detail: Option<String>,
    pub shared_memory: bool,
}

#[derive(Clone, Default, Serialize)]
pub struct Hardware {
    pub model: Option<String>,
    pub gpus: Vec<Controller>,
    pub npus: Vec<Controller>,
}

#[derive(Default)]
pub struct Extras {
    pub battery: Option<Battery>,
    pub sensors: Vec<Sensor>,
    pub fans_rpm: Vec<u32>,
    pub cpu_watts: Option<f64>,
    pub thermal_state: Option<&'static str>,
    pub disk_counters: Vec<(String, BytePair)>,
}

// Keep the shared collector runnable during development on other hosts.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn hardware(_: &str) -> Hardware {
    Hardware::default()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn extras() -> Extras {
    Extras::default()
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn is_physical_network(_: &str) -> bool {
    false
}

#[cfg(not(target_os = "linux"))]
pub fn default_network() -> Option<String> {
    None
}
