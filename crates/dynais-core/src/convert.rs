//! Bounded, offline search conversions. Unit ratios are relative to SI bases.
#[derive(PartialEq)]
enum Dimension {
    Length,
    Mass,
    Data,
    Time,
    Volume,
    Temperature,
    Speed,
}
struct Unit(Dimension, f64, &'static str);

fn unit(raw: &str) -> Option<Unit> {
    use Dimension::*;
    Some(match raw {
        "km" => Unit(Length, 1000., "km"),
        "m" => Unit(Length, 1., "m"),
        "cm" => Unit(Length, 0.01, "cm"),
        "mm" => Unit(Length, 0.001, "mm"),
        "mi" | "mile" | "miles" => Unit(Length, 1609.344, "mi"),
        "in" | "inch" => Unit(Length, 0.0254, "in"),
        "ft" | "feet" => Unit(Length, 0.3048, "ft"),
        "yd" => Unit(Length, 0.9144, "yd"),
        "kg" => Unit(Mass, 1., "kg"),
        "g" => Unit(Mass, 0.001, "g"),
        "mg" => Unit(Mass, 0.000001, "mg"),
        "t" => Unit(Mass, 1000., "t"),
        "lb" | "lbs" => Unit(Mass, 0.45359237, "lb"),
        "oz" => Unit(Mass, 0.028349523125, "oz"),
        "bit" | "bits" => Unit(Data, 0.125, "bit"),
        "b" | "byte" | "bytes" => Unit(Data, 1., "B"),
        "kb" => Unit(Data, 1e3, "kB"),
        "kib" => Unit(Data, 1024., "KiB"),
        "mb" => Unit(Data, 1e6, "MB"),
        "mib" => Unit(Data, 1048576., "MiB"),
        "gb" => Unit(Data, 1e9, "GB"),
        "gib" => Unit(Data, 1073741824., "GiB"),
        "tb" => Unit(Data, 1e12, "TB"),
        "tib" => Unit(Data, 1099511627776., "TiB"),
        "s" | "sec" => Unit(Time, 1., "s"),
        "ms" => Unit(Time, 0.001, "ms"),
        "min" => Unit(Time, 60., "min"),
        "h" | "hr" => Unit(Time, 3600., "h"),
        "l" => Unit(Volume, 1., "L"),
        "ml" => Unit(Volume, 0.001, "mL"),
        "c" | "°c" | "celsius" => Unit(Temperature, 1., "°C"),
        "f" | "°f" | "fahrenheit" => Unit(Temperature, 1.8, "°F"),
        "k" | "kelvin" => Unit(Temperature, 1., "K"),
        "km/h" | "kph" => Unit(Speed, 1., "km/h"),
        "mph" => Unit(Speed, 1.609344, "mph"),
        "m/s" => Unit(Speed, 3.6, "m/s"),
        _ => return None,
    })
}

pub fn convert(query: &str) -> Option<String> {
    if query.len() > 96 {
        return None;
    }
    let q = query.to_ascii_lowercase();
    if q.starts_with(['#']) || q.starts_with("rgb(") || q.starts_with("hsl(") {
        return color(&q);
    }
    let mut words = q.split_whitespace();
    let n = words.next()?;
    let idx = n
        .find(|c: char| !matches!(c, '0'..='9' | '.' | ',' | '-' | '+'))
        .unwrap_or(n.len());
    let value = n[..idx].replace(',', ".").parse::<f64>().ok()?;
    let from = unit(if idx == n.len() {
        words.next()?
    } else {
        &n[idx..]
    })?;
    if !matches!(words.next()?, "to" | "->" | "→" | "in") {
        return None;
    }
    let to = unit(words.next()?)?;
    if words.next().is_some() || from.0 != to.0 || !value.is_finite() {
        return None;
    }
    let result = if from.0 == Dimension::Temperature {
        let offset = |u: &Unit| match u.2 {
            "°F" => 32.,
            "K" => 273.15,
            _ => 0.,
        };
        (value - offset(&from)) / from.1 * to.1 + offset(&to)
    } else {
        value * from.1 / to.1
    };
    if !result.is_finite() {
        return None;
    }
    let number = if result == 0. {
        "0".into()
    } else if result.abs() < 1e-8 || result.abs() >= 1e15 {
        format!("{result:.8e}")
    } else {
        format!("{result:.9}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    };
    Some(format!("{number} {}", to.2))
}

// Accept CSS-style opaque colors. Deliberately reject alpha rather than drop it.
fn color(query: &str) -> Option<String> {
    let (raw, target) = [" to ", " -> ", " → ", " in "]
        .into_iter()
        .find_map(|sep| query.rsplit_once(sep))?;
    let raw = raw.trim();
    let [r, g, b] = if let Some(hex) = raw.strip_prefix('#') {
        if !matches!(hex.len(), 3 | 6) || !hex.bytes().all(|v| v.is_ascii_hexdigit()) {
            return None;
        }
        let value = u32::from_str_radix(hex, 16).ok()?;
        let channel = |n: u32| {
            if hex.len() == 3 {
                ((value >> (n * 4)) & 15) as u8 * 17
            } else {
                (value >> (n * 8)) as u8
            }
        };
        [channel(2), channel(1), channel(0)]
    } else {
        let (model, components) = raw.strip_suffix(')')?.split_once('(')?;
        let mut parts = components.split(',').map(str::trim);
        let (x, y, z) = (parts.next()?, parts.next()?, parts.next()?);
        if parts.next().is_some() {
            return None;
        }
        match model {
            "rgb" => [x.parse().ok()?, y.parse().ok()?, z.parse().ok()?],
            "hsl" => {
                let h = x.trim_end_matches("deg").parse::<f64>().ok()?;
                let pct = |s: &str| {
                    s.strip_suffix('%')?
                        .parse::<f64>()
                        .ok()
                        .filter(|v| (0.0..=100.0).contains(v))
                        .map(|v| v / 100.0)
                };
                let (s, l) = (pct(y)?, pct(z)?);
                if !h.is_finite() {
                    return None;
                }
                let channel = |n: f64| {
                    let k = (n + h.rem_euclid(360.0) / 30.0) % 12.0;
                    let v = l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
                    (v * 255.0).round() as u8
                };
                [channel(0.0), channel(8.0), channel(4.0)]
            }
            _ => return None,
        }
    };
    Some(match target.trim() {
        "hex" => format!("#{r:02X}{g:02X}{b:02X}"),
        "rgb" => format!("rgb({r}, {g}, {b})"),
        "hsl" => {
            let [r, g, b] = [r, g, b].map(|v| f64::from(v) / 255.0);
            let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
            let d = hi - lo;
            let l = (hi + lo) * 0.5;
            let (h, s) = if d == 0.0 {
                (0.0, 0.0)
            } else {
                let hue = if hi == r {
                    (g - b) / d
                } else if hi == g {
                    2.0 + (b - r) / d
                } else {
                    4.0 + (r - g) / d
                };
                (
                    hue.rem_euclid(6.0) * 60.0,
                    d / (1.0 - (2.0 * l - 1.0).abs()),
                )
            };
            let fmt = |v: f64| {
                format!("{v:.2}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_owned()
            };
            format!("hsl({}, {}%, {}%)", fmt(h), fmt(s * 100.0), fmt(l * 100.0))
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_colors() {
        for (input, output) in [
            ("#f80 to RGB", "rgb(255, 136, 0)"),
            ("#00FF00 → hsl", "hsl(120, 100%, 50%)"),
            ("RGB(255, 0, 255) to hex", "#FF00FF"),
            ("hsl(-120,100%,50%) -> hex", "#0000FF"),
            ("rgb(0,0,0) to hsl", "hsl(0, 0%, 0%)"),
            ("hsl(360, 100%, 50%) to rgb", "rgb(255, 0, 0)"),
        ] {
            assert_eq!(convert(input).as_deref(), Some(output));
        }
        for bad in [
            "#xxxxxx to rgb",
            "#ffff to rgb",
            "rgb(256,0,0) to hex",
            "hsl(NaN,50%,0%) to hex",
            "hsl(12,101%,0%) to hex",
        ] {
            assert!(convert(bad).is_none());
        }
    }
    #[test]
    fn offline_units() {
        for (q, expected) in [
            ("5 km to m", "5000 m"),
            ("24 c to f", "75.2 °F"),
            ("100 gb to mib", "95367.431640625 MiB"),
            ("12 kg to lb", "26.455471462 lb"),
            ("-40°C to F", "-40 °F"),
            ("2,5kg to g", "2500 g"),
            ("1 byte to bits", "8 bit"),
            ("0 c to k", "273.15 K"),
        ] {
            assert_eq!(convert(q).as_deref(), Some(expected), "{q}");
        }
        for q in [
            "1 °m to km",
            "1 km to kg",
            "1 GB to m;",
            "nan kg to g",
            "2*2",
            "/tmp",
            "1 m to mm x",
            "1 kg to k",
            "infinity",
        ] {
            assert!(convert(q).is_none());
        }
    }
}
