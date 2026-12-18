use anyhow::{bail, Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use energylens::analysis::{self, Options, Report, Tariff};
use energylens::meter::{self, Kind};
use energylens::time::{fmt_ts, parse_ts};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "energylens", version, about = "Meter data to kWh, peak demand, cost and CO2 in one report")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Clone, Copy, ValueEnum)]
enum KindArg {
    Auto,
    Kw,
    Kwh,
    Register,
}

#[derive(Args)]
struct Input {
    /// Interval meter CSV (UTF-8 or CP949)
    file: PathBuf,
    /// Value column name (default: first numeric column)
    #[arg(long)]
    column: Option<String>,
    /// What the values are: kW demand, interval kWh, or a cumulative kWh register
    #[arg(long, value_enum, default_value = "auto")]
    kind: KindArg,
    /// Timestamps mark the START of each interval (default: interval end, as most meters export)
    #[arg(long)]
    interval_start: bool,
    /// Register rollover value, e.g. 1000000 (default: next power of ten)
    #[arg(long)]
    rollover: Option<f64>,
    /// Tariff TOML (time-of-use periods, demand and basic charge); see `energylens init-tariff`
    #[arg(long, short)]
    tariff: Option<PathBuf>,
    /// Emission factor in kg CO2 per kWh (overrides the tariff file's co2_kg_per_kwh)
    #[arg(long)]
    co2_factor: Option<f64>,
    /// Only analyse intervals starting on or after this date/time (e.g. 2026-02-01)
    #[arg(long)]
    from: Option<String>,
    /// Only analyse intervals starting before this date/time (exclusive)
    #[arg(long)]
    until: Option<String>,
    /// Flag days more than this many (robust) standard deviations from the same weekday
    #[arg(long, default_value_t = 3.0)]
    sigma: f64,
}

#[derive(Clone, Copy, ValueEnum)]
enum Fmt {
    Text,
    Json,
    Csv,
}

#[derive(Clone, Copy, ValueEnum)]
enum Table {
    Daily,
    Monthly,
    Intervals,
}

#[derive(Subcommand)]
enum Cmd {
    /// Print kWh, peak demand, load factor, profiles, cost and CO2
    Summary {
        #[command(flatten)]
        input: Input,
        #[arg(long, value_enum, default_value = "text")]
        to: Fmt,
        /// Table written by --to csv
        #[arg(long, value_enum, default_value = "daily")]
        table: Table,
        /// Output file (default stdout)
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Self-contained HTML report: heatmap, monthly bars, peaks, anomaly days, cost
    Report {
        #[command(flatten)]
        input: Input,
        #[arg(short, long, default_value = "report.html")]
        output: PathBuf,
        #[arg(long)]
        title: Option<String>,
    },
    /// Write the example tariff (made-up numbers) to edit
    InitTariff {
        #[arg(short, long, default_value = "tariff.toml")]
        output: PathBuf,
    },
}

fn run(input: &Input) -> Result<(Report, energylens::meter::Conversion)> {
    let r = meter::load(&input.file, input.column.as_deref())?;
    let kind = match input.kind {
        KindArg::Auto => meter::detect_kind(&r.column, &r.v),
        KindArg::Kw => Kind::Kw,
        KindArg::Kwh => Kind::IntervalKwh,
        KindArg::Register => Kind::Register,
    };
    eprintln!("{}: column '{}', {} readings, {}, detected {}", input.file.display(), r.column, r.t.len(), r.encoding, kind.label());
    let mut conv = meter::convert(&r.t, &r.v, kind, input.interval_start, input.rollover);
    let bound = |s: &Option<String>| -> Result<Option<i64>> { s.as_deref().map(|x| parse_ts(x).map(|t| t.local).with_context(|| format!("bad date '{x}'"))).transpose() };
    let (from, until) = (bound(&input.from)?, bound(&input.until)?);
    conv.intervals.retain(|i| from.is_none_or(|f| i.start >= f) && until.is_none_or(|u| i.start < u));
    if conv.intervals.is_empty() {
        bail!("no intervals in the selected period");
    }
    let tariff = input.tariff.as_ref().map(|p| Tariff::load(p)).transpose()?;
    if let Some(f) = input.co2_factor {
        if !(0.0..=5.0).contains(&f) {
            bail!("--co2-factor {f} looks wrong (expected kg CO2 per kWh, e.g. 0.45)");
        }
    }
    let name = input.file.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let rep = analysis::analyze(&name, &conv, &Options { tariff: tariff.as_ref(), co2_factor: input.co2_factor, sigma: input.sigma })?;
    Ok((rep, conv))
}

fn csv_table(r: &Report, conv: &energylens::meter::Conversion, t: Table) -> String {
    let opt = |v: Option<f64>| v.map(|x| format!("{x:.3}")).unwrap_or_default();
    let mut s = String::new();
    match t {
        Table::Daily => {
            s += "date,weekday,kwh,peak_kw,peak_time,coverage,co2_kg\n";
            for d in &r.daily {
                s += &format!("{},{},{:.3},{:.3},{},{:.3},{}\n", d.date, d.weekday, d.kwh, d.peak_kw, d.peak_time, d.coverage, opt(d.co2_kg));
            }
        }
        Table::Monthly => {
            s += "month,days,kwh,peak_kw,peak_time,load_factor,co2_kg,energy_cost,demand_kw,demand_cost,basic,tax,total\n";
            for m in &r.monthly {
                let b = m.bill.as_ref();
                s += &format!(
                    "{},{},{:.3},{:.3},{},{:.4},{},{},{},{},{},{},{}\n",
                    m.month, m.days, m.kwh, m.peak_kw, m.peak_time, m.load_factor, opt(m.co2_kg),
                    opt(b.map(|b| b.energy_cost)), opt(b.map(|b| b.demand_kw)), opt(b.map(|b| b.demand_cost)), opt(b.map(|b| b.basic)), opt(b.map(|b| b.tax)), opt(b.map(|b| b.total))
                );
            }
        }
        Table::Intervals => {
            s += "start,end,kwh,kw,estimated\n";
            for i in &conv.intervals {
                s += &format!("{},{},{:.4},{:.3},{}\n", fmt_ts(i.start, 0), fmt_ts(i.start + i.dur, 0), i.kwh, i.kw(), i.estimated);
            }
        }
    }
    s
}

fn main() -> Result<()> {
    match Cli::parse().cmd {
        Cmd::Summary { input, to, table, output } => {
            let (r, conv) = run(&input)?;
            let text = match to {
                Fmt::Text => analysis::text(&r),
                Fmt::Json => serde_json::to_string_pretty(&r)? + "\n",
                Fmt::Csv => csv_table(&r, &conv, table),
            };
            match output {
                Some(p) => std::fs::write(&p, text).with_context(|| format!("writing {}", p.display()))?,
                None => print!("{text}"),
            }
        }
        Cmd::Report { input, output, title } => {
            let (r, _) = run(&input)?;
            let title = title.unwrap_or_else(|| format!("Energy report — {}", r.source));
            std::fs::write(&output, energylens::html::render(&r, &title)).with_context(|| format!("writing {}", output.display()))?;
            eprintln!("wrote {} ({} days, {} anomaly day(s))", output.display(), r.days, r.anomalies.len());
        }
        Cmd::InitTariff { output } => {
            if output.exists() {
                bail!("{} already exists", output.display());
            }
            std::fs::write(&output, analysis::EXAMPLE_TARIFF)?;
            eprintln!("wrote {} — EXAMPLE with made-up numbers; enter your own contract rates", output.display());
        }
    }
    Ok(())
}
