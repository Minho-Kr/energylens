//! Loading interval meter CSVs and converting readings into energy intervals.

use crate::time::{fmt_ts, parse_time_of_day, parse_ts};
use anyhow::{bail, Context, Result};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Average demand per interval (kW).
    Kw,
    /// Energy per interval (kWh).
    IntervalKwh,
    /// Cumulative register reading (kWh), may roll over or reset.
    Register,
}

impl Kind {
    pub fn label(&self) -> &'static str {
        match self {
            Kind::Kw => "interval demand (kW)",
            Kind::IntervalKwh => "interval energy (kWh)",
            Kind::Register => "cumulative register (kWh)",
        }
    }
}

/// Raw readings: wall-clock seconds and values.
#[derive(Debug, Clone, Default)]
pub struct Readings {
    pub column: String,
    pub t: Vec<i64>,
    pub v: Vec<f64>,
    pub encoding: &'static str,
}

/// One metered interval.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Interval {
    /// Wall-clock start (seconds since 1970-01-01).
    pub start: i64,
    pub dur: i64,
    pub kwh: f64,
    /// True when the energy was spread over a gap between register readings.
    pub estimated: bool,
}

impl Interval {
    pub fn kw(&self) -> f64 {
        self.kwh * 3600.0 / self.dur as f64
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub at: String,
    pub kind: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Conversion {
    pub kind: Kind,
    /// Nominal interval length in seconds (median spacing of readings).
    pub step: i64,
    pub intervals: Vec<Interval>,
    pub events: Vec<Event>,
    /// Intervals with no data (kW / interval kWh) or filled by spreading (register).
    pub missing: usize,
}

fn decode(bytes: &[u8]) -> (String, &'static str) {
    let b = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
    match std::str::from_utf8(b) {
        Ok(s) => (s.to_string(), "UTF-8"),
        Err(_) => (encoding_rs::EUC_KR.decode(b).0.into_owned(), "CP949"),
    }
}

/// Parse a numeric cell, allowing thousands separators and a unit suffix (`1,234.5 kWh`).
pub fn parse_num(raw: &str) -> Option<f64> {
    let t: String = raw.trim().trim_matches('"').chars().filter(|c| *c != ',' && *c != '_').collect();
    let end = t.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == '+' || c == 'e' || c == 'E')).unwrap_or(t.len());
    let rest = t[end..].trim();
    if rest.starts_with(|c: char| c.is_ascii_digit() || c == ':' || c == '/') {
        return None;
    }
    t[..end].parse::<f64>().ok().filter(|v| v.is_finite())
}

/// Parse CSV text: find the header and timestamp column, pick the value column.
pub fn parse_readings(text: &str, column: Option<&str>) -> Result<Readings> {
    let first_lines: Vec<&str> = text.lines().take(15).collect();
    let delim = [b',', b';', b'\t', b'|'].into_iter().max_by_key(|d| first_lines.iter().map(|l| l.bytes().filter(|b| b == d).count()).sum::<usize>()).unwrap_or(b',');
    let mut rdr = csv::ReaderBuilder::new().has_headers(false).flexible(true).delimiter(delim).from_reader(text.as_bytes());
    let mut rows: Vec<Vec<String>> = Vec::new();
    for r in rdr.records() {
        let r = r.context("reading CSV")?;
        if r.iter().any(|c| !c.trim().is_empty()) {
            rows.push(r.iter().map(|s| s.trim().to_string()).collect());
        }
    }
    if rows.len() < 3 {
        bail!("not enough rows");
    }
    let mut found = None;
    'o: for i in 0..rows.len().min(40) - 1 {
        for (c, cell) in rows[i + 1].iter().enumerate() {
            if parse_ts(cell).is_some() {
                let hdr_ts = rows[i].get(c).is_some_and(|h| parse_ts(h).is_some());
                found = Some(if hdr_ts { (None, c) } else { (Some(i), c) });
                break 'o;
            }
        }
    }
    let (hdr, tcol) = found.context("no timestamp column found")?;
    let header: Vec<String> = match hdr {
        Some(i) => rows[i].clone(),
        None => (0..rows[0].len()).map(|c| format!("col{}", c + 1)).collect(),
    };
    let data = &rows[hdr.map(|i| i + 1).unwrap_or(0)..];
    let first_ts = data.iter().find_map(|r| parse_ts(r.get(tcol)?));
    let time_col = match first_ts {
        Some(ts) if !ts.has_time && data[0].get(tcol + 1).and_then(|s| parse_time_of_day(s)).is_some() => Some(tcol + 1),
        _ => None,
    };
    let candidates: Vec<usize> = (0..header.len()).filter(|c| *c != tcol && Some(*c) != time_col).collect();
    let vcol = match column {
        Some(name) => {
            let l = name.to_lowercase();
            candidates.iter().copied().find(|c| header[*c].to_lowercase() == l).or_else(|| candidates.iter().copied().find(|c| header[*c].to_lowercase().contains(&l))).with_context(|| format!("column '{name}' not found; columns: {}", header.join(", ")))?
        }
        None => candidates
            .iter()
            .copied()
            .find(|&c| {
                let n = data.iter().filter(|r| r.get(c).is_some_and(|x| !x.is_empty())).count().max(1);
                data.iter().filter(|r| r.get(c).and_then(|x| parse_num(x)).is_some()).count() * 10 >= n * 9
            })
            .context("no numeric value column found")?,
    };
    let mut out = Readings { column: header.get(vcol).cloned().unwrap_or_default(), ..Default::default() };
    for r in data {
        let Some(ts) = r.get(tcol).and_then(|s| parse_ts(s)) else { continue };
        let Some(v) = r.get(vcol).and_then(|s| parse_num(s)) else { continue };
        let mut t = ts.local;
        if let Some(tc) = time_col {
            t += r.get(tc).and_then(|s| parse_time_of_day(s)).unwrap_or(0);
        }
        out.t.push(t);
        out.v.push(v);
    }
    // sort, drop duplicate timestamps (keep last)
    let mut idx: Vec<usize> = (0..out.t.len()).collect();
    idx.sort_by_key(|&i| (out.t[i], i));
    let (mut t, mut v): (Vec<i64>, Vec<f64>) = (Vec::new(), Vec::new());
    for i in idx {
        if t.last() == Some(&out.t[i]) {
            *v.last_mut().unwrap() = out.v[i];
        } else {
            t.push(out.t[i]);
            v.push(out.v[i]);
        }
    }
    out.t = t;
    out.v = v;
    if out.t.len() < 3 {
        bail!("fewer than 3 readings with a timestamp and a number");
    }
    Ok(out)
}

pub fn load(path: &std::path::Path, column: Option<&str>) -> Result<Readings> {
    let bytes = std::fs::read(path).with_context(|| format!("reading {}", path.display()))?;
    let (text, enc) = decode(&bytes);
    let mut r = parse_readings(&text, column).with_context(|| format!("parsing {}", path.display()))?;
    r.encoding = enc;
    Ok(r)
}

pub fn median_step(t: &[i64]) -> i64 {
    let mut d: Vec<i64> = t.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 0).collect();
    d.sort_unstable();
    // lower median: with few readings, a gap must not become the nominal step
    d.get(d.len().saturating_sub(1) / 2).copied().unwrap_or(900)
}

/// Guess what the values are: header words first, then shape of the data.
pub fn detect_kind(column: &str, v: &[f64]) -> Kind {
    let h = column.to_lowercase();
    let non_decreasing = v.windows(2).filter(|w| w[1] >= w[0]).count();
    let mostly_up = non_decreasing * 100 >= (v.len() - 1) * 95;
    let mean_step = v.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (v.len() - 1) as f64;
    let level = v.iter().map(|x| x.abs()).sum::<f64>() / v.len() as f64;
    let rising = v.windows(2).filter(|w| w[1] > w[0]).count() * 2 >= v.len() - 1;
    let register_shape = mostly_up && rising && level > 20.0 * mean_step.max(1e-9);
    let says_demand = h.contains("kw") && !h.contains("kwh");
    if ["register", "reading", "cumulative", "meter read", "누적", "지침", "검침값"].iter().any(|k| h.contains(k)) || (register_shape && !says_demand) {
        return Kind::Register;
    }
    if h.contains("kwh") || h.contains("전력량") || h.contains("energy") {
        Kind::IntervalKwh
    } else {
        Kind::Kw
    }
}

/// Convert readings into energy intervals.
/// `ts_is_start`: for kW / interval kWh data, timestamps mark the interval start instead of its end.
/// `rollover`: register maximum (e.g. 1000000); default: next power of ten above the last reading.
pub fn convert(t: &[i64], v: &[f64], kind: Kind, ts_is_start: bool, rollover: Option<f64>) -> Conversion {
    let step = median_step(t);
    let mut iv = Vec::with_capacity(t.len());
    let mut events = Vec::new();
    let mut missing = 0usize;
    match kind {
        Kind::Kw | Kind::IntervalKwh => {
            for i in 0..t.len() {
                let start = if ts_is_start { t[i] } else { t[i] - step };
                let kwh = if kind == Kind::Kw { v[i] * step as f64 / 3600.0 } else { v[i] };
                iv.push(Interval { start, dur: step, kwh, estimated: false });
                if i > 0 {
                    let n = ((t[i] - t[i - 1]) as f64 / step as f64).round() as i64;
                    if n > 1 {
                        missing += (n - 1) as usize;
                        events.push(Event { at: fmt_ts(t[i - 1], 0), kind: "gap".into(), detail: format!("{} interval(s) without data", n - 1) });
                    }
                }
            }
        }
        Kind::Register => {
            let mut pos: Vec<f64> = v.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 0.0).collect();
            pos.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let typical = pos.get(pos.len() / 2).copied().unwrap_or(0.0).max(1e-6);
            for i in 1..t.len() {
                let n = ((t[i] - t[i - 1]) as f64 / step as f64).round().max(1.0) as i64;
                let (prev, cur) = (v[i - 1], v[i]);
                let mut delta = cur - prev;
                if delta < 0.0 {
                    let r = rollover.unwrap_or_else(|| 10f64.powi((prev.max(1.0).log10().floor() as i32) + 1));
                    let wrapped = r - prev + cur;
                    let plausible = typical * n as f64 * 5.0 + 1e-9;
                    if wrapped >= 0.0 && wrapped <= plausible {
                        events.push(Event { at: fmt_ts(t[i], 0), kind: "rollover".into(), detail: format!("register wrapped at {r} ({prev} -> {cur}); counted {wrapped:.3} kWh") });
                        delta = wrapped;
                    } else {
                        delta = if cur >= 0.0 && cur <= plausible { cur } else { 0.0 };
                        events.push(Event { at: fmt_ts(t[i], 0), kind: "reset".into(), detail: format!("register dropped {prev} -> {cur} (meter reset or replacement); counted {delta:.3} kWh") });
                    }
                } else if delta > typical * n as f64 * 50.0 && delta > 1.0 {
                    events.push(Event { at: fmt_ts(t[i], 0), kind: "jump".into(), detail: format!("register jumped by {delta:.1} kWh (typical {typical:.2} per interval); check the meter") });
                }
                let part = delta / n as f64;
                for k in 0..n {
                    iv.push(Interval { start: t[i - 1] + k * step, dur: step, kwh: part, estimated: n > 1 });
                }
                if n > 1 {
                    missing += (n - 1) as usize;
                    events.push(Event { at: fmt_ts(t[i - 1], 0), kind: "gap".into(), detail: format!("{} reading(s) missing; {delta:.2} kWh spread evenly over {n} intervals", n - 1) });
                }
            }
        }
    }
    Conversion { kind, step, intervals: iv, events, missing }
}
