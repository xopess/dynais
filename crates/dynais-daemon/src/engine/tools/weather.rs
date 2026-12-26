use super::*;
pub(super) type Point = (i32, i32);
const TTL: i64 = 1800;

pub(super) const PROVIDERS: &[&str] = &["open-meteo", "metno", "wttr"];
pub(super) const MAX_LOCATIONS: usize = 6;

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub(super) struct SavedLocation {
    pub point: Point,
    #[serde(default)]
    pub city: Option<String>,
}

pub(super) fn normalize_provider(raw: &str) -> String {
    if PROVIDERS.contains(&raw) {
        raw.to_owned()
    } else {
        "open-meteo".to_owned()
    }
}

pub(super) fn point(input: &str) -> Option<Point> {
    let (lat, lon) = input.split_once(',')?;
    let parse = |n: &str, max: f64| {
        n.trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.abs() <= max)
            .map(|n| (n * 100.).round() as i32)
    };
    Some((parse(lat, 90.)?, parse(lon, 180.)?))
}

fn default_is_day() -> bool {
    true
}

pub(super) fn weather_kind(code: u8) -> &'static str {
    match code {
        0 => "clear",
        1 | 2 => "partly",
        3 => "cloudy",
        45 | 48 => "fog",
        71..=77 | 85 | 86 => "snow",
        95.. => "storm",
        _ => "rain",
    }
}

fn weather_glyph(code: u8, is_day: bool) -> &'static str {
    match code {
        0 => if is_day { "☀" } else { "☾" },
        1 | 2 => if is_day { "⛅" } else { "☁" },
        3 => "☁",
        45 | 48 => "≋",
        71..=77 | 85 | 86 => "❄",
        95.. => "⚡",
        _ => "☂",
    }
}

fn metno_symbol_to_wmo(sym: &str) -> (u8, bool) {
    let is_day = !sym.ends_with("_night");
    let base = sym
        .trim_end_matches("_day")
        .trim_end_matches("_night")
        .trim_end_matches("_polartwilight");
    let code = if base.contains("thunder") {
        95
    } else if base.contains("snow") || base.contains("sleet") {
        73
    } else if base.contains("rain") || base.contains("drizzle") {
        61
    } else if base.contains("fog") {
        45
    } else if base.contains("partlycloudy") || base.contains("fair") {
        2
    } else if base.contains("cloudy") {
        3
    } else {
        0
    };
    (code, is_day)
}

fn wwo_to_wmo(code: u16) -> u8 {
    match code {
        113 => 0,
        116 => 2,
        119 | 122 => 3,
        143 | 248 | 260 => 45,
        200 | 386 | 389 | 392 | 395 => 95,
        179 | 182 | 185 | 227 | 230 | 323..=338 | 368..=371 | 374 | 377 => 73,
        _ => 61,
    }
}

#[derive(Serialize, Deserialize, Clone)]
struct DailyEntry {
    date: String,
    code: u8,
    max: i32,
    min: i32,
}

#[derive(Serialize, Deserialize, Clone)]
struct HourlyEntry {
    hour: String,
    code: u8,
    temp: i32,
    #[serde(default = "default_is_day")]
    is_day: bool,
}

#[derive(Serialize, Deserialize, Clone)]
struct Reading {
    point: Point,
    time: i64,
    temperature: i32,
    code: u8,
    #[serde(default = "default_is_day")]
    is_day: bool,
    #[serde(default)]
    apparent: Option<i32>,
    #[serde(default)]
    humidity: Option<u8>,
    #[serde(default)]
    wind: Option<u16>,
    #[serde(default)]
    daily: Vec<DailyEntry>,
    #[serde(default)]
    hourly: Vec<HourlyEntry>,
}

impl Reading {
    fn parse_open_meteo(at: Point, now: i64, data: &[u8]) -> Option<Self> {
        let data: Value = serde_json::from_slice(data).ok()?;
        let current = &data["current"];
        let temp = current["temperature_2m"]
            .as_f64()
            .filter(|x| (-100.0..=80.0).contains(x))?;
        let code = current["weather_code"].as_u64().filter(|n| *n < 100)? as u8;
        let is_day = current["is_day"].as_u64().is_none_or(|n| n != 0);
        let apparent = current["apparent_temperature"]
            .as_f64()
            .filter(|x| (-120.0..=90.0).contains(x))
            .map(|x| x.round() as i32);
        let humidity = current["relative_humidity_2m"]
            .as_f64()
            .filter(|x| (0.0..=100.0).contains(x))
            .map(|x| x.round() as u8);
        let wind = current["wind_speed_10m"]
            .as_f64()
            .filter(|x| (0.0..=500.0).contains(x))
            .map(|x| x.round() as u16);

        let mut daily = Vec::new();
        let d = &data["daily"];
        if let (Some(dates), Some(codes), Some(maxes), Some(mins)) = (
            d["time"].as_array(),
            d["weather_code"].as_array(),
            d["temperature_2m_max"].as_array(),
            d["temperature_2m_min"].as_array(),
        ) {
            for i in 0..dates.len().min(codes.len()).min(maxes.len()).min(mins.len()).min(5) {
                let Some(date) = dates[i].as_str().filter(|s| s.len() == 10) else {
                    continue;
                };
                let Some(c) = codes[i].as_u64().filter(|n| *n < 100) else {
                    continue;
                };
                let Some(hi) = maxes[i].as_f64().filter(|x| (-100.0..=80.0).contains(x)) else {
                    continue;
                };
                let Some(lo) = mins[i].as_f64().filter(|x| (-100.0..=80.0).contains(x)) else {
                    continue;
                };
                daily.push(DailyEntry {
                    date: date.to_owned(),
                    code: c as u8,
                    max: hi.round() as i32,
                    min: lo.round() as i32,
                });
            }
        }

        let mut hourly = Vec::new();
        let h = &data["hourly"];
        let cur_time = current["time"].as_str().unwrap_or("");
        if let (Some(times), Some(temps), Some(codes)) = (
            h["time"].as_array(),
            h["temperature_2m"].as_array(),
            h["weather_code"].as_array(),
        ) {
            let days = h["is_day"].as_array();
            let count = times.len().min(temps.len()).min(codes.len());
            let start = if cur_time.len() >= 13 {
                times
                    .iter()
                    .position(|t| t.as_str().is_some_and(|s| s >= cur_time))
                    .unwrap_or(0)
            } else {
                0
            };
            for i in start..count {
                if hourly.len() >= 6 {
                    break;
                }
                let Some(ts) = times[i].as_str().filter(|s| s.len() >= 16) else {
                    continue;
                };
                let Some(t) = temps[i].as_f64().filter(|x| (-100.0..=80.0).contains(x)) else {
                    continue;
                };
                let Some(c) = codes[i].as_u64().filter(|n| *n < 100) else {
                    continue;
                };
                let d_flag = days
                    .and_then(|arr| arr.get(i))
                    .and_then(|v| v.as_u64())
                    .is_none_or(|n| n != 0);
                hourly.push(HourlyEntry {
                    hour: ts[11..16].to_owned(),
                    code: c as u8,
                    temp: t.round() as i32,
                    is_day: d_flag,
                });
            }
        }

        Some(Self {
            point: at,
            time: now,
            temperature: temp.round() as i32,
            code,
            is_day,
            apparent,
            humidity,
            wind,
            daily,
            hourly,
        })
    }

    fn parse_metno(at: Point, now: i64, data: &[u8]) -> Option<Self> {
        let root: Value = serde_json::from_slice(data).ok()?;
        let series = root["properties"]["timeseries"].as_array()?;
        let first = series.first()?;
        let details = &first["data"]["instant"]["details"];
        let temp = details["air_temperature"]
            .as_f64()
            .filter(|x| (-100.0..=80.0).contains(x))?;
        let humidity = details["relative_humidity"]
            .as_f64()
            .filter(|x| (0.0..=100.0).contains(x))
            .map(|x| x.round() as u8);
        let wind = details["wind_speed"]
            .as_f64()
            .filter(|x| (0.0..=150.0).contains(x))
            .map(|x| (x * 3.6).round() as u16);
        let sym = first["data"]["next_1_hours"]["summary"]["symbol_code"]
            .as_str()
            .or_else(|| first["data"]["next_6_hours"]["summary"]["symbol_code"].as_str())
            .unwrap_or("clearsky_day");
        let (code, is_day) = metno_symbol_to_wmo(sym);

        let mut hourly = Vec::new();
        for item in series.iter().take(6) {
            let Some(ts) = item["time"].as_str().filter(|s| s.len() >= 16) else {
                continue;
            };
            let Some(t) = item["data"]["instant"]["details"]["air_temperature"]
                .as_f64()
                .filter(|x| (-100.0..=80.0).contains(x))
            else {
                continue;
            };
            let s = item["data"]["next_1_hours"]["summary"]["symbol_code"]
                .as_str()
                .or_else(|| item["data"]["next_6_hours"]["summary"]["symbol_code"].as_str())
                .unwrap_or(sym);
            let (hc, hd) = metno_symbol_to_wmo(s);
            hourly.push(HourlyEntry {
                hour: ts[11..16].to_owned(),
                code: hc,
                temp: t.round() as i32,
                is_day: hd,
            });
        }

        // Aggregate 5-day min/max & midday icon from timeseries
        let mut by_day: BTreeMap<String, (i32, i32, u8, bool)> = BTreeMap::new();
        for item in series {
            let Some(ts) = item["time"].as_str().filter(|s| s.len() >= 13) else {
                continue;
            };
            let date = ts[..10].to_owned();
            if !by_day.contains_key(&date) && by_day.len() >= 5 {
                break;
            }
            let Some(t) = item["data"]["instant"]["details"]["air_temperature"]
                .as_f64()
                .filter(|x| (-100.0..=80.0).contains(x))
                .map(|x| x.round() as i32)
            else {
                continue;
            };
            let hour = &ts[11..13];
            let s = item["data"]["next_6_hours"]["summary"]["symbol_code"]
                .as_str()
                .or_else(|| item["data"]["next_1_hours"]["summary"]["symbol_code"].as_str());
            let entry = by_day
                .entry(date)
                .or_insert_with(|| (t, t, s.map_or(code, |x| metno_symbol_to_wmo(x).0), false));
            if t < entry.0 {
                entry.0 = t;
            }
            if t > entry.1 {
                entry.1 = t;
            }
            if !entry.3 && (hour == "12" || hour == "09" || hour == "15") {
                if let Some(sym_s) = s {
                    entry.2 = metno_symbol_to_wmo(sym_s).0;
                    entry.3 = true;
                }
            }
        }

        let daily = by_day
            .into_iter()
            .take(5)
            .map(|(date, (min, max, c, _))| DailyEntry {
                date,
                code: c,
                max,
                min,
            })
            .collect();

        Some(Self {
            point: at,
            time: now,
            temperature: temp.round() as i32,
            code,
            is_day,
            apparent: None,
            humidity,
            wind,
            daily,
            hourly,
        })
    }

    fn parse_wttr(at: Point, now: i64, data: &[u8]) -> Option<Self> {
        let root: Value = serde_json::from_slice(data).ok()?;
        let cur = root["current_condition"].as_array()?.first()?;
        let parse_f = |k: &str| cur[k].as_str()?.trim().parse::<f64>().ok();
        let temp = parse_f("temp_C").filter(|x| (-100.0..=80.0).contains(x))?;
        let apparent = parse_f("FeelsLikeC")
            .filter(|x| (-120.0..=90.0).contains(x))
            .map(|x| x.round() as i32);
        let humidity = parse_f("humidity")
            .filter(|x| (0.0..=100.0).contains(x))
            .map(|x| x.round() as u8);
        let wind = parse_f("windspeedKmph")
            .filter(|x| (0.0..=500.0).contains(x))
            .map(|x| x.round() as u16);
        let wwo = cur["weatherCode"]
            .as_str()
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(113);
        let code = wwo_to_wmo(wwo);
        let (_, _, _, cur_hour, _, _, _) = local_now_parts();
        let is_day = (6..20).contains(&cur_hour);

        let mut daily = Vec::new();
        let mut hourly = Vec::new();
        if let Some(days) = root["weather"].as_array() {
            for (day_idx, day) in days.iter().take(5).enumerate() {
                let Some(date) = day["date"].as_str().filter(|s| s.len() == 10) else {
                    continue;
                };
                let Some(max) = day["maxtempC"]
                    .as_str()
                    .and_then(|s| s.parse::<f64>().ok())
                    .filter(|x| (-100.0..=80.0).contains(x))
                    .map(|x| x.round() as i32)
                else {
                    continue;
                };
                let Some(min) = day["mintempC"]
                    .as_str()
                    .and_then(|s| s.parse::<f64>().ok())
                    .filter(|x| (-100.0..=80.0).contains(x))
                    .map(|x| x.round() as i32)
                else {
                    continue;
                };
                let d_code = day["hourly"]
                    .as_array()
                    .and_then(|h| h.get(4).or_else(|| h.first()))
                    .and_then(|h| h["weatherCode"].as_str())
                    .and_then(|s| s.parse::<u16>().ok())
                    .map_or(code, wwo_to_wmo);
                daily.push(DailyEntry {
                    date: date.to_owned(),
                    code: d_code,
                    max,
                    min,
                });
                if day_idx < 2 {
                    if let Some(slots) = day["hourly"].as_array() {
                        for slot in slots {
                            if hourly.len() >= 6 {
                                break;
                            }
                            let hh = slot["time"]
                                .as_str()
                                .and_then(|s| s.parse::<u32>().ok())
                                .map(|n| n / 100)
                                .unwrap_or(0);
                            if day_idx == 0 && hh < cur_hour {
                                continue;
                            }
                            let Some(ht) = slot["tempC"]
                                .as_str()
                                .and_then(|s| s.parse::<f64>().ok())
                                .filter(|x| (-100.0..=80.0).contains(x))
                            else {
                                continue;
                            };
                            let hc = slot["weatherCode"]
                                .as_str()
                                .and_then(|s| s.parse::<u16>().ok())
                                .map_or(code, wwo_to_wmo);
                            hourly.push(HourlyEntry {
                                hour: format!("{hh:02}:00"),
                                code: hc,
                                temp: ht.round() as i32,
                                is_day: (6..20).contains(&hh),
                            });
                        }
                    }
                }
            }
        }

        Some(Self {
            point: at,
            time: now,
            temperature: temp.round() as i32,
            code,
            is_day,
            apparent,
            humidity,
            wind,
            daily,
            hourly,
        })
    }

    fn label(&self) -> String {
        format!("{} {}°", weather_glyph(self.code, self.is_day), self.temperature)
    }
}

fn reading_daily_json(r: &Reading) -> Vec<Value> {
    r.daily
        .iter()
        .map(|d| {
            json!({
                "date": d.date,
                "code": d.code,
                "kind": weather_kind(d.code),
                "glyph": weather_glyph(d.code, true),
                "max": d.max,
                "min": d.min,
            })
        })
        .collect()
}

fn reading_hourly_json(r: &Reading) -> Vec<Value> {
    r.hourly
        .iter()
        .map(|h| {
            json!({
                "hour": h.hour,
                "code": h.code,
                "kind": weather_kind(h.code),
                "glyph": weather_glyph(h.code, h.is_day),
                "temp": h.temp,
                "isDay": h.is_day,
            })
        })
        .collect()
}

#[derive(Default)]
pub(super) struct Weather {
    locations: Vec<SavedLocation>,
    active: usize,
    provider: String,
    readings: BTreeMap<Point, Reading>,
    next_fetch: BTreeMap<Point, i64>,
    busy: Option<Point>,
    failed: bool,
    searching: bool,
    search_failed: bool,
    search_gen: u64,
    results: Vec<Value>,
}

impl Weather {
    pub fn empty(locations: Vec<SavedLocation>, active: usize, provider: String) -> Self {
        let active = if locations.is_empty() {
            0
        } else {
            active.min(locations.len() - 1)
        };
        Self {
            locations,
            active,
            provider: normalize_provider(&provider),
            ..Self::default()
        }
    }

    pub fn sync_locations(&mut self, locations: Vec<SavedLocation>, active: usize, provider: &str, clear_cache: bool) {
        let norm = normalize_provider(provider);
        self.locations = locations;
        self.active = if self.locations.is_empty() {
            0
        } else {
            active.min(self.locations.len() - 1)
        };
        if clear_cache || self.provider != norm {
            self.provider = norm;
            self.readings.clear();
            self.next_fetch.clear();
            self.busy = None;
        } else {
            let valid: Vec<Point> = self.locations.iter().map(|l| l.point).collect();
            self.readings.retain(|k, _| valid.contains(k));
            self.next_fetch.retain(|k, _| valid.contains(k));
        }
        self.failed = false;
    }

    pub fn force_refresh(&mut self) {
        self.next_fetch.clear();
    }

    pub fn load(locations: Vec<SavedLocation>, active: usize, provider: &str) -> Self {
        let provider = normalize_provider(provider);
        let locations: Vec<SavedLocation> = locations
            .into_iter()
            .filter(|l| l.point.0.unsigned_abs() <= 9000 && l.point.1.unsigned_abs() <= 18000)
            .take(MAX_LOCATIONS)
            .collect();
        if locations.is_empty() {
            return Self::empty(Vec::new(), 0, provider);
        }
        let now = notification_now();
        let mut readings = BTreeMap::new();
        let mut next_fetch = BTreeMap::new();
        // Support both new Vec<Reading> cache and legacy single Reading cache
        let cache_path = cache_dir().join("weather.json");
        let cached: Vec<Reading> = read_private::<Vec<Reading>>(&cache_path, 65536)
            .filter(|v| !v.is_empty())
            .or_else(|| {
                read_private::<Option<Reading>>(&cache_path, 16384)
                    .flatten()
                    .map(|r| vec![r])
            })
            .unwrap_or_default();
        for r in cached {
            if locations.iter().any(|l| l.point == r.point)
                && (now - 86400..=now).contains(&r.time)
                && (-100..=80).contains(&r.temperature)
            {
                let next = if !r.daily.is_empty() && !r.hourly.is_empty() {
                    r.time + TTL
                } else {
                    0
                };
                next_fetch.insert(r.point, next);
                readings.insert(r.point, r);
            }
        }
        let mut w = Self::empty(locations, active, provider);
        w.readings = readings;
        w.next_fetch = next_fetch;
        w
    }

    fn active_location(&self) -> Option<&SavedLocation> {
        self.locations.get(self.active).or_else(|| self.locations.first())
    }

    fn save_cache(&self) {
        let list: Vec<Reading> = self.readings.values().cloned().collect();
        let _ = fs::create_dir_all(cache_dir());
        write_private(&cache_dir().join("weather.json"), &list);
    }

    pub fn view(&self, show_in_island: bool) -> Value {
        let active_loc = self.active_location();
        let active_reading = active_loc.and_then(|l| self.readings.get(&l.point));
        let daily = active_reading.map(reading_daily_json).unwrap_or_default();
        let hourly = active_reading.map(reading_hourly_json).unwrap_or_default();
        let locs: Vec<Value> = self
            .locations
            .iter()
            .enumerate()
            .map(|(idx, loc)| {
                let r = self.readings.get(&loc.point);
                json!({
                    "index": idx,
                    "point": format!("{:.2},{:.2}", loc.point.0 as f64 / 100., loc.point.1 as f64 / 100.),
                    "city": loc.city.as_deref().unwrap_or(""),
                    "temp": r.map(|x| x.temperature),
                    "apparent": r.and_then(|x| x.apparent),
                    "humidity": r.and_then(|x| x.humidity),
                    "wind": r.and_then(|x| x.wind),
                    "code": r.map(|x| x.code),
                    "isDay": r.is_none_or(|x| x.is_day),
                    "kind": r.map(|x| weather_kind(x.code)).unwrap_or("clear"),
                    "glyph": r.map(|x| weather_glyph(x.code, x.is_day)).unwrap_or("☀"),
                    "daily": r.map(reading_daily_json).unwrap_or_default(),
                    "hourly": r.map(reading_hourly_json).unwrap_or_default(),
                    "time": r.map(|x| x.time),
                    "busy": self.busy == Some(loc.point),
                })
            })
            .collect();
        json!({
            "label": active_reading.map(Reading::label).unwrap_or_default(),
            "city": active_loc.and_then(|l| l.city.as_deref()).unwrap_or(""),
            "point": active_loc.map(|l| format!("{:.2},{:.2}", l.point.0 as f64 / 100., l.point.1 as f64 / 100.)).unwrap_or_default(),
            "provider": if self.provider.is_empty() { "open-meteo" } else { self.provider.as_str() },
            "showInIsland": show_in_island,
            "busy": self.busy.is_some(),
            "failed": self.failed,
            "time": active_reading.map(|r| r.time),
            "temp": active_reading.map(|r| r.temperature),
            "apparent": active_reading.and_then(|r| r.apparent),
            "humidity": active_reading.and_then(|r| r.humidity),
            "wind": active_reading.and_then(|r| r.wind),
            "code": active_reading.map(|r| r.code),
            "isDay": active_reading.is_none_or(|r| r.is_day),
            "kind": active_reading.map(|r| weather_kind(r.code)).unwrap_or("clear"),
            "glyph": active_reading.map(|r| weather_glyph(r.code, r.is_day)).unwrap_or("☀"),
            "daily": daily,
            "hourly": hourly,
            "activeIndex": self.active,
            "locations": locs,
            "searching": self.searching,
            "searchFailed": self.search_failed,
            "results": self.results,
        })
    }
}

fn fold_tr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            'İ' | 'I' | 'ı' | 'i' => out.push('i'),
            'Ş' | 'ş' => out.push('s'),
            'Ğ' | 'ğ' => out.push('g'),
            'Ü' | 'ü' => out.push('u'),
            'Ö' | 'ö' => out.push('o'),
            'Ç' | 'ç' => out.push('c'),
            c => {
                for lc in c.to_lowercase() {
                    out.push(lc);
                }
            }
        }
    }
    out
}

// All 81 Turkish provinces + major Turkish districts & major world cities for 0ms instant autocomplete
#[rustfmt::skip]
const LOCAL_CITIES: &[(&str, f64, f64)] = &[
    ("Adana, Türkiye", 37.00, 35.32), ("Adıyaman, Türkiye", 37.76, 38.28), ("Afyonkarahisar, Türkiye", 38.75, 30.54),
    ("Ağrı, Türkiye", 39.72, 43.05), ("Aksaray, Türkiye", 38.37, 34.03), ("Amasya, Türkiye", 40.65, 35.83),
    ("Ankara, Türkiye", 39.93, 32.86), ("Antalya, Türkiye", 36.90, 30.71), ("Ardahan, Türkiye", 41.11, 42.70),
    ("Artvin, Türkiye", 41.18, 41.82), ("Aydın, Türkiye", 37.84, 27.84), ("Balıkesir, Türkiye", 39.65, 27.88),
    ("Bartın, Türkiye", 41.63, 32.34), ("Batman, Türkiye", 37.89, 41.13), ("Bayburt, Türkiye", 40.26, 40.23),
    ("Bilecik, Türkiye", 40.14, 29.98), ("Bingöl, Türkiye", 38.89, 40.50), ("Bitlis, Türkiye", 38.40, 42.11),
    ("Bolu, Türkiye", 40.74, 31.61), ("Burdur, Türkiye", 37.72, 30.29), ("Bursa, Türkiye", 40.18, 29.06),
    ("Çanakkale, Türkiye", 40.15, 26.41), ("Çankırı, Türkiye", 40.60, 33.61), ("Çorum, Türkiye", 40.55, 34.95),
    ("Denizli, Türkiye", 37.77, 29.09), ("Diyarbakır, Türkiye", 37.91, 40.23), ("Düzce, Türkiye", 40.84, 31.16),
    ("Edirne, Türkiye", 41.68, 26.56), ("Elazığ, Türkiye", 38.67, 39.22), ("Erzincan, Türkiye", 39.75, 39.49),
    ("Erzurum, Türkiye", 39.90, 41.27), ("Eskişehir, Türkiye", 39.78, 30.52), ("Gaziantep, Türkiye", 37.07, 37.38),
    ("Giresun, Türkiye", 40.91, 38.39), ("Gümüşhane, Türkiye", 40.46, 39.48), ("Hakkari, Türkiye", 37.57, 43.74),
    ("Hatay, Türkiye", 36.20, 36.16), ("Iğdır, Türkiye", 39.92, 44.04), ("Isparta, Türkiye", 37.76, 30.55),
    ("İstanbul, Türkiye", 41.01, 28.98), ("İzmir, Türkiye", 38.42, 27.14), ("Kahramanmaraş, Türkiye", 37.58, 36.93),
    ("Karabük, Türkiye", 41.20, 32.62), ("Karaman, Türkiye", 37.18, 33.23), ("Kars, Türkiye", 40.60, 43.10),
    ("Kastamonu, Türkiye", 41.39, 33.78), ("Kayseri, Türkiye", 38.73, 35.49), ("Kırıkkale, Türkiye", 39.85, 33.51),
    ("Kırklareli, Türkiye", 41.73, 27.22), ("Kırşehir, Türkiye", 39.15, 34.16), ("Kilis, Türkiye", 36.72, 37.12),
    ("Kocaeli, Türkiye", 40.77, 29.92), ("Konya, Türkiye", 37.87, 32.49), ("Kütahya, Türkiye", 39.42, 29.98),
    ("Malatya, Türkiye", 38.35, 38.31), ("Manisa, Türkiye", 38.61, 27.43), ("Mardin, Türkiye", 37.31, 40.73),
    ("Mersin, Türkiye", 36.80, 34.63), ("Muğla, Türkiye", 37.22, 28.36), ("Muş, Türkiye", 38.74, 41.49),
    ("Nevşehir, Türkiye", 38.62, 34.71), ("Niğde, Türkiye", 37.97, 34.68), ("Ordu, Türkiye", 40.98, 37.88),
    ("Osmaniye, Türkiye", 37.07, 36.25), ("Rize, Türkiye", 41.02, 40.52), ("Sakarya, Türkiye", 40.76, 30.40),
    ("Samsun, Türkiye", 41.29, 36.33), ("Siirt, Türkiye", 37.93, 41.94), ("Sinop, Türkiye", 42.03, 35.15),
    ("Sivas, Türkiye", 39.75, 37.01), ("Şanlıurfa, Türkiye", 37.16, 38.80), ("Şırnak, Türkiye", 37.52, 42.46),
    ("Tekirdağ, Türkiye", 40.98, 27.51), ("Tokat, Türkiye", 40.31, 36.55), ("Trabzon, Türkiye", 41.00, 39.72),
    ("Tunceli, Türkiye", 39.11, 39.55), ("Uşak, Türkiye", 38.68, 29.41), ("Van, Türkiye", 38.50, 43.38),
    ("Yalova, Türkiye", 40.65, 29.28), ("Yozgat, Türkiye", 39.82, 34.80), ("Zonguldak, Türkiye", 41.46, 31.79),
    ("Alanya, Antalya, Türkiye", 36.54, 32.00), ("Bodrum, Muğla, Türkiye", 37.04, 27.43),
    ("Fethiye, Muğla, Türkiye", 36.62, 29.12), ("Marmaris, Muğla, Türkiye", 36.85, 28.27),
    ("Çeşme, İzmir, Türkiye", 38.32, 26.30), ("Kuşadası, Aydın, Türkiye", 37.86, 27.26),
    ("Kadıköy, İstanbul, Türkiye", 40.99, 29.03), ("Beşiktaş, İstanbul, Türkiye", 41.04, 29.00),
    ("Üsküdar, İstanbul, Türkiye", 41.02, 29.02), ("Bakırköy, İstanbul, Türkiye", 40.98, 28.87),
    ("Pendik, İstanbul, Türkiye", 40.88, 29.23), ("Çankaya, Ankara, Türkiye", 39.92, 32.86),
    ("Bornova, İzmir, Türkiye", 38.47, 27.22), ("Karşıyaka, İzmir, Türkiye", 38.46, 27.11),
    ("Nilüfer, Bursa, Türkiye", 40.21, 28.98), ("Gebze, Kocaeli, Türkiye", 40.80, 29.43),
    ("İskenderun, Hatay, Türkiye", 36.59, 36.17), ("Tarsus, Mersin, Türkiye", 36.92, 34.90),
    ("Bandırma, Balıkesir, Türkiye", 40.35, 27.98), ("Çorlu, Tekirdağ, Türkiye", 41.16, 27.80),
    ("İnegöl, Bursa, Türkiye", 40.08, 29.51),
    ("Lefkoşa, Kıbrıs", 35.19, 33.38), ("Bakü, Azerbaycan", 40.41, 49.87),
    ("London, United Kingdom", 51.51, -0.13), ("Berlin, Germany", 52.52, 13.40),
    ("Paris, France", 48.86, 2.35), ("Amsterdam, Netherlands", 52.37, 4.90),
    ("Vienna, Austria", 48.21, 16.37), ("New York, United States", 40.71, -74.01),
    ("Tokyo, Japan", 35.68, 139.65),
];

fn local_city_matches(query: &str) -> Vec<(String, f64, f64)> {
    let q = fold_tr(query.trim());
    if q.len() < 2 {
        return Vec::new();
    }
    let mut prefix = Vec::new();
    let mut contains = Vec::new();
    for &(label, lat, lon) in LOCAL_CITIES {
        let folded = fold_tr(label);
        if folded.starts_with(&q) {
            prefix.push((label.to_owned(), lat, lon));
        } else if folded.contains(&q) {
            contains.push((label.to_owned(), lat, lon));
        }
    }
    prefix.extend(contains);
    prefix.truncate(6);
    prefix
}

fn encode_query_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn parse_open_meteo_cities(data: &[u8]) -> Vec<(String, f64, f64)> {
    let Ok(body) = serde_json::from_slice::<Value>(data) else {
        return Vec::new();
    };
    let Some(rows) = body["results"].as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in rows.iter().take(10) {
        let Some(name) = item["name"].as_str().map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let Some(lat) = item["latitude"].as_f64().filter(|x| x.is_finite() && x.abs() <= 90.0) else {
            continue;
        };
        let Some(lon) = item["longitude"].as_f64().filter(|x| x.is_finite() && x.abs() <= 180.0) else {
            continue;
        };
        let admin = item["admin1"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case(name));
        let country = item["country"]
            .as_str()
            .or_else(|| item["country_code"].as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let mut label = name.to_owned();
        if let Some(a) = admin {
            label.push_str(", ");
            label.push_str(a);
        }
        if let Some(c) = country {
            label.push_str(", ");
            label.push_str(c);
        }
        out.push((label, lat, lon));
    }
    out
}

fn parse_nominatim_cities(data: &[u8]) -> Vec<(String, f64, f64)> {
    let Ok(rows) = serde_json::from_slice::<Vec<Value>>(data) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in rows.iter().take(6) {
        let Some(lat) = item["lat"]
            .as_str()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|x| x.is_finite() && x.abs() <= 90.0)
        else {
            continue;
        };
        let Some(lon) = item["lon"]
            .as_str()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|x| x.is_finite() && x.abs() <= 180.0)
        else {
            continue;
        };
        let addr = &item["address"];
        let primary = item["name"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| addr["city"].as_str())
            .or_else(|| addr["town"].as_str())
            .or_else(|| addr["village"].as_str())
            .or_else(|| addr["province"].as_str())
            .or_else(|| addr["state"].as_str());
        let Some(name) = primary.map(str::trim).filter(|s| !s.is_empty()) else {
            continue;
        };
        let region = addr["province"]
            .as_str()
            .or_else(|| addr["state"].as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case(name));
        let country = addr["country"].as_str().map(str::trim).filter(|s| !s.is_empty());
        let mut label = name.to_owned();
        if let Some(r) = region {
            label.push_str(", ");
            label.push_str(r);
        }
        if let Some(c) = country {
            label.push_str(", ");
            label.push_str(c);
        }
        out.push((label, lat, lon));
    }
    out
}

fn merge_city_results(base: Vec<(String, f64, f64)>, extra: Vec<(String, f64, f64)>) -> Vec<Value> {
    let mut merged: Vec<(String, f64, f64)> = Vec::new();
    for item in base.into_iter().chain(extra) {
        let dup = merged
            .iter()
            .any(|(_, lat, lon)| (lat - item.1).abs() < 0.08 && (lon - item.2).abs() < 0.08);
        if !dup {
            merged.push(item);
            if merged.len() >= 8 {
                break;
            }
        }
    }
    merged
        .into_iter()
        .map(|(label, lat, lon)| {
            json!({
                "label": label,
                "point": format!("{lat:.2}, {lon:.2}"),
            })
        })
        .collect()
}

fn fetch_weather(provider: &str, at: Point) -> Option<Reading> {
    let (lat, lon) = (at.0 as f64 / 100., at.1 as f64 / 100.);
    let now = notification_now();
    match provider {
        "metno" => {
            let url = format!(
                "https://api.met.no/weatherapi/locationforecast/2.0/compact?lat={lat:.2}&lon={lon:.2}"
            );
            security::fetch(&url, Purpose::Weather, Duration::from_secs(7), 262_144)
                .ok()
                .and_then(|data| Reading::parse_metno(at, now, &data))
        }
        "wttr" => {
            let url = format!("https://wttr.in/{lat:.2},{lon:.2}?format=j1");
            security::fetch(&url, Purpose::Weather, Duration::from_secs(7), 262_144)
                .ok()
                .and_then(|data| Reading::parse_wttr(at, now, &data))
        }
        _ => {
            let url = format!(
                "https://api.open-meteo.com/v1/forecast?latitude={lat:.2}&longitude={lon:.2}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&forecast_days=5&timezone=auto"
            );
            security::fetch(&url, Purpose::Weather, Duration::from_secs(7), 262_144)
                .ok()
                .and_then(|data| Reading::parse_open_meteo(at, now, &data))
        }
    }
}

impl DynaisEngine {
    pub(super) fn weather_search(self: &Arc<Self>, raw: &str) {
        let query = raw.trim();
        if query.is_empty() {
            let mut st = self.state.state_guard();
            st.tools.weather.search_gen = st.tools.weather.search_gen.wrapping_add(1);
            st.tools.weather.searching = false;
            st.tools.weather.search_failed = false;
            st.tools.weather.results.clear();
            drop(st);
            self.emit_groups(SIG_TOOLS, 0);
            return;
        }
        if query.chars().count() > 64 {
            return;
        }
        let local = local_city_matches(query);
        let instant_json = merge_city_results(local.clone(), Vec::new());

        let (ticket, lang) = {
            let mut st = self.state.state_guard();
            let ticket = {
                let w = &mut st.tools.weather;
                w.search_gen = w.search_gen.wrapping_add(1);
                w.searching = true;
                w.search_failed = false;
                w.results = instant_json;
                w.search_gen
            };
            let raw_lang = st.cfg.language.as_str();
            let lang = raw_lang
                .split(['_', '-'])
                .next()
                .filter(|s| (2..=5).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphabetic()))
                .unwrap_or("en")
                .to_owned();
            (ticket, lang)
        };
        self.emit_groups(SIG_TOOLS, 0);

        let q = query.to_owned();
        let eng = self.clone();
        std::thread::spawn(move || {
            let mut remote = Vec::new();
            let mut any_ok = false;

            let url1 = format!(
                "https://geocoding-api.open-meteo.com/v1/search?name={}&count=10&language={}&format=json",
                encode_query_component(&q),
                lang
            );
            if let Ok(data) = security::fetch(&url1, Purpose::WeatherSearch, Duration::from_secs(5), 65536) {
                any_ok = true;
                remote.extend(parse_open_meteo_cities(&data));
            }
            let folded = fold_tr(&q);
            if remote.len() < 3 && folded != q.to_lowercase() {
                let url_fold = format!(
                    "https://geocoding-api.open-meteo.com/v1/search?name={}&count=10&language={}&format=json",
                    encode_query_component(&folded),
                    lang
                );
                if let Ok(data) = security::fetch(&url_fold, Purpose::WeatherSearch, Duration::from_secs(5), 65536) {
                    any_ok = true;
                    remote.extend(parse_open_meteo_cities(&data));
                }
            }

            if remote.len() < 4 {
                let nom_url = format!(
                    "https://nominatim.openstreetmap.org/search?q={}&format=jsonv2&limit=6&addressdetails=1",
                    encode_query_component(&q)
                );
                if let Ok(data) = security::fetch(&nom_url, Purpose::WeatherSearch, Duration::from_secs(5), 131_072) {
                    any_ok = true;
                    remote.extend(parse_nominatim_cities(&data));
                }
            }

            let merged = merge_city_results(local, remote);
            let mut st = eng.state.state_guard();
            let w = &mut st.tools.weather;
            if w.search_gen != ticket {
                return;
            }
            w.searching = false;
            w.search_failed = !any_ok && merged.is_empty();
            w.results = merged;
            drop(st);
            eng.emit_groups(SIG_TOOLS, 0);
        });
    }

    pub(crate) fn weather_deadline(self: &Arc<Self>, now: i64) -> Option<i64> {
        let mut st = self.state.state_guard();
        let w = &mut st.tools.weather;
        if w.locations.is_empty() {
            crate::cards::forecast(String::new());
            return None;
        }
        let active_pt = w.active_location().map(|l| l.point)?;
        if let Some(r) = w.readings.get(&active_pt) {
            crate::cards::forecast(r.label());
        } else {
            crate::cards::forecast(String::new());
        }
        if w.busy.is_some() {
            return None;
        }

        // Prioritize active location first, then any other saved location that is due
        let mut ordered: Vec<Point> = Vec::with_capacity(w.locations.len());
        ordered.push(active_pt);
        for loc in &w.locations {
            if loc.point != active_pt {
                ordered.push(loc.point);
            }
        }
        let mut due_point: Option<Point> = None;
        let mut earliest_next: Option<i64> = None;
        for pt in ordered {
            let next = w.next_fetch.get(&pt).copied().unwrap_or(0);
            if next <= now || next > now + TTL {
                due_point = Some(pt);
                break;
            }
            earliest_next = Some(earliest_next.map_or(next, |cur| cur.min(next)));
        }
        let Some(at) = due_point else {
            return earliest_next;
        };
        let provider = normalize_provider(&w.provider);
        w.busy = Some(at);
        drop(st);
        self.emit_groups(SIG_TOOLS, 0);
        let eng = self.clone();
        std::thread::spawn(move || {
            {
                let st = eng.state.state_guard();
                let valid = st.tools.weather.locations.iter().any(|l| l.point == at);
                if !valid || normalize_provider(&st.tools.weather.provider) != provider {
                    return;
                }
            }
            let result = fetch_weather(&provider, at);
            WRITES.run(move || {
                let mut st = eng.state.state_guard();
                let w = &mut st.tools.weather;
                if w.busy == Some(at) {
                    w.busy = None;
                }
                if !w.locations.iter().any(|l| l.point == at)
                    || normalize_provider(&w.provider) != provider
                {
                    drop(st);
                    eng.emit_groups(SIG_TOOLS, 0);
                    crate::update_schedule::changed();
                    return;
                }
                let now_ts = notification_now();
                w.next_fetch.insert(at, now_ts + TTL);
                if w.active_location().is_some_and(|l| l.point == at) {
                    w.failed = result.is_none();
                }
                if let Some(ref r) = result {
                    w.readings.insert(at, r.clone());
                    w.save_cache();
                } else if w.readings.get(&at).is_some_and(|r| r.time < now_ts - 86400) {
                    w.readings.remove(&at);
                }
                drop(st);
                eng.emit_groups(SIG_TOOLS, 0);
                crate::update_schedule::changed();
            });
        });
        None
    }
}

#[test]
fn location_is_manual_bounded_and_rounded() {
    assert!(Weather::load(Vec::new(), 0, "open-meteo").locations.is_empty());
    assert_eq!(point("41.012, 28.978"), Some((4101, 2898)));
    for input in ["NaN,1", "-91,0", "1,182", "1,3&x=4"] {
        assert_eq!(point(input), None);
    }
}

#[test]
fn turkish_local_autocomplete_matches_diacritics_and_ascii() {
    let ist = local_city_matches("istanbul");
    assert!(ist.iter().any(|(name, _, _)| name == "İstanbul, Türkiye"));
    let urfa = local_city_matches("sanli");
    assert!(urfa.iter().any(|(name, _, _)| name == "Şanlıurfa, Türkiye"));
    let esk = local_city_matches("Eskişehir");
    assert!(esk.iter().any(|(name, _, _)| name == "Eskişehir, Türkiye"));
}

#[test]
fn rich_forecast_parses_all_three_providers_with_hourly() {
    let om = br#"{
        "current": {
            "time": "2026-12-26T16:00",
            "temperature_2m": 18.4,
            "apparent_temperature": 17.2,
            "relative_humidity_2m": 64,
            "wind_speed_10m": 13.7,
            "weather_code": 61,
            "is_day": 0
        },
        "hourly": {
            "time": ["2026-12-26T15:00","2026-12-26T16:00","2026-12-26T17:00","2026-12-26T18:00"],
            "temperature_2m": [19.0, 18.4, 17.1, 16.0],
            "weather_code": [3, 61, 61, 0],
            "is_day": [1, 1, 0, 0]
        },
        "daily": {
            "time": ["2026-12-26","2026-12-27","2026-12-28","2026-12-29","2026-12-30"],
            "weather_code": [61, 0, 2, 73, 95],
            "temperature_2m_max": [19.2, 21.0, 17.5, 4.1, 12.8],
            "temperature_2m_min": [11.6, 12.1, 9.8, -2.4, 6.2]
        }
    }"#;
    let r = Reading::parse_open_meteo((4101, 2898), 1000, om).unwrap();
    assert_eq!(r.temperature, 18);
    assert!(!r.is_day);
    assert_eq!(r.daily.len(), 5);
    assert_eq!(r.hourly.len(), 3);
    assert_eq!(r.hourly[0].hour, "16:00");
    assert_eq!(r.hourly[2].temp, 16);

    let metno = br#"{
        "properties": {
            "timeseries": [
                {"time":"2026-12-26T12:00:00Z","data":{"instant":{"details":{"air_temperature":14.6,"relative_humidity":72.0,"wind_speed":5.0}},"next_1_hours":{"summary":{"symbol_code":"lightrain_day"}}}},
                {"time":"2026-12-27T12:00:00Z","data":{"instant":{"details":{"air_temperature":16.2,"relative_humidity":60.0,"wind_speed":3.0}},"next_6_hours":{"summary":{"symbol_code":"clearsky_day"}}}}
            ]
        }
    }"#;
    let m = Reading::parse_metno((4101, 2898), 1000, metno).unwrap();
    assert_eq!(m.temperature, 15);
    assert_eq!(m.wind, Some(18));
    assert_eq!(weather_kind(m.code), "rain");
    assert_eq!(m.daily.len(), 2);
    assert_eq!(m.hourly.len(), 2);

    let wttr = br#"{
        "current_condition":[{"temp_C":"19","FeelsLikeC":"18","humidity":"55","windspeedKmph":"12","weatherCode":"116"}],
        "weather":[{"date":"2026-12-26","maxtempC":"21","mintempC":"13","hourly":[{"time":"2100","tempC":"16","weatherCode":"116"}]}]
    }"#;
    let w = Reading::parse_wttr((4101, 2898), 1000, wttr).unwrap();
    assert_eq!(w.temperature, 19);
    assert_eq!(w.apparent, Some(18));
    assert_eq!(weather_kind(w.code), "partly");
    assert_eq!(w.daily.len(), 1);
}
