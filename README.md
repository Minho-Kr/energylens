[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# energylens — Meter data to kWh, peak demand, cost and CO2 in one report

energylens takes the interval CSV your electricity meter, AMI portal or BMS exports — 15-minute kW, interval kWh or a cumulative kWh register — and turns it into daily and monthly kWh, peak demand with its time, load factor, base load and weekday/weekend profiles. Add a tariff file and it estimates the bill with time-of-use periods, demand charge and basic charge; add an emission factor and it estimates CO2. `energylens report` writes everything into one self-contained HTML page you can e-mail to a facility manager.

## Killer features

- **Tariff engine from a small TOML file.** Seasons by month, time-of-use periods by hour and weekday/weekend, holidays, energy rates, a demand charge that can be limited to chosen periods, basic charge and tax — computed per calendar month with a breakdown by period. The shipped `examples/tariff.example.toml` is an **example with made-up numbers, not a real utility rate**.
- **CO2 estimate** with an emission factor you set (`--co2-factor` or `co2_kg_per_kwh` in the tariff file). The example value 0.45 kg/kWh is only an example — use the official factor for your grid and year.
- **One-page HTML report**: day × hour heatmap, monthly bars, monthly cost table, weekday/weekend load profiles, top 10 demand peaks, and **anomaly days** — days whose consumption is more than N robust sigma away from the other days with the same weekday (a weekend left running, a holiday, a meter outage).

## Features

- Detects what the values are: kW demand, interval kWh or a cumulative register (from header words like `kW`, `kWh`, `register`, `누적`, and from the shape of the data). Override with `--kind`.
- Registers: rollover (e.g. 999 999 → 0) is detected and counted correctly; a drop that is not a plausible wrap is reported as a meter reset/replacement; missing readings are spread evenly over the gap and marked as estimated.
- Timestamps are interval-ending by default (what most meters export); use `--interval-start` if yours mark the start.
- Peak demand on 15-minute windows (5-minute data is averaged into 15-minute windows; hourly data uses the hour).
- Load factor (average ÷ peak), base load (5th percentile of demand windows), average kWh per complete day.
- CSV input: `,` `;` tab `|` delimiters, metadata lines above the header, separate date and time columns, thousands separators, UTF-8 or CP949 (Korean Excel exports), ISO / Korean (`오후 3:05`, `2026년 3월 9일`) / US date formats.
- `--from` / `--until` to analyse a period; `--to text|json|csv` with `--table daily|monthly|intervals`.

## Install

```sh
cargo build --release
# binary: target/release/energylens  (energylens.exe on Windows)
```

## Usage

```sh
energylens summary examples/office_15min_kw.csv
energylens init-tariff -o my-tariff.toml        # example with made-up numbers; enter your contract
energylens summary examples/office_15min_kw.csv -t examples/tariff.example.toml
energylens summary examples/register_kwh_cp949.csv --co2-factor 0.45
energylens summary examples/office_15min_kw.csv -t examples/tariff.example.toml --to csv --table monthly -o monthly.csv
energylens summary examples/office_15min_kw.csv --to json > summary.json
energylens report examples/office_15min_kw.csv -t examples/tariff.example.toml --from 2026-02-01 --until 2026-03-01 -o report.html
```

`examples/` contains synthetic data made for this README: 12 weeks of 15-minute kW for an office building (with holidays, a night when HVAC was left on and one cold-morning peak), two weeks of a cumulative kWh register in CP949 with a rollover, a missing hour and a meter replacement, the example tariff, and `report.html` (output of the last command).

Sample output:

```text
$ energylens summary examples/office_15min_kw.csv -t examples/tariff.example.toml
examples/office_15min_kw.csv: column 'Demand (kW)', 8064 readings, UTF-8, detected interval demand (kW)
Source        office_15min_kw.csv (interval demand (kW), 15 min interval)
Period        2026-01-05 00:00 .. 2026-03-30 00:00 (84 days)
Energy        243,065.1 kWh  (avg 2,893.6 kWh/day on complete days)
Peak demand   366.6 kW at 2026-01-26 09:00 (15 min window)
Average load  120.6 kW   load factor 32.9 %   base load 51.2 kW
CO2           109.38 t  (factor 0.45 kg/kWh)
Cost          45,280,756 KRW  (tariff: Example TOU tariff (made-up numbers, not a real utility rate))

Month      kWh          Peak kW  Peak time          LF     Cost
2026-01     81,592.9    366.6  2026-01-26 09:00  34.3%  16,638,117 (energy 11,692,760, demand 2,932,800 x 366.6 kW, basic 500,000, tax 1,512,556)
2026-02     78,778.0    293.7  2026-02-10 11:15  39.9%  15,065,592 (energy 10,846,393, demand 2,349,600 x 293.7 kW, basic 500,000, tax 1,369,599)
2026-03     82,694.1    288.5  2026-03-24 14:15  41.2%  13,577,047 (energy 9,534,770, demand 2,308,000 x 288.5 kW, basic 500,000, tax 1,234,277)

Load profile (avg kW by hour, 00-23):
  weekday  ▃▃▃▃▃▃▃▄▇███▇█████▇▃▃▃▃▃  max 253.9 kW
  weekend  ▆▆▆▆▆▆▆▆▆████████▆▆▆▆▆▆▆  max 81.0 kW

Anomaly days:
  2026-02-11 Wed  4,353.0 kWh vs typical 3,595.4 kWh (+10.5 sigma, high)
  2026-02-12 Thu  4,376.5 kWh vs typical 3,343.9 kWh (+15.4 sigma, high)
  2026-02-16 Mon  1,603.0 kWh vs typical 3,698.8 kWh (-28.3 sigma, low)
  ...

$ energylens summary examples/register_kwh_cp949.csv
...
Meter events:
  2026-03-03 09:30  rollover register wrapped at 1000000 (999984.9 -> 13); counted 28.100 kWh
  2026-03-06 12:45  gap      4 reading(s) missing; 110.60 kWh spread evenly over 5 intervals
  2026-03-11 10:00  reset    register dropped 9809.8 -> 0 (meter reset or replacement); counted 0.000 kWh
```

(The "CO2" line uses the example factor from the example tariff file. All cost figures above come from made-up example rates.)

### Tariff file

```toml
name = "Example TOU tariff (made-up numbers, not a real utility rate)"
currency = "KRW"
basic_charge = 500000            # per calendar month
demand_charge = 8000             # per kW of the month's highest 15-min demand
demand_periods = ["mid", "peak"] # empty = all hours
tax_percent = 10
co2_kg_per_kwh = 0.45            # EXAMPLE emission factor
holidays = ["2026-02-17"]        # billed like weekends

[[seasons]]
name = "winter"
months = [11, 12, 1, 2]
default_rate = 95                # every hour not covered by a period ("off-peak")
periods = [
  { name = "peak", rate = 200, hours = [[10, 12], [17, 20], [22, 23]], days = "weekday" },
  { name = "mid",  rate = 140, hours = [[8, 10], [12, 17], [20, 22]], days = "weekday" },
]
# ... every month must belong to one season
```

Notes: bills are computed per calendar month, not per billing cycle, and a demand charge is applied in full to partial months. Times are local wall-clock time as written in the file (a timezone offset is read but not applied). Treat every cost as an estimate and check it against a real bill.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or [MIT license](LICENSE-MIT) at your option. Unless you explicitly state otherwise, any contribution you submit for inclusion in this project, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
