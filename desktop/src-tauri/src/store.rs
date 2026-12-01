use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use chrono::Local;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::{metrics::Frame, weather::Place};

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Full,
    Bar,
    Tray,
    Panel,
}

#[derive(Clone, Copy, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Id,
    En,
}

impl Language {
    pub fn text<'a>(self, id: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Id => id,
            Self::En => en,
        }
    }
}

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Tactical,
    Terminal,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub mode: Mode,
    pub language: Language,
    pub theme: Theme,
    pub keep_bar_on_top: bool,
    pub network_location: bool,
    pub city: Option<Place>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            mode: Mode::Full,
            language: Language::Id,
            theme: Theme::Tactical,
            keep_bar_on_top: true,
            network_location: false,
            city: None,
        }
    }
}

pub fn load<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

pub fn save(path: &Path, data: &impl Serialize) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = path.with_extension("tmp");
    fs::write(&temp, serde_json::to_vec(data)?)?;
    fs::rename(temp, path)
}

pub fn history_dir(data: &Path) -> io::Result<PathBuf> {
    let path = data.join("history");
    fs::create_dir_all(&path)?;
    Ok(path)
}

pub fn log_sample(data: &Path, frame: &Frame) -> io::Result<()> {
    let time = Local::now();
    let path = history_dir(data)?.join(format!("history-{}.csv", time.format("%Y-%m")));
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    if file.metadata()?.len() == 0 {
        writeln!(
            file,
            "waktu;temp_avg;temp_min;temp_max;cpu_pct;ram_pct;batt_pct;batt_w;top_cpu;temp_cpu"
        )?;
    }
    let number = |value: Option<f64>| value.map(|x| format!("{x:.1}")).unwrap_or_default();
    let ram = (frame.ram_total > 0).then(|| 100.0 * frame.ram_used as f64 / frame.ram_total as f64);
    let process = frame
        .top_cpu
        .first()
        .map(|p| csv_cell(&p.name))
        .unwrap_or_default();
    writeln!(
        file,
        "{};{};{};{};{};{};{};{};{};{}",
        time.format("%Y-%m-%d %H:%M:%S"),
        number(frame.thermal.average),
        number(frame.thermal.min),
        number(frame.thermal.max),
        number(frame.cpu.map(f64::from)),
        number(ram),
        number(frame.battery.as_ref().and_then(|b| b.percent)),
        number(frame.battery.as_ref().and_then(|b| b.watts)),
        process,
        number(frame.thermal.cpu_celsius),
    )
}

fn csv_cell(value: &str) -> String {
    let clean = value.replace(['\r', '\n', '\t'], " ");
    let prefix = if clean.trim_start().starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{prefix}{}\"", clean.replace('"', "\"\""))
}

pub fn log_alert(data: &Path, kind: &str, value: f64) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(history_dir(data)?.join("alerts.log"))?;
    writeln!(
        file,
        "{} [{kind}] {value:.1}",
        Local::now().format("%Y-%m-%d %H:%M:%S")
    )
}
