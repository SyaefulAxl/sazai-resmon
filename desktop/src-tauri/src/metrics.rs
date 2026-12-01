use std::{
    collections::{HashMap, VecDeque},
    time::{Duration, Instant},
};

use chrono::Local;
use serde::Serialize;
use sysinfo::{Disks, Networks, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::platform::{self, Battery, Extras, Hardware};

#[derive(Clone, Copy, Default, Serialize)]
pub struct BytePair {
    pub rx: u64,
    pub tx: u64,
}

impl BytePair {
    fn add(&mut self, other: Self) {
        self.rx = self.rx.saturating_add(other.rx);
        self.tx = self.tx.saturating_add(other.tx);
    }
}

#[derive(Clone, Copy, Default, Serialize)]
pub struct Rates {
    pub rx: f64,
    pub tx: f64,
}

#[derive(Default)]
struct Counters {
    previous: HashMap<String, BytePair>,
    at: Option<Instant>,
    session: BytePair,
}

impl Counters {
    fn update(
        &mut self,
        values: Vec<(String, BytePair)>,
        now: Instant,
    ) -> (Option<Rates>, BytePair) {
        let mut total = BytePair::default();
        let mut delta = BytePair::default();
        let mut matched = false;
        for (name, value) in &values {
            total.add(*value);
            if let Some(old) = self.previous.get(name)
                && let (Some(rx), Some(tx)) =
                    (value.rx.checked_sub(old.rx), value.tx.checked_sub(old.tx))
            {
                delta.add(BytePair { rx, tx });
                matched = true;
            }
        }
        self.previous = values.into_iter().collect();
        let elapsed = self
            .at
            .replace(now)
            .map(|at| now.duration_since(at).as_secs_f64());
        let rates = elapsed
            .filter(|time| matched && *time > 0.0 && *time <= 12.0)
            .map(|time| {
                self.session.add(delta);
                Rates {
                    rx: delta.rx as f64 / time,
                    tx: delta.tx as f64 / time,
                }
            });
        (rates, total)
    }
}

#[derive(Clone, Serialize)]
pub struct Sensor {
    pub name: String,
    pub celsius: f64,
}

impl Sensor {
    fn cpu_priority(&self) -> u8 {
        let name = self.name.to_ascii_lowercase();
        if ["proximity", "socket", "vrm", "ambient"]
            .iter()
            .any(|item| name.contains(item))
        {
            return 0;
        }
        if name.contains("package id")
            || name.contains("cpu package")
            || name.contains("peci cpu")
            || name.contains("tdie")
            || name.contains("cpu die")
        {
            return 2;
        }
        u8::from(
            [
                "coretemp",
                "k10temp",
                "zenpower",
                "fam15h_power",
                "x86_pkg_temp",
                "k8temp",
                "cpu",
                "core #",
                "core max",
                "pacc",
                "eacc",
                "macc",
                "cluster",
                "soc_thermal",
            ]
            .iter()
            .any(|prefix| name.starts_with(prefix)),
        )
    }

    fn is_temperature(&self) -> bool {
        let name = self.name.to_ascii_lowercase();
        self.celsius > 0.0
            && self.celsius <= 150.0
            && !name.contains("tjmax")
            && !name.contains("distance to")
            && !name.contains("headroom")
    }
}

#[derive(Clone, Default, Serialize)]
pub struct Thermal {
    pub cpu_celsius: Option<f64>,
    pub cpu_sensor: Option<String>,
    pub average: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub sensors: Vec<Sensor>,
    pub fans_rpm: Vec<u32>,
    pub cpu_watts: Option<f64>,
    pub state: Option<&'static str>,
}

impl Thermal {
    fn read(mut sensors: Vec<Sensor>) -> Self {
        sensors.retain(Sensor::is_temperature);
        sensors.sort_by(|a, b| {
            b.cpu_priority()
                .cmp(&a.cpu_priority())
                .then_with(|| b.celsius.total_cmp(&a.celsius))
                .then_with(|| a.name.cmp(&b.name))
        });
        let cpu = sensors.first().filter(|sensor| sensor.cpu_priority() > 0);
        let values = || sensors.iter().map(|s| s.celsius);
        Self {
            cpu_celsius: cpu.map(|sensor| sensor.celsius),
            cpu_sensor: cpu.map(|sensor| sensor.name.clone()),
            average: (!sensors.is_empty()).then(|| values().sum::<f64>() / sensors.len() as f64),
            min: values().reduce(f64::min),
            max: values().reduce(f64::max),
            sensors,
            ..Self::default()
        }
    }
}

#[derive(Clone, Serialize)]
pub struct Volume {
    pub name: String,
    pub mount: String,
    pub free: u64,
    pub total: u64,
}

#[derive(Clone, Default, Serialize)]
pub struct Process {
    pub name: String,
    pub cpu: f32,
    pub ram: u64,
}

#[derive(Clone, Default, Serialize)]
pub struct Network {
    pub interfaces: Vec<String>,
    pub physical: bool,
    pub rate: Option<Rates>,
    pub peak: Rates,
    pub session: BytePair,
    pub total: BytePair,
    pub history: VecDeque<Option<Rates>>,
}

#[derive(Clone, Default, Serialize)]
pub struct Frame {
    pub sampled_at: String,
    pub os: String,
    pub host: Option<String>,
    pub cpu_brand: String,
    pub cores: Option<usize>,
    pub threads: usize,
    pub cpu: Option<f32>,
    pub ram_used: u64,
    pub ram_total: u64,
    pub uptime: u64,
    pub hardware: Hardware,
    pub volumes: Vec<Volume>,
    pub disk_rate: Option<Rates>,
    pub battery: Option<Battery>,
    pub network: Network,
    pub thermal: Thermal,
    pub thermal_history: VecDeque<Option<f64>>,
    pub top_cpu: Vec<Process>,
    pub top_ram: Vec<Process>,
}

pub struct Sampler {
    frame: Frame,
    system: System,
    networks: Networks,
    disks: Disks,
    network_counters: Counters,
    disk_counters: Counters,
    slow_at: Option<Instant>,
    history_at: Option<Instant>,
    primed: bool,
}

impl Sampler {
    pub fn new() -> Self {
        let mut system = System::new();
        system.refresh_cpu_all();
        let cpu_brand = system
            .cpus()
            .first()
            .map_or("", |cpu| cpu.brand())
            .trim()
            .to_owned();
        Self {
            frame: Frame {
                os: System::long_os_version().unwrap_or_else(|| std::env::consts::OS.into()),
                host: System::host_name(),
                cores: System::physical_core_count(),
                threads: system.cpus().len(),
                cpu_brand,
                ..Frame::default()
            },
            system,
            networks: Networks::new(),
            disks: Disks::new(),
            network_counters: Counters::default(),
            disk_counters: Counters::default(),
            slow_at: None,
            history_at: None,
            primed: false,
        }
    }

    pub fn load_hardware(&mut self) {
        self.frame.hardware = platform::hardware(&self.frame.cpu_brand);
    }

    pub fn tick(&mut self) -> &Frame {
        let now = Instant::now();
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.frame.cpu = self
            .primed
            .then(|| self.system.global_cpu_usage().clamp(0.0, 100.0));
        self.primed = true;
        self.frame.ram_used = self
            .system
            .total_memory()
            .saturating_sub(self.system.available_memory());
        self.frame.ram_total = self.system.total_memory();
        self.frame.uptime = System::uptime();
        self.frame.sampled_at = Local::now().to_rfc3339();
        self.network(now);

        if self
            .slow_at
            .is_none_or(|at| now.duration_since(at) >= Duration::from_secs(3))
        {
            self.slow_at = Some(now);
            self.refresh_devices(now);
            self.refresh_processes();
        }

        let steps = elapsed_steps(self.history_at, now, 30);
        if steps > 0 {
            self.history_at = Some(now);
            push_history(
                &mut self.frame.thermal_history,
                self.frame.thermal.cpu_celsius,
                steps,
                120,
            );
        }
        &self.frame
    }

    fn network(&mut self, now: Instant) {
        self.networks.refresh(true);
        let mut names: Vec<_> = self
            .networks
            .keys()
            .filter(|name| platform::is_physical_network(name))
            .cloned()
            .collect();
        self.frame.network.physical = !names.is_empty();
        if names.is_empty() {
            names.extend(
                platform::default_network().filter(|name| self.networks.contains_key(name)),
            );
        }
        names.sort();
        let counters = names
            .iter()
            .map(|name| {
                let data = &self.networks[name];
                (
                    name.clone(),
                    BytePair {
                        rx: data.total_received(),
                        tx: data.total_transmitted(),
                    },
                )
            })
            .collect();

        let steps = elapsed_steps(self.network_counters.at, now, 1).max(1);
        let (rate, total) = self.network_counters.update(counters, now);
        let net = &mut self.frame.network;
        net.rate = rate.map(|next| match net.rate {
            Some(last) if steps < 3 => Rates {
                rx: 0.35 * next.rx + 0.65 * last.rx,
                tx: 0.35 * next.tx + 0.65 * last.tx,
            },
            _ => next,
        });
        if let Some(rate) = net.rate {
            net.peak.rx = net.peak.rx.max(rate.rx);
            net.peak.tx = net.peak.tx.max(rate.tx);
        }
        net.interfaces = names;
        net.total = total;
        net.session = self.network_counters.session;
        push_history(&mut net.history, net.rate, steps, 180);
    }

    fn refresh_devices(&mut self, now: Instant) {
        let Extras {
            battery,
            sensors,
            fans_rpm,
            cpu_watts,
            thermal_state,
            disk_counters,
        } = platform::extras();
        self.frame.battery = battery;
        self.frame.thermal = Thermal {
            fans_rpm,
            cpu_watts,
            state: thermal_state,
            ..Thermal::read(sensors)
        };
        self.frame.disk_rate = self.disk_counters.update(disk_counters, now).0;

        self.disks.refresh(true);
        self.frame.volumes = self
            .disks
            .iter()
            .filter_map(|disk| {
                let total = disk.total_space();
                (total > 0).then(|| {
                    let mount = disk.mount_point().to_string_lossy().into_owned();
                    let name = disk.name().to_string_lossy();
                    Volume {
                        name: if name.is_empty() {
                            mount.clone()
                        } else {
                            name.into_owned()
                        },
                        mount,
                        free: disk.available_space().min(total),
                        total,
                    }
                })
            })
            .collect();
        self.frame
            .volumes
            .sort_unstable_by(|a, b| a.mount.cmp(&b.mount));
    }

    fn refresh_processes(&mut self) {
        self.system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory(),
        );
        let threads = self.frame.threads.max(1) as f32;
        let mut groups: HashMap<String, Process> = HashMap::new();
        for process in self.system.processes().values() {
            let name = process.name().to_string_lossy();
            let group = groups.entry(name.to_string()).or_insert_with(|| Process {
                name: name.into_owned(),
                ..Process::default()
            });
            group.cpu += process.cpu_usage() / threads;
            group.ram = group.ram.saturating_add(process.memory());
        }
        let mut ranks: Vec<_> = groups.into_values().collect();
        ranks.sort_unstable_by(|a, b| b.cpu.total_cmp(&a.cpu).then_with(|| a.name.cmp(&b.name)));
        self.frame.top_cpu = ranks
            .iter()
            .filter(|p| p.cpu >= 0.1)
            .take(5)
            .cloned()
            .collect();
        ranks.sort_unstable_by(|a, b| b.ram.cmp(&a.ram).then_with(|| a.name.cmp(&b.name)));
        self.frame.top_ram = ranks.into_iter().filter(|p| p.ram > 0).take(5).collect();
    }
}

fn elapsed_steps(previous: Option<Instant>, now: Instant, seconds: u64) -> usize {
    previous.map_or(1, |at| {
        (now.duration_since(at).as_secs() / seconds) as usize
    })
}

fn push_history<T>(
    history: &mut VecDeque<Option<T>>,
    point: Option<T>,
    steps: usize,
    limit: usize,
) {
    let steps = steps.min(limit);
    history.drain(..(history.len() + steps).saturating_sub(limit));
    history.extend((1..steps).map(|_| None));
    history.push_back(point);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temp_uses_package_and_rejects_headroom_even_when_mixed_with_cool_sensors() {
        let sensors = [
            ("CPU Package", 95.0),
            ("Core Max", 93.0),
            ("Core #1 Distance to TjMax", 5.0),
            ("SSD", 45.0),
        ]
        .into_iter()
        .map(|(name, celsius)| Sensor {
            name: name.into(),
            celsius,
        })
        .collect();
        let sample = Thermal::read(sensors);
        assert_eq!(sample.cpu_celsius, Some(95.0));
        assert_eq!(sample.min, Some(45.0));
        assert_eq!(sample.sensors.len(), 3);
    }

    #[test]
    fn no_cpu_sensor_does_not_turn_gpu_or_cpu_proximity_into_cpu_package() {
        let sample = Thermal::read(vec![
            Sensor {
                name: "GPU MTR Temp Sensor 0".into(),
                celsius: 94.0,
            },
            Sensor {
                name: "CPU Proximity".into(),
                celsius: 71.0,
            },
        ]);
        assert_eq!(sample.cpu_celsius, None);
        assert_eq!(sample.max, Some(94.0));
    }

    #[test]
    fn switches_and_counter_resets_do_not_create_traffic_spikes() {
        let mut counters = Counters::default();
        let at = Instant::now();
        let sample = |name: &str, rx, tx| vec![(name.into(), BytePair { rx, tx })];
        assert!(counters.update(sample("en0", 10, 20), at).0.is_none());
        assert_eq!(
            counters
                .update(sample("en0", 50, 60), at + Duration::from_secs(1))
                .0
                .unwrap()
                .tx,
            40.0
        );
        assert!(
            counters
                .update(sample("en1", 9000, 8000), at + Duration::from_secs(2))
                .0
                .is_none()
        );
        assert!(
            counters
                .update(sample("en1", 0, 0), at + Duration::from_secs(3))
                .0
                .is_none()
        );
        assert!(
            counters
                .update(
                    sample("en1", 100_000, 200_000),
                    at + Duration::from_secs(30)
                )
                .0
                .is_none()
        );
        assert_eq!(counters.session.rx, 40);
    }

    #[test]
    fn trend_records_gaps_and_limits_its_length() {
        let mut history = VecDeque::from([Some(60)]);
        push_history(&mut history, Some(77), 2, 3);
        assert_eq!(history, [Some(60), None, Some(77)]);
        push_history(&mut history, Some(80), 600, 3);
        assert_eq!(history, [None, None, Some(80)]);
    }
}
