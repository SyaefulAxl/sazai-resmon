use std::{io::Cursor, process::Command};

use objc2_foundation::{NSProcessInfo, NSProcessInfoThermalState};
use plist::{Dictionary, Value};
use sysinfo::Components;

use super::{Battery, BatteryState, BytePair, Controller, Extras, Hardware, Sensor};

pub fn is_physical_network(name: &str) -> bool {
    // enN is the native Ethernet/Wi-Fi family; exclude utun, peer-to-peer and bridges.
    name.strip_prefix("en")
        .is_some_and(|suffix| suffix.parse::<u16>().is_ok())
}

fn registry(class: &str) -> Vec<Dictionary> {
    let Ok(output) = Command::new("/usr/sbin/ioreg")
        .args(["-a", "-r", "-d", "1", "-c", class])
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    match Value::from_reader(Cursor::new(output.stdout)) {
        Ok(Value::Array(entries)) => entries
            .into_iter()
            .filter_map(Value::into_dictionary)
            .collect(),
        _ => Vec::new(),
    }
}

fn battery(entry: &Dictionary) -> Option<Battery> {
    let integer = |key| entry.get(key).and_then(Value::as_unsigned_integer);
    let flag = |key| entry.get(key).and_then(Value::as_boolean);
    let signed = |key| {
        entry.get(key).and_then(|value| {
            value
                .as_signed_integer()
                .or_else(|| value.as_unsigned_integer().map(|bits| bits as i64))
        })
    };
    let volts = integer("Voltage")
        .filter(|v| *v > 0 && *v < 30_000)
        .map(|v| v as f64 / 1000.0);
    let amps = signed("InstantAmperage")
        .or_else(|| signed("Amperage"))
        .filter(|i| (-50_000..=50_000).contains(i))
        .map(|i| i as f64 / 1000.0);
    let status = match (
        flag("IsCharging"),
        flag("ExternalConnected"),
        flag("FullyCharged"),
    ) {
        (Some(true), _, _) => BatteryState::Charging,
        (_, Some(false), _) => BatteryState::Discharging,
        (_, Some(true), _) if amps.is_some_and(|a| a < -0.05) => BatteryState::Discharging,
        (_, Some(true), Some(true)) => BatteryState::Full,
        (_, Some(true), _) => BatteryState::Plugged,
        _ => BatteryState::Unknown,
    };
    // On newer Macs Current/MaxCapacity are normalized to 100. Only use mAh
    // from the raw fields or older gauges reporting real capacities.
    let legacy_full = integer("MaxCapacity").filter(|full| *full > 100);
    let raw_now = integer("AppleRawCurrentCapacity")
        .or_else(|| legacy_full.and_then(|_| integer("CurrentCapacity")));
    let raw_full = integer("AppleRawMaxCapacity")
        .filter(|v| *v > 0)
        .or(legacy_full);
    let design = integer("DesignCapacity").filter(|v| *v > 100);
    let percent = integer("CurrentCapacity")
        .zip(integer("MaxCapacity").filter(|v| *v > 0))
        .or_else(|| raw_now.zip(raw_full))
        .map(|(current, full)| (100.0 * current as f64 / full as f64).clamp(0.0, 100.0));
    let mwh = |charge: Option<u64>| charge.zip(volts).map(|(v, volts)| v as f64 * volts);

    if flag("BatteryInstalled") == Some(false) || percent.is_none() && raw_full.is_none() {
        return None;
    }
    let minutes = match status {
        BatteryState::Discharging => integer("AvgTimeToEmpty"),
        BatteryState::Charging => integer("AvgTimeToFull"),
        _ => None,
    };
    let mut output = Battery {
        status,
        percent,
        watts: amps.zip(volts).map(|(current, voltage)| current * voltage),
        volts,
        energy_mwh: mwh(raw_now),
        full_mwh: mwh(raw_full),
        design_mwh: mwh(design),
        health: raw_full
            .zip(design)
            .map(|(full, design)| 100.0 * full as f64 / design as f64),
        cycles: integer("CycleCount"),
        remaining_seconds: minutes
            .filter(|v| (1..=2880).contains(v))
            .map(|minutes| minutes * 60),
    };
    output.estimate();
    Some(output)
}

pub fn extras() -> Extras {
    let entries = registry("AppleSmartBattery");
    let mut sensors: Vec<_> = Components::new_with_refreshed_list()
        .iter()
        .filter_map(|component| {
            Some(Sensor {
                name: component.label().to_owned(),
                celsius: f64::from(component.temperature()?),
            })
        })
        .collect();
    if let Some(temp) = entries
        .first()
        .and_then(|entry| entry.get("Temperature"))
        .and_then(Value::as_unsigned_integer)
        && !sensors
            .iter()
            .any(|s| s.name.to_ascii_lowercase().contains("battery"))
        && (1000..=7000).contains(&temp)
    {
        sensors.push(Sensor {
            name: "Battery".into(),
            celsius: temp as f64 / 100.0,
        });
    }
    let state = objc2::rc::autoreleasepool(|_| match NSProcessInfo::processInfo().thermalState() {
        NSProcessInfoThermalState::Nominal => Some("nominal"),
        NSProcessInfoThermalState::Fair => Some("fair"),
        NSProcessInfoThermalState::Serious => Some("serious"),
        NSProcessInfoThermalState::Critical => Some("critical"),
        _ => None,
    });
    let disk_counters = registry("IOBlockStorageDriver")
        .iter()
        .filter_map(|device| {
            let id = device
                .get("IORegistryEntryID")?
                .as_unsigned_integer()?
                .to_string();
            let stats = device.get("Statistics")?.as_dictionary()?;
            Some((
                id,
                BytePair {
                    rx: stats.get("Bytes (Read)")?.as_unsigned_integer()?,
                    tx: stats.get("Bytes (Write)")?.as_unsigned_integer()?,
                },
            ))
        })
        .collect();
    Extras {
        battery: entries.first().and_then(battery),
        sensors,
        thermal_state: state,
        disk_counters,
        ..Extras::default()
    }
}

pub fn hardware(cpu_brand: &str) -> Hardware {
    let output = Command::new("/usr/sbin/system_profiler")
        .args([
            "-json",
            "-timeout",
            "5",
            "SPHardwareDataType",
            "SPDisplaysDataType",
        ])
        .output();
    let data = output
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| serde_json::from_slice::<serde_json::Value>(&out.stdout).ok())
        .unwrap_or_default();
    let node = &data["SPHardwareDataType"][0];
    let apple_silicon = node["chip_type"]
        .as_str()
        .unwrap_or(cpu_brand)
        .starts_with("Apple")
        && !cpu_brand.contains("Virtual")
        && !node["machine_model"]
            .as_str()
            .unwrap_or("")
            .contains("Virtual");
    let model = node["machine_name"].as_str().map(str::to_owned);
    let displays = data["SPDisplaysDataType"].as_array();
    let gpus = displays
        .into_iter()
        .flatten()
        .filter_map(|gpu| {
            let name = gpu["sppci_model"]
                .as_str()
                .or_else(|| gpu["_name"].as_str())?;
            let detail = gpu["spdisplays_vram"]
                .as_str()
                .or_else(|| gpu["spdisplays_vram_shared"].as_str())
                .map(str::to_owned);
            Some(Controller {
                name: name.into(),
                detail,
                shared_memory: apple_silicon,
            })
        })
        .collect();
    let npus = apple_silicon
        .then(|| Controller {
            name: "Apple Neural Engine".into(),
            ..Controller::default()
        })
        .into_iter()
        .collect();
    Hardware { model, gpus, npus }
}
