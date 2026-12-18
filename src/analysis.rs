//! Energy metrics, peak demand, profiles, tariff (TOU) costing, CO2 and anomaly days.

use crate::meter::{Conversion, Event, Interval};
use crate::time::{day_of, fmt_date, fmt_month, fmt_ts, hour_of, month_of, parse_ts, weekday};
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// ------------------------------------------------------------------ tariff

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Period {
    pub name: String,
    /// Energy rate per kWh.
    pub rate: f64,
    /// Hour ranges `[start, end)` in local time, e.g. `[[10, 12], [13, 17]]`.
    pub hours: Vec<[u32; 2]>,
    /// `all`, `weekday` or `weekend` (holidays count as weekend).
    #[serde(default = "all_days")]
    pub days: String,
}

fn all_days() -> String {
    "all".into()
}

fn off_peak() -> String {
    "off-peak".into()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Season {
    pub name: String,
    pub months: Vec<u32>,
    /// Rate for every hour no period covers.
    pub default_rate: f64,
    #[serde(default = "off_peak")]
    pub default_period: String,
    #[serde(default)]
    pub periods: Vec<Period>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Tariff {
    pub name: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub currency: String,
    /// Fixed charge per calendar month.
    #[serde(default)]
    pub basic_charge: f64,
    /// Charge per kW of the month's peak demand.
    #[serde(default)]
    pub demand_charge: f64,
    /// Count demand only in these period names (empty = all hours).
    #[serde(default)]
    pub demand_periods: Vec<String>,
    /// Dates (YYYY-MM-DD) billed like weekends.
    #[serde(default)]
    pub holidays: Vec<String>,
    #[serde(default)]
    pub tax_percent: f64,
    /// Optional emission factor (kg CO2 per kWh) used when --co2-factor is not given.
    pub co2_kg_per_kwh: Option<f64>,
    pub seasons: Vec<Season>,
}

impl Tariff {
    pub fn load(path: &std::path::Path) -> Result<Tariff> {
        let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        Tariff::parse(&text).with_context(|| format!("in {}", path.display()))
    }

    pub fn parse(text: &str) -> Result<Tariff> {
        let t: Tariff = toml::from_str(text).context("parsing tariff TOML")?;
        for m in 1..=12 {
            if !t.seasons.iter().any(|s| s.months.contains(&m)) {
                bail!("tariff has no season covering month {m}");
            }
        }
        for h in &t.holidays {
            parse_ts(h).with_context(|| format!("bad holiday date '{h}'"))?;
        }
        Ok(t)
    }

    fn is_holiday(&self, day: i64) -> bool {
        let d = fmt_date(day);
        self.holidays.iter().any(|h| h.trim() == d)
    }

    /// (period name, rate) for an interval starting at local time `t`.
    pub fn classify(&self, t: i64) -> (&str, f64) {
        let day = day_of(t);
        let season = self.seasons.iter().find(|s| s.months.contains(&month_of(day))).expect("validated");
        let weekend = weekday(day) >= 5 || self.is_holiday(day);
        let h = hour_of(t);
        for p in &season.periods {
            let day_ok = match p.days.as_str() {
                "weekday" | "weekdays" => !weekend,
                "weekend" | "weekends" => weekend,
                _ => true,
            };
            if day_ok && p.hours.iter().any(|r| h >= r[0] && h < r[1]) {
                return (&p.name, p.rate);
            }
        }
        (&season.default_period, season.default_rate)
    }
}

pub const EXAMPLE_TARIFF: &str = r#"# EXAMPLE TARIFF — made-up numbers for demonstration only.
# This is NOT a real utility rate. Copy it and enter the rates from your own contract.
name = "Example TOU tariff (made-up numbers, not a real utility rate)"
note = "Illustrative only. Replace every number with your utility contract before relying on the cost figures."
currency = "KRW"
basic_charge = 500000          # per calendar month
demand_charge = 8000           # per kW of the month's highest 15-min demand
demand_periods = ["mid", "peak"]  # demand counts only in these periods (empty = all hours)
tax_percent = 10
co2_kg_per_kwh = 0.45          # EXAMPLE emission factor — use the official factor for your grid and year
holidays = ["2026-01-01", "2026-02-16", "2026-02-17", "2026-02-18", "2026-03-02"]

[[seasons]]
name = "summer"
months = [6, 7, 8]
default_rate = 90
periods = [
  { name = "peak", rate = 220, hours = [[11, 12], [13, 18]], days = "weekday" },
  { name = "mid",  rate = 140, hours = [[8, 11], [12, 13], [18, 22]], days = "weekday" },
]

[[seasons]]
name = "spring-autumn"
months = [3, 4, 5, 9, 10]
default_rate = 85
periods = [
  { name = "peak", rate = 150, hours = [[11, 12], [13, 18]], days = "weekday" },
  { name = "mid",  rate = 110, hours = [[8, 11], [12, 13], [18, 22]], days = "weekday" },
]

[[seasons]]
name = "winter"
months = [11, 12, 1, 2]
default_rate = 95
periods = [
  { name = "peak", rate = 200, hours = [[10, 12], [17, 20], [22, 23]], days = "weekday" },
  { name = "mid",  rate = 140, hours = [[8, 10], [12, 17], [20, 22]], days = "weekday" },
]
"#;

// ------------------------------------------------------------------ report

#[derive(Debug, Clone, Serialize)]
pub struct DemandPeak {
    pub time: String,
    pub kw: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Day {
    pub date: String,
    pub weekday: &'static str,
    pub kwh: f64,
    pub peak_kw: f64,
    pub peak_time: String,
    /// Share of the day covered by intervals (1.0 = complete).
    pub coverage: f64,
    pub co2_kg: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Bill {
    pub energy_by_period: BTreeMap<String, (f64, f64)>,
    pub energy_cost: f64,
    pub demand_kw: f64,
    pub demand_cost: f64,
    pub basic: f64,
    pub tax: f64,
    pub total: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Month {
    pub month: String,
    pub days: usize,
    pub kwh: f64,
    pub peak_kw: f64,
    pub peak_time: String,
    pub load_factor: f64,
    pub co2_kg: Option<f64>,
    pub bill: Option<Bill>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Anomaly {
    pub date: String,
    pub weekday: &'static str,
    pub kwh: f64,
    pub expected_kwh: f64,
    pub sigma: f64,
    pub z: f64,
    pub direction: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub source: String,
    pub kind: String,
    pub interval_minutes: f64,
    pub demand_window_minutes: f64,
    pub start: String,
    pub end: String,
    pub days: usize,
    pub total_kwh: f64,
    pub avg_kw: f64,
    pub peak: DemandPeak,
    pub load_factor: f64,
    /// 5th percentile of demand windows.
    pub base_load_kw: f64,
    pub avg_daily_kwh: f64,
    pub weekday_profile_kw: Vec<f64>,
    pub weekend_profile_kw: Vec<f64>,
    pub daily: Vec<Day>,
    pub monthly: Vec<Month>,
    pub top_peaks: Vec<DemandPeak>,
    pub anomalies: Vec<Anomaly>,
    pub co2_factor_kg_per_kwh: Option<f64>,
    pub co2_total_kg: Option<f64>,
    pub tariff: Option<String>,
    pub tariff_note: Option<String>,
    pub currency: Option<String>,
    pub cost_total: Option<f64>,
    pub missing_intervals: usize,
    pub events: Vec<Event>,
    /// Hourly kWh per day: (date, 24 values; None where no data).
    pub heatmap: Vec<(String, Vec<Option<f64>>)>,
}

pub struct Options<'a> {
    pub tariff: Option<&'a Tariff>,
    pub co2_factor: Option<f64>,
    pub sigma: f64,
}

/// Demand windows: energy summed into fixed windows (15 min, or the interval if longer).
/// Returns (window start, kW) sorted by time.
pub fn demand(intervals: &[Interval], window: i64) -> Vec<(i64, f64)> {
    let mut m: BTreeMap<i64, (f64, i64)> = BTreeMap::new();
    for iv in intervals {
        let w = iv.start.div_euclid(window) * window;
        let e = m.entry(w).or_insert((0.0, 0));
        e.0 += iv.kwh;
        e.1 += iv.dur;
    }
    m.into_iter().map(|(w, (kwh, secs))| (w, kwh * 3600.0 / secs.min(window).max(1) as f64)).collect()
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let k = v.len();
    if k == 0 {
        0.0
    } else if k % 2 == 1 {
        v[k / 2]
    } else {
        (v[k / 2 - 1] + v[k / 2]) / 2.0
    }
}

/// Days whose energy is more than `n` robust sigma (1.4826 × MAD) away from the median of the
/// other complete days with the same weekday.
pub fn anomalies(days: &[Day], n: f64) -> Vec<Anomaly> {
    let complete: Vec<&Day> = days.iter().filter(|d| d.coverage >= 0.9).collect();
    let mut out = Vec::new();
    for d in &complete {
        let others: Vec<f64> = complete.iter().filter(|o| o.weekday == d.weekday && o.date != d.date).map(|o| o.kwh).collect();
        if others.len() < 3 {
            continue;
        }
        // Robust baseline: median and MAD of the other same-weekday days, so one holiday
        // or one bad day does not hide another. Spread floored at 2 % of the median.
        let mean = median(others.clone());
        let mad = median(others.iter().map(|x| (x - mean).abs()).collect());
        let sigma = (1.4826 * mad).max(mean.abs() * 0.02).max(1e-9);
        let z = (d.kwh - mean) / sigma;
        if z.abs() > n {
            out.push(Anomaly { date: d.date.clone(), weekday: d.weekday, kwh: d.kwh, expected_kwh: mean, sigma, z, direction: if z > 0.0 { "high" } else { "low" } });
        }
    }
    out
}

/// Monthly bill for a set of intervals inside one calendar month.
pub fn bill(intervals: &[Interval], tariff: &Tariff, window: i64) -> Bill {
    let mut b = Bill::default();
    for iv in intervals {
        let (p, rate) = tariff.classify(iv.start);
        let e = b.energy_by_period.entry(p.to_string()).or_insert((0.0, 0.0));
        e.0 += iv.kwh;
        e.1 += iv.kwh * rate;
        b.energy_cost += iv.kwh * rate;
    }
    let counted: Vec<Interval> = intervals.iter().filter(|iv| tariff.demand_periods.is_empty() || tariff.demand_periods.iter().any(|p| p == tariff.classify(iv.start).0)).copied().collect();
    b.demand_kw = demand(&counted, window).iter().map(|d| d.1).fold(0.0, f64::max);
    b.demand_cost = b.demand_kw * tariff.demand_charge;
    b.basic = tariff.basic_charge;
    let sub = b.energy_cost + b.demand_cost + b.basic;
    b.tax = sub * tariff.tax_percent / 100.0;
    b.total = sub + b.tax;
    b
}

fn percentile(mut v: Vec<f64>, p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let idx = ((v.len() - 1) as f64 * p).round() as usize;
    v[idx]
}

pub fn analyze(source: &str, conv: &Conversion, opt: &Options) -> Result<Report> {
    let iv = &conv.intervals;
    if iv.is_empty() {
        bail!("no intervals");
    }
    let window = conv.step.max(900);
    let dem = demand(iv, window);
    let total: f64 = iv.iter().map(|i| i.kwh).sum();
    let first = iv.first().unwrap().start;
    let last_end = iv.iter().map(|i| i.start + i.dur).max().unwrap();
    let hours = (last_end - first) as f64 / 3600.0;
    let peak = dem.iter().copied().fold((first, f64::MIN), |a, d| if d.1 > a.1 { d } else { a });
    let avg_kw = total / hours.max(1e-9);
    let co2f = opt.co2_factor.or(opt.tariff.and_then(|t| t.co2_kg_per_kwh));

    // per day
    let mut daymap: BTreeMap<i64, (f64, i64, [Option<f64>; 24])> = BTreeMap::new();
    for i in iv {
        let d = daymap.entry(day_of(i.start)).or_insert((0.0, 0, [None; 24]));
        d.0 += i.kwh;
        d.1 += i.dur;
        let h = hour_of(i.start) as usize;
        d.2[h] = Some(d.2[h].unwrap_or(0.0) + i.kwh);
    }
    let mut daypeak: BTreeMap<i64, (i64, f64)> = BTreeMap::new();
    for (w, kw) in &dem {
        let e = daypeak.entry(day_of(*w)).or_insert((*w, f64::MIN));
        if *kw > e.1 {
            *e = (*w, *kw);
        }
    }
    let daily: Vec<Day> = daymap
        .iter()
        .map(|(d, (kwh, secs, _))| {
            let (pt, pk) = daypeak.get(d).copied().unwrap_or((d * 86_400, 0.0));
            Day { date: fmt_date(*d), weekday: crate::time::WEEKDAYS[weekday(*d) as usize], kwh: *kwh, peak_kw: pk, peak_time: fmt_ts(pt, 0), coverage: *secs as f64 / 86_400.0, co2_kg: co2f.map(|f| f * kwh) }
        })
        .collect();

    // profiles: average kW per hour of day
    let mut prof = [[(0.0f64, 0usize); 24]; 2];
    for (d, (_, _, hrs)) in &daymap {
        let we = weekday(*d) >= 5 || opt.tariff.is_some_and(|t| t.is_holiday(*d));
        for (h, v) in hrs.iter().enumerate() {
            if let Some(v) = v {
                prof[we as usize][h].0 += v;
                prof[we as usize][h].1 += 1;
            }
        }
    }
    let profile = |k: usize| prof[k].iter().map(|(s, n)| if *n > 0 { s / *n as f64 } else { 0.0 }).collect::<Vec<f64>>();

    // monthly
    let mut months: BTreeMap<String, Vec<Interval>> = BTreeMap::new();
    for i in iv {
        months.entry(fmt_month(day_of(i.start))).or_default().push(*i);
    }
    let monthly: Vec<Month> = months
        .iter()
        .map(|(m, ivs)| {
            let kwh: f64 = ivs.iter().map(|i| i.kwh).sum();
            let md = demand(ivs, window);
            let (pt, pk) = md.iter().copied().fold((0, f64::MIN), |a, d| if d.1 > a.1 { d } else { a });
            let secs: i64 = ivs.iter().map(|i| i.dur).sum();
            let mut ds: Vec<i64> = ivs.iter().map(|i| day_of(i.start)).collect();
            ds.dedup();
            let avg = kwh / (secs as f64 / 3600.0).max(1e-9);
            Month { month: m.clone(), days: ds.len(), kwh, peak_kw: pk, peak_time: fmt_ts(pt, 0), load_factor: if pk > 0.0 { avg / pk } else { 0.0 }, co2_kg: co2f.map(|f| f * kwh), bill: opt.tariff.map(|t| bill(ivs, t, window)) }
        })
        .collect();

    let mut top: Vec<(i64, f64)> = dem.clone();
    top.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let top_peaks = top.iter().take(10).map(|(t, kw)| DemandPeak { time: fmt_ts(*t, 0), kw: *kw }).collect();
    let anomalies = anomalies(&daily, opt.sigma);
    let complete_days = daily.iter().filter(|d| d.coverage >= 0.9).collect::<Vec<_>>();
    let avg_daily = if complete_days.is_empty() { 0.0 } else { complete_days.iter().map(|d| d.kwh).sum::<f64>() / complete_days.len() as f64 };
    let cost_total = opt.tariff.map(|_| monthly.iter().filter_map(|m| m.bill.as_ref()).map(|b| b.total).sum());

    Ok(Report {
        source: source.to_string(),
        kind: conv.kind.label().to_string(),
        interval_minutes: conv.step as f64 / 60.0,
        demand_window_minutes: window as f64 / 60.0,
        start: fmt_ts(first, 0),
        end: fmt_ts(last_end, 0),
        days: daily.len(),
        total_kwh: total,
        avg_kw,
        peak: DemandPeak { time: fmt_ts(peak.0, 0), kw: peak.1 },
        load_factor: if peak.1 > 0.0 { avg_kw / peak.1 } else { 0.0 },
        base_load_kw: percentile(dem.iter().map(|d| d.1).collect(), 0.05),
        avg_daily_kwh: avg_daily,
        weekday_profile_kw: profile(0),
        weekend_profile_kw: profile(1),
        heatmap: daymap.iter().map(|(d, (_, _, h))| (fmt_date(*d), h.to_vec())).collect(),
        daily,
        monthly,
        top_peaks,
        anomalies,
        co2_factor_kg_per_kwh: co2f,
        co2_total_kg: co2f.map(|f| f * total),
        tariff: opt.tariff.map(|t| t.name.clone()),
        tariff_note: opt.tariff.map(|t| t.note.clone()).filter(|n| !n.is_empty()),
        currency: opt.tariff.map(|t| t.currency.clone()),
        cost_total,
        missing_intervals: conv.missing,
        events: conv.events.clone(),
    })
}

pub fn n(v: f64, d: usize) -> String {
    // thousands separators for readability
    let s = format!("{:.*}", d, v.abs());
    let (int, frac) = s.split_once('.').map(|(a, b)| (a.to_string(), format!(".{b}"))).unwrap_or((s.clone(), String::new()));
    let mut out = String::new();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (int.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}{out}{frac}", if v < 0.0 { "-" } else { "" })
}

pub fn text(r: &Report) -> String {
    let mut s = String::new();
    s += &format!("Source        {} ({}, {} min interval)\n", r.source, r.kind, r.interval_minutes);
    s += &format!("Period        {} .. {} ({} days)\n", r.start, r.end, r.days);
    s += &format!("Energy        {} kWh  (avg {} kWh/day on complete days)\n", n(r.total_kwh, 1), n(r.avg_daily_kwh, 1));
    s += &format!("Peak demand   {} kW at {} ({} min window)\n", n(r.peak.kw, 1), r.peak.time, r.demand_window_minutes);
    s += &format!("Average load  {} kW   load factor {:.1} %   base load {} kW\n", n(r.avg_kw, 1), r.load_factor * 100.0, n(r.base_load_kw, 1));
    if let (Some(f), Some(c)) = (r.co2_factor_kg_per_kwh, r.co2_total_kg) {
        s += &format!("CO2           {} t  (factor {f} kg/kWh)\n", n(c / 1000.0, 2));
    }
    if let (Some(t), Some(c)) = (&r.tariff, r.cost_total) {
        s += &format!("Cost          {} {}  (tariff: {t})\n", n(c, 0), r.currency.clone().unwrap_or_default());
    }
    if r.missing_intervals > 0 {
        s += &format!("Data gaps     {} interval(s)\n", r.missing_intervals);
    }
    s += "\nMonth      kWh          Peak kW  Peak time          LF     ";
    if r.tariff.is_some() {
        s += "Cost";
    }
    s += "\n";
    for m in &r.monthly {
        s += &format!("{}  {:>11}  {:>7}  {}  {:>4.1}%  ", m.month, n(m.kwh, 1), n(m.peak_kw, 1), m.peak_time, m.load_factor * 100.0);
        if let Some(b) = &m.bill {
            s += &format!("{} (energy {}, demand {} x {} kW, basic {}, tax {})", n(b.total, 0), n(b.energy_cost, 0), n(b.demand_cost, 0), n(b.demand_kw, 1), n(b.basic, 0), n(b.tax, 0));
        }
        s += "\n";
    }
    s += "\nLoad profile (avg kW by hour, 00-23):\n";
    for (lbl, p) in [("weekday", &r.weekday_profile_kw), ("weekend", &r.weekend_profile_kw)] {
        let mx = p.iter().cloned().fold(0.0, f64::max).max(1e-9);
        let bars: String = p.iter().map(|v| ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'][((v / mx) * 7.0).round() as usize]).collect();
        s += &format!("  {lbl:<8} {bars}  max {} kW\n", n(mx, 1));
    }
    if !r.anomalies.is_empty() {
        s += "\nAnomaly days:\n";
        for a in &r.anomalies {
            s += &format!("  {} {}  {} kWh vs typical {} kWh ({:+.1} sigma, {})\n", a.date, a.weekday, n(a.kwh, 1), n(a.expected_kwh, 1), a.z, a.direction);
        }
    }
    if !r.events.is_empty() {
        s += "\nMeter events:\n";
        for e in r.events.iter().take(20) {
            s += &format!("  {}  {:<8} {}\n", e.at, e.kind, e.detail);
        }
        if r.events.len() > 20 {
            s += &format!("  ... {} more\n", r.events.len() - 20);
        }
    }
    s
}
