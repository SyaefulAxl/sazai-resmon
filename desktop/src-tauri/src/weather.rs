use std::time::Duration;

use chrono::Local;
use serde::{Deserialize, Serialize};
use ureq::Agent;

use crate::store::{Language, Preferences};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct Place {
    pub label: String,
    pub latitude: f64,
    pub longitude: f64,
}

impl Place {
    pub fn valid(&self) -> bool {
        (-90.0..=90.0).contains(&self.latitude)
            && (-180.0..=180.0).contains(&self.longitude)
            && !self.label.trim().is_empty()
            && self.label.chars().count() <= 160
    }
}

fn default_place() -> Place {
    Place {
        label: "Sukajadi, Bandung".into(),
        latitude: -6.889,
        longitude: 107.595,
    }
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Forecast {
    pub place: Place,
    pub updated: String,
    pub current: Current,
    pub low: Option<f64>,
    pub high: Option<f64>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct Current {
    pub temperature_2m: f64,
    pub relative_humidity_2m: f64,
    pub apparent_temperature: f64,
    pub weather_code: u16,
    pub wind_speed_10m: f64,
}

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Weather {
    pub city: Option<Place>,
    #[serde(default)]
    pub network_location: bool,
    pub forecast: Option<Forecast>,
    pub public_ip: Option<String>,
    pub isp: Option<String>,
    pub offline: bool,
}

#[derive(Deserialize)]
struct GeoResults {
    #[serde(default)]
    results: Vec<GeoResult>,
}

#[derive(Deserialize)]
struct GeoResult {
    name: String,
    admin1: Option<String>,
    country: Option<String>,
    latitude: f64,
    longitude: f64,
}

pub fn client() -> Agent {
    Agent::from(
        Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(8)))
            .max_redirects(0)
            .build(),
    )
}

pub fn search(agent: &Agent, query: &str, language: Language) -> Result<Vec<Place>, ureq::Error> {
    let results: GeoResults = agent
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query("name", query)
        .query("count", "6")
        .query("language", language.text("id", "en"))
        .call()?
        .body_mut()
        .read_json()?;
    Ok(results
        .results
        .into_iter()
        .map(|item| {
            let mut location = vec![item.name];
            location.extend(item.admin1);
            location.extend(item.country);
            location.dedup();
            Place {
                label: location.join(", "),
                latitude: item.latitude,
                longitude: item.longitude,
            }
        })
        .filter(Place::valid)
        .collect())
}

#[derive(Deserialize)]
struct IpInfo {
    success: Option<bool>,
    ip: Option<String>,
    city: Option<String>,
    region: Option<String>,
    latitude: Option<f64>,
    longitude: Option<f64>,
    connection: Option<Connection>,
}

#[derive(Deserialize)]
struct Connection {
    isp: Option<String>,
}

#[derive(Deserialize)]
struct ForecastResponse {
    current: Current,
    daily: Daily,
}

#[derive(Deserialize)]
struct Daily {
    temperature_2m_min: Vec<Option<f64>>,
    temperature_2m_max: Vec<Option<f64>>,
}

fn get_forecast(agent: &Agent, place: Place) -> Result<Forecast, ureq::Error> {
    let result: ForecastResponse = agent
        .get("https://api.open-meteo.com/v1/forecast")
        .query("latitude", format!("{:.3}", place.latitude))
        .query("longitude", format!("{:.3}", place.longitude))
        .query(
            "current",
            "temperature_2m,relative_humidity_2m,apparent_temperature,weather_code,wind_speed_10m",
        )
        .query("daily", "temperature_2m_min,temperature_2m_max")
        .query("timezone", "auto")
        .query("forecast_days", "1")
        .call()?
        .body_mut()
        .read_json()?;
    Ok(Forecast {
        place,
        updated: Local::now().to_rfc3339(),
        current: result.current,
        low: result.daily.temperature_2m_min.first().copied().flatten(),
        high: result.daily.temperature_2m_max.first().copied().flatten(),
    })
}

pub fn refresh(agent: &Agent, options: &Preferences, old: &Weather) -> Weather {
    let ip = if options.network_location {
        agent
            .get("https://ipwho.is/")
            .call()
            .and_then(|mut response| response.body_mut().read_json::<IpInfo>())
            .ok()
            .filter(|result| result.success == Some(true))
    } else {
        None
    };
    let by_ip = ip.as_ref().and_then(|info| {
        let place = Place {
            label: info
                .city
                .clone()
                .filter(|s| !s.trim().is_empty())
                .or_else(|| info.region.clone())?,
            latitude: info.latitude?,
            longitude: info.longitude?,
        };
        place.valid().then_some(place)
    });
    let place = options
        .city
        .clone()
        .filter(Place::valid)
        .or(by_ip)
        .unwrap_or_else(default_place);
    let forecast = get_forecast(agent, place.clone());
    let offline = forecast.is_err();
    let forecast = forecast
        .ok()
        .or_else(|| old.forecast.clone().filter(|cached| cached.place == place));
    Weather {
        city: options.city.clone(),
        network_location: options.network_location,
        forecast,
        public_ip: ip
            .as_ref()
            .and_then(|i| i.ip.clone())
            .filter(|s| s.parse::<std::net::IpAddr>().is_ok()),
        isp: ip.and_then(|i| i.connection).and_then(|c| c.isp),
        offline,
    }
}
