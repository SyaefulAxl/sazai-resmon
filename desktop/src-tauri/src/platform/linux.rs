use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use super::{Battery, BatteryState, BytePair, Controller, Extras, Hardware, Sensor};

fn entries(path: impl AsRef<Path>) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
}

fn text(path: &Path, name: &str) -> Option<String> {
    let value = fs::read_to_string(path.join(name)).ok()?.trim().to_owned();
    (!value.is_empty()).then_some(value)
}

fn read_num<T: std::str::FromStr>(path: &Path, name: &str) -> Option<T> {
    text(path, name)?.parse().ok()
}

fn file_name(path: &Path) -> &str {
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("")
}

pub fn is_physical_network(name: &str) -> bool {
    Path::new("/sys/class/net")
        .join(name)
        .join("device")
        .exists()
}

pub fn default_network() -> Option<String> {
    let routes = fs::read_to_string("/proc/net/route").ok()?;
    routes
        .lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            let flags = u32::from_str_radix(fields.get(3)?, 16).ok()?;
            if fields[1] != "00000000" || fields.first() == Some(&"lo") || flags & 1 == 0 {
                return None;
            }
            Some((fields.get(6)?.parse::<u32>().ok()?, fields[0]))
        })
        .min()
        .map(|(_, name)| name.to_owned())
}

fn battery() -> Option<Battery> {
    let root = Path::new("/sys/class/power_supply");
    let path = entries(root)
        .filter(|path| {
            text(path, "type").as_deref() == Some("Battery")
                && text(path, "scope").as_deref() != Some("Device")
                && read_num::<u8>(path, "present") != Some(0)
        })
        .min()?;

    let status = match text(&path, "status").as_deref() {
        Some("Charging") => BatteryState::Charging,
        Some("Discharging") => BatteryState::Discharging,
        Some("Full") => BatteryState::Full,
        Some("Not charging")
            if entries(root).any(|source| read_num::<u8>(&source, "online") == Some(1)) =>
        {
            BatteryState::Plugged
        }
        _ => BatteryState::Unknown,
    };
    let num = |file: &str| read_num::<f64>(&path, file).filter(|value| value.is_finite());
    let volts = num("voltage_now").filter(|v| *v > 0.0).map(|v| v / 1e6);
    let design_volts = num("voltage_min_design")
        .filter(|v| *v > 0.0)
        .map(|v| v / 1e6)
        .or(volts);
    let energy = |measure: &str| {
        num(&format!("energy_{measure}"))
            .map(|value| value / 1e3)
            .or_else(|| {
                num(&format!("charge_{measure}"))
                    .zip(design_volts)
                    .map(|(charge, v)| charge / 1e3 * v)
            })
            .filter(|value| *value >= 0.0)
    };
    let energy_mwh = energy("now");
    let full_mwh = energy("full").filter(|v| *v > 0.0);
    let design_mwh = energy("full_design").filter(|v| *v > 0.0);
    let health = full_mwh
        .zip(design_mwh)
        .map(|(full, design)| 100.0 * full / design)
        .or_else(|| {
            num("charge_full")
                .zip(num("charge_full_design"))
                .and_then(|(full, design)| {
                    (full > 0.0 && design > 0.0).then_some(100.0 * full / design)
                })
        });
    let rate = num("power_now").map(|value| value.abs() / 1e6).or_else(|| {
        num("current_now")
            .zip(volts)
            .map(|(current, v)| current.abs() / 1e6 * v)
    });
    let watts = match status {
        BatteryState::Charging => rate,
        BatteryState::Discharging => rate.map(|v| -v),
        _ => rate.filter(|v| *v == 0.0),
    };
    let remaining_seconds = match status {
        BatteryState::Charging => read_num::<u64>(&path, "time_to_full_now"),
        BatteryState::Discharging => read_num::<u64>(&path, "time_to_empty_now"),
        _ => None,
    }
    .filter(|since| (1..=172_800).contains(since));
    let mut battery = Battery {
        status,
        percent: num("capacity")
            .filter(|p| (0.0..=100.0).contains(p))
            .or_else(|| {
                energy_mwh
                    .zip(full_mwh)
                    .map(|(now, full)| (100.0 * now / full).clamp(0.0, 100.0))
            }),
        watts,
        volts,
        energy_mwh,
        full_mwh,
        design_mwh,
        health,
        cycles: read_num(&path, "cycle_count"),
        remaining_seconds,
    };
    battery.estimate();
    Some(battery)
}

pub fn extras() -> Extras {
    let mut sample = Extras {
        battery: battery(),
        disk_counters: disk_counters(),
        ..Extras::default()
    };
    for folder in entries("/sys/class/hwmon") {
        let Some(chip) = text(&folder, "name") else {
            continue;
        };
        for file in entries(&folder) {
            let name = file_name(&file);
            let Some(channel) = name.strip_suffix("_input") else {
                continue;
            };
            if channel.starts_with("temp") {
                if let Some(celsius) =
                    read_num::<i32>(&folder, name).map(|value| f64::from(value) / 1000.0)
                {
                    let label = text(&folder, &format!("{channel}_label"))
                        .unwrap_or_else(|| channel.into());
                    let device = text(&folder, "device/model").unwrap_or_default();
                    let name = format!("{chip} {label} {device}").trim_end().to_owned();
                    sample.sensors.push(Sensor { name, celsius });
                }
            } else if channel.starts_with("fan") {
                sample.fans_rpm.extend(read_num::<u32>(&folder, name));
            } else if channel.starts_with("power")
                && matches!(chip.as_str(), "coretemp" | "zenpower" | "fam15h_power")
                && let Some(power) = read_num::<u64>(&folder, name)
            {
                let watts = power as f64 / 1e6;
                sample.cpu_watts = Some(sample.cpu_watts.unwrap_or_default().max(watts));
            }
        }
    }
    // Some laptops and ARM boards expose CPU temperature only as a thermal zone.
    for path in
        entries("/sys/class/thermal").filter(|path| file_name(path).starts_with("thermal_zone"))
    {
        if let (Some(name), Some(value)) = (text(&path, "type"), read_num::<i32>(&path, "temp"))
            && !sample.sensors.iter().any(|sensor| sensor.name == name)
        {
            sample.sensors.push(Sensor {
                name,
                celsius: f64::from(value) / 1000.0,
            });
        }
    }
    sample
}

fn disk_counters() -> Vec<(String, BytePair)> {
    let Ok(stats) = fs::read_to_string("/proc/diskstats") else {
        return Vec::new();
    };
    stats
        .lines()
        .filter_map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            let name = *fields.get(2)?;
            // Whole devices only: adding partitions would count the same I/O twice.
            if !Path::new("/sys/block").join(name).join("device").exists() {
                return None;
            }
            let sectors_to_bytes =
                |n: usize| Some(fields.get(n)?.parse::<u64>().ok()?.saturating_mul(512));
            Some((
                name.into(),
                BytePair {
                    rx: sectors_to_bytes(5)?,
                    tx: sectors_to_bytes(9)?,
                },
            ))
        })
        .collect()
}

fn pci_names() -> HashMap<String, String> {
    let output = Command::new("lspci")
        .arg("-Dvmm")
        .output()
        .ok()
        .filter(|out| out.status.success());
    let Some(output) = output else {
        return HashMap::new();
    };
    let output = String::from_utf8_lossy(&output.stdout);
    output
        .split("\n\n")
        .filter_map(|section| {
            let fields: HashMap<_, _> = section
                .lines()
                .filter_map(|line| line.split_once(":\t"))
                .collect();
            let name = format!("{} {}", fields.get("Vendor")?, fields.get("Device")?);
            Some((fields.get("Slot")?.to_string(), name))
        })
        .collect()
}

pub fn hardware(_: &str) -> Hardware {
    let names = pci_names();
    let controller = |folder: PathBuf| {
        let device = folder.join("device");
        let real_path = fs::canonicalize(&device).ok()?;
        let name = names.get(file_name(&real_path)).cloned().or_else(|| {
            let vendor = text(&device, "vendor");
            let model = text(&device, "device");
            let driver = fs::read_link(device.join("driver")).ok();
            let vendor = match vendor.as_deref() {
                Some("0x8086") => "Intel",
                Some("0x1002") => "AMD",
                Some("0x10de") => "NVIDIA",
                Some(other) => other,
                None => driver
                    .as_deref()
                    .map(file_name)
                    .unwrap_or(file_name(&folder)),
            };
            Some(
                format!("{vendor} {}", model.as_deref().unwrap_or(""))
                    .trim()
                    .to_owned(),
            )
        })?;
        let detail = read_num::<u64>(&device, "mem_info_vram_total")
            .filter(|v| *v > 0)
            .map(|v| format!("{:.1} GiB VRAM", v as f64 / 2f64.powi(30)));
        Some(Controller {
            name,
            detail,
            shared_memory: false,
        })
    };
    let devices = |root, prefix: &str| {
        let mut paths: Vec<_> = entries(root)
            .filter(|path| {
                file_name(path)
                    .strip_prefix(prefix)
                    .is_some_and(|suffix| suffix.parse::<u16>().is_ok())
            })
            .collect();
        paths.sort();
        paths.into_iter().filter_map(&controller).collect()
    };
    let dmi = Path::new("/sys/class/dmi/id");
    Hardware {
        model: text(dmi, "product_name")
            .filter(|s| s != "System Product Name")
            .or_else(|| {
                text(Path::new("/sys/firmware/devicetree/base"), "model")
                    .map(|model| model.trim_end_matches('\0').into())
            }),
        gpus: devices("/sys/class/drm", "card"),
        npus: devices("/sys/class/accel", "accel"),
    }
}
