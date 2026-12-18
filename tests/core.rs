use energylens::analysis::{self, Day, Options, Tariff};
use energylens::meter::{convert, detect_kind, parse_readings, Kind};
use energylens::time::days_from_civil;

fn at(y: i64, m: u32, d: u32, h: i64, mi: i64) -> i64 {
    days_from_civil(y, m, d) * 86_400 + h * 3600 + mi * 60
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn kw_and_interval_kwh_conversion() {
    let t = vec![at(2026, 3, 9, 0, 15), at(2026, 3, 9, 0, 30), at(2026, 3, 9, 0, 45)];
    let c = convert(&t, &[100.0, 200.0, 40.0], Kind::Kw, false, None);
    assert_eq!(c.step, 900);
    assert_eq!(c.intervals.iter().map(|i| i.kwh).collect::<Vec<_>>(), vec![25.0, 50.0, 10.0]);
    assert_eq!(c.intervals[0].start, at(2026, 3, 9, 0, 0)); // interval-ending timestamps
    let c = convert(&t, &[100.0, 200.0, 40.0], Kind::Kw, true, None);
    assert_eq!(c.intervals[0].start, at(2026, 3, 9, 0, 15));
    let e = convert(&t, &[25.0, 50.0, 10.0], Kind::IntervalKwh, false, None);
    assert_eq!(e.intervals.iter().map(|i| i.kw()).collect::<Vec<_>>(), vec![100.0, 200.0, 40.0]);
    // A missing reading is counted, not invented.
    let t2 = vec![t[0], t[1], t[2], t[2] + 2700];
    assert_eq!(convert(&t2, &[1.0; 4], Kind::Kw, false, None).missing, 2);
}

#[test]
fn register_rollover_reset_and_gap() {
    let t: Vec<i64> = (0..6).map(|i| at(2026, 3, 9, 0, 0) + i * 900).collect();
    let c = convert(&t, &[999_990.0, 999_995.0, 3.0, 8.0, 14.0, 19.0], Kind::Register, false, None);
    let k: Vec<f64> = c.intervals.iter().map(|i| i.kwh).collect();
    assert!(close(k[0], 5.0) && close(k[1], 8.0) && close(k[2], 5.0), "{k:?}");
    assert_eq!(c.events.iter().filter(|e| e.kind == "rollover").count(), 1);
    // explicit rollover value
    let c = convert(&t[..3], &[99_998.0, 99_999.5, 1.5], Kind::Register, false, Some(100_000.0));
    assert!(close(c.intervals[1].kwh, 2.0));

    // Meter replaced: drop to 0 is a reset, not a wrap of ~5000 kWh.
    let c = convert(&t[..5], &[5000.0, 5010.0, 5020.0, 0.0, 10.0], Kind::Register, false, None);
    let k: Vec<f64> = c.intervals.iter().map(|i| i.kwh).collect();
    assert_eq!(k, vec![10.0, 10.0, 0.0, 10.0]);
    assert_eq!(c.events.iter().filter(|e| e.kind == "reset").count(), 1);

    // Two readings missing: 30 kWh spread over three 15-minute intervals.
    let tg = vec![t[0], t[1], t[1] + 2700, t[1] + 3600];
    let c = convert(&tg, &[0.0, 10.0, 40.0, 50.0], Kind::Register, false, None);
    let k: Vec<f64> = c.intervals.iter().map(|i| i.kwh).collect();
    assert_eq!(k, vec![10.0, 10.0, 10.0, 10.0, 10.0]);
    assert_eq!(c.intervals.iter().filter(|i| i.estimated).count(), 3);
    assert_eq!(c.missing, 2);
    assert_eq!(c.intervals[3].start, t[1] + 1800);
}

#[test]
fn detects_value_kind() {
    let up: Vec<f64> = (0..50).map(|i| 12_000.0 + i as f64 * 7.5).collect();
    let wave: Vec<f64> = (0..50).map(|i| 150.0 + 60.0 * (i as f64 / 5.0).sin()).collect();
    assert_eq!(detect_kind("Value", &up), Kind::Register);
    assert_eq!(detect_kind("유효전력량 누적(kWh)", &up), Kind::Register);
    assert_eq!(detect_kind("Demand (kW)", &wave), Kind::Kw);
    assert_eq!(detect_kind("Energy (kWh)", &wave), Kind::IntervalKwh);
    assert_eq!(detect_kind("kWh", &vec![25.0; 50]), Kind::IntervalKwh);
}

#[test]
fn parses_csv_with_metadata_split_columns_and_separators() {
    let text = "Meter: M-01\nDate;Time;Energy register (kWh)\n2026-03-09;00:00;\"1,000.5\"\n2026-03-09;00:15;1,010.5\n2026-03-09;00:30;1,021.0\n";
    let r = parse_readings(text, None).unwrap();
    assert_eq!(r.v, vec![1000.5, 1010.5, 1021.0]);
    assert_eq!(r.t[1] - r.t[0], 900);
    assert_eq!(r.column, "Energy register (kWh)");
    let k = "검침일시,유효전력(kW)\n2026/03/09 00:15,10\n2026/03/09 00:30,12\n2026/03/09 00:45,11\n";
    let (bytes, _, _) = encoding_rs::EUC_KR.encode(k);
    let text = encoding_rs::EUC_KR.decode(&bytes).0;
    let r = parse_readings(&text, Some("유효전력")).unwrap();
    assert_eq!(r.v, vec![10.0, 12.0, 11.0]);
}

#[test]
fn peak_demand_uses_15_minute_windows() {
    // 5-minute kW data: the 15-min window 00:15-00:30 averages (300+60+60)/3 = 140 kW,
    // which beats 00:00-00:15 at 100 kW even though the single 5-minute max is 300 kW.
    let t: Vec<i64> = (1..=6).map(|i| at(2026, 3, 9, 0, 0) + i * 300).collect();
    let c = convert(&t, &[100.0, 100.0, 100.0, 300.0, 60.0, 60.0], Kind::Kw, false, None);
    let d = analysis::demand(&c.intervals, 900);
    assert_eq!(d.len(), 2);
    assert!(close(d[0].1, 100.0) && close(d[1].1, 140.0), "{d:?}");
    assert_eq!(d[1].0, at(2026, 3, 9, 0, 15));
}

const TEST_TARIFF: &str = r#"
name = "test"
currency = "X"
basic_charge = 5000
demand_charge = 1000
demand_periods = ["peak"]
tax_percent = 10
holidays = ["2026-03-10"]
[[seasons]]
name = "all"
months = [1,2,3,4,5,6,7,8,9,10,11,12]
default_rate = 100
periods = [{ name = "peak", rate = 200, hours = [[11, 12]], days = "weekday" }]
"#;

#[test]
fn tou_cost_matches_hand_calculation() {
    let t = Tariff::parse(TEST_TARIFF).unwrap();
    // Monday 2026-03-09: 10-11 h at 100 kW, 11-12 h at 200 kW. Saturday 2026-03-14: 11-12 h at 300 kW.
    let mut ts = Vec::new();
    let mut kw = Vec::new();
    for q in 1..=8 {
        ts.push(at(2026, 3, 9, 10, 0) + q * 900);
        kw.push(if q <= 4 { 100.0 } else { 200.0 });
    }
    let c1 = convert(&ts, &kw, Kind::Kw, false, None);
    let sat: Vec<i64> = (1..=4).map(|q| at(2026, 3, 14, 11, 0) + q * 900).collect();
    let c2 = convert(&sat, &[300.0; 4], Kind::Kw, false, None);
    let mut ivs = c1.intervals.clone();
    ivs.extend(c2.intervals);
    let b = analysis::bill(&ivs, &t, 900);
    // energy: 100 kWh x 100 + 200 kWh x 200 + 300 kWh x 100 (weekend = off-peak) = 80 000
    assert!(close(b.energy_cost, 80_000.0), "{b:?}");
    assert!(close(b.energy_by_period["peak"].0, 200.0));
    // demand counted only in the peak period: 200 kW x 1000 (the 300 kW Saturday peak is off-peak)
    assert!(close(b.demand_kw, 200.0) && close(b.demand_cost, 200_000.0));
    // (80 000 + 200 000 + 5 000) x 1.10
    assert!(close(b.tax, 28_500.0) && close(b.total, 313_500.0));
    // A listed holiday is billed off-peak.
    assert_eq!(t.classify(at(2026, 3, 10, 11, 30)).0, "off-peak");
    assert_eq!(t.classify(at(2026, 3, 11, 11, 30)), ("peak", 200.0));
    // The shipped example tariff is valid.
    assert!(Tariff::parse(analysis::EXAMPLE_TARIFF).unwrap().name.contains("made-up"));
}

fn day(date: &str, wd: &'static str, kwh: f64) -> Day {
    Day { date: date.into(), weekday: wd, kwh, peak_kw: 0.0, peak_time: String::new(), coverage: 1.0, co2_kg: None }
}

#[test]
fn anomaly_days_vs_same_weekday() {
    let days = vec![
        day("2026-03-02", "Mon", 1000.0),
        day("2026-03-09", "Mon", 1010.0),
        day("2026-03-16", "Mon", 990.0),
        day("2026-03-23", "Mon", 1500.0), // HVAC left on
        day("2026-03-30", "Mon", 1005.0),
        day("2026-03-07", "Sat", 300.0),
        day("2026-03-14", "Sat", 310.0),
        day("2026-03-21", "Sat", 305.0),
        day("2026-03-28", "Sat", 295.0),
    ];
    let a = analysis::anomalies(&days, 3.0);
    assert_eq!(a.len(), 1, "{a:?}");
    assert_eq!((a[0].date.as_str(), a[0].direction), ("2026-03-23", "high"));
    // median of the other Mondays = 1002.5; MAD = 5 -> sigma 7.413, floored to 2 % of median = 20.05
    assert!(close(a[0].expected_kwh, 1002.5));
    assert!(close(a[0].sigma, 20.05));
    // Too few comparable days: nothing is flagged.
    assert!(analysis::anomalies(&days[5..7], 3.0).is_empty());
}

#[test]
fn end_to_end_metrics_and_co2() {
    // Two days at a flat 100 kW then one day at 50 kW, 15-minute data.
    let t: Vec<i64> = (1..=288).map(|i| at(2026, 3, 9, 0, 0) + i * 900).collect();
    let v: Vec<f64> = (0..288).map(|i| if i < 192 { 100.0 } else { 50.0 }).collect();
    let c = convert(&t, &v, Kind::Kw, false, None);
    let r = analysis::analyze("x", &c, &Options { tariff: None, co2_factor: Some(0.5), sigma: 3.0 }).unwrap();
    assert!(close(r.total_kwh, 2400.0 + 2400.0 + 1200.0));
    assert_eq!(r.days, 3);
    assert!(close(r.peak.kw, 100.0));
    assert!(close(r.load_factor, (6000.0 / 72.0) / 100.0));
    assert!(close(r.base_load_kw, 50.0));
    assert!(close(r.co2_total_kg.unwrap(), 3000.0));
    assert!(close(r.daily[2].kwh, 1200.0));
    assert_eq!(r.heatmap[0].1[0], Some(100.0));
}

#[test]
fn timestamps_and_calendar() {
    use energylens::time::{day_of, parse_ts, weekday};
    let base = at(2026, 3, 9, 15, 5);
    for s in ["2026-03-09 15:05", "2026/03/09 15:05:00", "2026-03-09 오후 3:05:00", "2026년 3월 9일 15시 05분", "03/09/2026 3:05 PM", "2026-03-09T15:05:00+09:00"] {
        assert_eq!(parse_ts(s).unwrap().local, base, "{s}");
    }
    assert_eq!(weekday(day_of(base)), 0); // 2026-03-09 is a Monday
    assert_eq!(weekday(day_of(at(2026, 3, 15, 0, 0))), 6);
}
