//! Self-contained HTML report with inline SVG charts (no scripts, no external files).

use crate::analysis::{n, Report};
use std::fmt::Write;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Sequential blue scale, t in [0, 1].
fn color(t: f64) -> String {
    let t = t.clamp(0.0, 1.0);
    let (a, b) = ((239.0, 246.0, 255.0), (8.0, 48.0, 107.0));
    format!("#{:02x}{:02x}{:02x}", (a.0 + (b.0 - a.0) * t) as u8, (a.1 + (b.1 - a.1) * t) as u8, (a.2 + (b.2 - a.2) * t) as u8)
}

fn heatmap(r: &Report) -> String {
    let rows = r.heatmap.len().max(1);
    let ch = (560.0 / rows as f64).clamp(3.0, 16.0);
    let (cw, left, top) = (30.0, 92.0, 22.0);
    let w = left + cw * 24.0 + 20.0;
    let h = top + ch * rows as f64 + 40.0;
    let max = r.heatmap.iter().flat_map(|(_, v)| v.iter().flatten()).cloned().fold(0.0, f64::max).max(1e-9);
    let mut s = format!("<svg viewBox=\"0 0 {w} {h}\" class=chart role=img aria-label=\"Hourly energy heatmap\">");
    for hr in 0..24 {
        let _ = write!(s, "<text x=\"{}\" y=\"14\" class=ax text-anchor=middle>{hr}</text>", left + cw * hr as f64 + cw / 2.0);
    }
    let label_every = ((12.0 / ch).ceil() as usize).max(1);
    for (i, (date, vals)) in r.heatmap.iter().enumerate() {
        let y = ((top + ch * i as f64) * 10.0).round() / 10.0;
        let ch = (ch * 10.0).ceil() / 10.0;
        if i % label_every == 0 {
            let _ = write!(s, "<text x=\"{}\" y=\"{}\" class=ax text-anchor=end>{date}</text>", left - 6.0, y + ch.min(12.0) - 1.0);
        }
        for (hr, v) in vals.iter().enumerate() {
            let x = left + cw * hr as f64;
            match v {
                Some(v) => {
                    let _ = write!(s, "<rect x=\"{x}\" y=\"{y}\" width=\"{cw}\" height=\"{ch}\" fill=\"{}\"><title>{date} {hr:02}h {} kWh</title></rect>", color(v / max), n(*v, 1));
                }
                None => {
                    let _ = write!(s, "<rect x=\"{x}\" y=\"{y}\" width=\"{cw}\" height=\"{ch}\" fill=\"#f3f4f6\"><title>{date} {hr:02}:00 — no data</title></rect>");
                }
            }
        }
    }
    let ly = top + ch * rows as f64 + 14.0;
    for k in 0..10 {
        let _ = write!(s, "<rect x=\"{}\" y=\"{ly}\" width=\"24\" height=\"10\" fill=\"{}\"/>", left + 24.0 * k as f64, color(k as f64 / 9.0));
    }
    let _ = write!(s, "<text x=\"{}\" y=\"{}\" class=ax>0 … {} kWh per hour</text></svg>", left + 250.0, ly + 9.0, n(max, 1));
    s
}

fn bars(r: &Report) -> String {
    let (w, h, l, b, t) = (760.0, 260.0, 70.0, 40.0, 16.0);
    let k = r.monthly.len().max(1) as f64;
    let max = r.monthly.iter().map(|m| m.kwh).fold(0.0, f64::max).max(1e-9);
    let bw = ((w - l - 20.0) / k).min(90.0);
    let mut s = format!("<svg viewBox=\"0 0 {w} {h}\" class=chart role=img aria-label=\"Monthly energy\">");
    for i in 0..=4 {
        let v = max * i as f64 / 4.0;
        let y = h - b - (h - b - t) * i as f64 / 4.0;
        let _ = write!(s, "<line x1=\"{l}\" x2=\"{}\" y1=\"{y}\" y2=\"{y}\" class=\"grid\"/><text x=\"{}\" y=\"{}\" class=ax text-anchor=end>{}</text>", w - 10.0, l - 6.0, y + 4.0, n(v, 0));
    }
    for (i, m) in r.monthly.iter().enumerate() {
        let bh = (h - b - t) * m.kwh / max;
        let x = l + 10.0 + bw * i as f64;
        let cost = m.bill.as_ref().map(|b| format!(", cost {}", n(b.total, 0))).unwrap_or_default();
        let _ = write!(
            s,
            "<rect x=\"{x}\" y=\"{}\" width=\"{}\" height=\"{bh}\" fill=\"#2563eb\" rx=2><title>{} — {} kWh, peak {} kW{cost}</title></rect><text x=\"{}\" y=\"{}\" class=ax text-anchor=middle>{}</text><text x=\"{}\" y=\"{}\" class=val text-anchor=middle>{}</text>",
            h - b - bh,
            bw * 0.7,
            m.month,
            n(m.kwh, 0),
            n(m.peak_kw, 1),
            x + bw * 0.35,
            h - b + 16.0,
            m.month,
            x + bw * 0.35,
            h - b - bh - 4.0,
            n(m.kwh, 0)
        );
    }
    s + "</svg>"
}

fn profiles(r: &Report) -> String {
    let (w, h, l, b, t) = (760.0, 240.0, 60.0, 36.0, 16.0);
    let max = r.weekday_profile_kw.iter().chain(&r.weekend_profile_kw).cloned().fold(0.0, f64::max).max(1e-9);
    let pw = w - l - 20.0;
    let mut s = format!("<svg viewBox=\"0 0 {w} {h}\" class=chart role=img aria-label=\"Average daily load profile\">");
    for i in 0..=4 {
        let y = h - b - (h - b - t) * i as f64 / 4.0;
        let _ = write!(s, "<line x1=\"{l}\" x2=\"{}\" y1=\"{y}\" y2=\"{y}\" class=\"grid\"/><text x=\"{}\" y=\"{}\" class=ax text-anchor=end>{}</text>", w - 20.0, l - 6.0, y + 4.0, n(max * i as f64 / 4.0, 0));
    }
    for hr in (0..24).step_by(3) {
        let _ = write!(s, "<text x=\"{}\" y=\"{}\" class=ax text-anchor=middle>{hr:02}:00</text>", l + pw * (hr as f64 + 0.5) / 24.0, h - b + 16.0);
    }
    for (p, c, name) in [(&r.weekday_profile_kw, "#2563eb", "Weekdays"), (&r.weekend_profile_kw, "#ea580c", "Weekends &amp; holidays")] {
        let pts: Vec<String> = p.iter().enumerate().map(|(i, v)| format!("{:.1},{:.1}", l + pw * (i as f64 + 0.5) / 24.0, h - b - (h - b - t) * v / max)).collect();
        let _ = write!(s, "<polyline points=\"{}\" fill=none stroke=\"{c}\" stroke-width=2.5><title>{name}</title></polyline>", pts.join(" "));
    }
    let _ = write!(s, "<rect x=\"{}\" y=\"4\" width=12 height=4 fill=\"#2563eb\"/><text x=\"{}\" y=\"10\" class=ax>Weekdays</text><rect x=\"{}\" y=\"4\" width=12 height=4 fill=\"#ea580c\"/><text x=\"{}\" y=\"10\" class=ax>Weekends &amp; holidays</text></svg>", w - 300.0, w - 284.0, w - 200.0, w - 184.0);
    s
}

pub fn render(r: &Report, title: &str) -> String {
    let mut cards = vec![
        ("Total energy", format!("{} kWh", n(r.total_kwh, 0))),
        ("Peak demand", format!("{} kW", n(r.peak.kw, 1))),
        ("Peak at", r.peak.time.clone()),
        ("Load factor", format!("{:.1} %", r.load_factor * 100.0)),
        ("Base load", format!("{} kW", n(r.base_load_kw, 1))),
        ("Avg per day", format!("{} kWh", n(r.avg_daily_kwh, 0))),
    ];
    if let Some(c) = r.cost_total {
        cards.push(("Estimated cost", format!("{} {}", n(c, 0), r.currency.clone().unwrap_or_default())));
    }
    if let Some(c) = r.co2_total_kg {
        cards.push(("CO2 estimate", format!("{} t", n(c / 1000.0, 2))));
    }
    let mut h = String::new();
    let _ = write!(
        h,
        r#"<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{t}</title>
<style>body{{font:14px system-ui,-apple-system,"Segoe UI","Malgun Gothic",sans-serif;margin:24px auto;max-width:1060px;padding:0 16px;color:#1f2328}}
h1{{font-size:22px;margin:0 0 4px}}h2{{font-size:16px;margin:30px 0 8px}}.sub{{color:#59636e}}
.cards{{display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:10px;margin:16px 0}}.card{{border:1px solid #d1d9e0;border-radius:8px;padding:10px 12px}}
.card b{{display:block;font-size:18px;margin-top:2px}}.card span{{color:#59636e;font-size:12px}}
.chart{{width:100%;height:auto;max-width:860px}}.ax{{font-size:11px;fill:#59636e}}.val{{font-size:11px;fill:#1f2328}}.grid{{stroke:#e6e9ed}}
table{{border-collapse:collapse;font-size:13px;margin-top:4px}}td,th{{border-bottom:1px solid #e6e9ed;padding:4px 10px;text-align:left}}th{{background:#f6f8fa}}
.num{{text-align:right;font-variant-numeric:tabular-nums}}.note{{background:#fff8c5;border:1px solid #d4a72c;border-radius:6px;padding:8px 12px;margin:12px 0}}
.high{{color:#cf222e;font-weight:600}}.low{{color:#0969da;font-weight:600}}</style></head><body>
<h1>{t}</h1><div class=sub>{src} · {kind} · {iv} min interval · {s} .. {e} ({d} days)</div>"#,
        t = esc(title),
        src = esc(&r.source),
        kind = esc(&r.kind),
        iv = r.interval_minutes,
        s = r.start,
        e = r.end,
        d = r.days
    );
    if let Some(note) = &r.tariff_note {
        let _ = write!(h, "<div class=note><b>Tariff:</b> {} — {}</div>", esc(r.tariff.as_deref().unwrap_or("")), esc(note));
    }
    if let Some(f) = r.co2_factor_kg_per_kwh {
        let _ = write!(h, "<div class=note>CO2 is an estimate: kWh × {f} kg CO2/kWh (user-set emission factor). Check the official factor for your grid and year.</div>");
    }
    h.push_str("<div class=cards>");
    for (k, v) in &cards {
        let _ = write!(h, "<div class=card><span>{k}</span><b>{}</b></div>", esc(v));
    }
    h.push_str("</div>");
    let _ = write!(h, "<h2>Energy by day and hour (kWh)</h2>{}", heatmap(r));
    let _ = write!(h, "<h2>Monthly energy</h2>{}", bars(r));
    h.push_str("<table><thead><tr><th>Month</th><th>Days</th><th class=num>kWh</th><th class=num>Peak kW</th><th>Peak time</th><th class=num>Load factor</th>");
    if r.co2_total_kg.is_some() {
        h.push_str("<th class=num>CO2 t</th>");
    }
    if r.cost_total.is_some() {
        h.push_str("<th class=num>Energy</th><th class=num>Demand</th><th class=num>Basic</th><th class=num>Tax</th><th class=num>Total</th>");
    }
    h.push_str("</tr></thead><tbody>");
    for m in &r.monthly {
        let _ = write!(h, "<tr><td>{}</td><td>{}</td><td class=num>{}</td><td class=num>{}</td><td>{}</td><td class=num>{:.1} %</td>", m.month, m.days, n(m.kwh, 1), n(m.peak_kw, 1), m.peak_time, m.load_factor * 100.0);
        if let Some(c) = m.co2_kg {
            let _ = write!(h, "<td class=num>{}</td>", n(c / 1000.0, 2));
        }
        if let Some(b) = &m.bill {
            let periods: Vec<String> = b.energy_by_period.iter().map(|(p, (k, c))| format!("{p}: {} kWh = {}", n(*k, 0), n(*c, 0))).collect();
            let _ = write!(h, "<td class=num title=\"{}\">{}</td><td class=num>{} ({} kW)</td><td class=num>{}</td><td class=num>{}</td><td class=num><b>{}</b></td>", esc(&periods.join("; ")), n(b.energy_cost, 0), n(b.demand_cost, 0), n(b.demand_kw, 1), n(b.basic, 0), n(b.tax, 0), n(b.total, 0));
        }
        h.push_str("</tr>");
    }
    h.push_str("</tbody></table>");
    let _ = write!(h, "<h2>Average daily load profile (kW)</h2>{}", profiles(r));
    let _ = write!(h, "<h2>Top {} demand peaks ({} min)</h2><table><thead><tr><th>#</th><th>Time</th><th class=num>kW</th></tr></thead><tbody>", r.top_peaks.len(), r.demand_window_minutes);
    for (i, p) in r.top_peaks.iter().enumerate() {
        let _ = write!(h, "<tr><td>{}</td><td>{}</td><td class=num>{}</td></tr>", i + 1, p.time, n(p.kw, 1));
    }
    h.push_str("</tbody></table><h2>Anomaly days (vs. same weekday)</h2>");
    if r.anomalies.is_empty() {
        h.push_str("<p>No day stands out from the other days with the same weekday.</p>");
    } else {
        h.push_str("<table><thead><tr><th>Date</th><th>Day</th><th class=num>kWh</th><th class=num>Typical kWh</th><th class=num>Sigma</th><th></th></tr></thead><tbody>");
        for a in &r.anomalies {
            let _ = write!(h, "<tr><td>{}</td><td>{}</td><td class=num>{}</td><td class=num>{}</td><td class=num>{:+.1}</td><td class={}>{}</td></tr>", a.date, a.weekday, n(a.kwh, 1), n(a.expected_kwh, 1), a.z, a.direction, a.direction);
        }
        h.push_str("</tbody></table>");
    }
    if !r.events.is_empty() || r.missing_intervals > 0 {
        let _ = write!(h, "<h2>Data notes</h2><p>{} interval(s) missing or estimated.</p><table><thead><tr><th>At</th><th>Event</th><th>Detail</th></tr></thead><tbody>", r.missing_intervals);
        for e in r.events.iter().take(50) {
            let _ = write!(h, "<tr><td>{}</td><td>{}</td><td>{}</td></tr>", e.at, e.kind, esc(&e.detail));
        }
        h.push_str("</tbody></table>");
    }
    h.push_str("<p class=sub>Generated by energylens. Hover cells and bars for values. Costs are estimates from the tariff file, by calendar month.</p></body></html>\n");
    h
}
