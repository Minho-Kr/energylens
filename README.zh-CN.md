[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# energylens — 把电表数据变成 kWh、最大需量、电费和 CO2 的一页报告

energylens 读取电表、AMI 门户或 BMS 导出的分时段(interval)CSV——15 分钟 kW、区间 kWh 或累计 kWh 读数——并计算每日和每月 kWh、最大需量及其发生时间、负荷率、基础负荷以及工作日/周末负荷曲线。加入电价文件后,它会按分时(TOU)时段、需量电费和基本电费估算电费;设置排放因子后,还会估算 CO2。`energylens report` 会把所有内容写进一个独立的 HTML 页面,可以直接邮件发给设施负责人。

## 核心功能

- **基于小型 TOML 文件的电价引擎。** 支持按月份划分季节、按小时和工作日/周末划分的分时时段、节假日、电度电价、可限定在指定时段的需量电费、基本电费和税费,按自然月计算并给出各时段明细。随附的 `examples/tariff.example.toml` 是**使用虚构数字的示例,并非任何真实电力公司的电价**。
- **CO2 估算**使用你自己设置的排放因子(`--co2-factor` 或电价文件中的 `co2_kg_per_kwh`)。示例值 0.45 kg/kWh 仅为示例,请使用所在电网和年份的官方因子。
- **一页式 HTML 报告**:日期 × 小时热力图、月度柱状图、月度电费表、工作日/周末负荷曲线、前 10 个需量峰值,以及**异常日**——与同一星期几的其他日子相比,用电量偏离超过 N 个稳健 sigma 的日子(周末设备未关、节假日、电表停走等)。

## 功能

- 自动判断数值类型:kW 需量、区间 kWh 或累计读数(根据 `kW`、`kWh`、`register`、`누적` 等表头词以及数据形态判断),也可用 `--kind` 指定。
- 累计读数:检测并正确计算进位回零(如 999 999 → 0);不可能是回零的下降会报告为电表复位/更换;缺失的读数会平均分摊到空缺区间并标记为估算值。
- 默认把时间戳视为区间结束时间(大多数电表的导出方式);如果是区间开始时间,请使用 `--interval-start`。
- 最大需量按 15 分钟窗口计算(5 分钟数据平均为 15 分钟,小时数据按小时)。
- 负荷率(平均 ÷ 最大)、基础负荷(需量窗口的第 5 百分位)、完整日的平均 kWh。
- CSV 输入:`,` `;` 制表符 `|` 分隔符、表头上方的元数据行、日期与时间分列、千位分隔符、UTF-8 或 CP949(韩文 Excel 导出)、ISO / 韩文(`오후 3:05`、`2026년 3월 9일`)/ 美式日期。
- 用 `--from` / `--until` 指定分析时段;支持 `--to text|json|csv` 与 `--table daily|monthly|intervals`。

## 安装

```sh
cargo build --release
# binary: target/release/energylens  (energylens.exe on Windows)
```

## 使用方法

```sh
energylens summary examples/office_15min_kw.csv
energylens init-tariff -o my-tariff.toml        # example with made-up numbers; enter your contract
energylens summary examples/office_15min_kw.csv -t examples/tariff.example.toml
energylens summary examples/register_kwh_cp949.csv --co2-factor 0.45
energylens summary examples/office_15min_kw.csv -t examples/tariff.example.toml --to csv --table monthly -o monthly.csv
energylens summary examples/office_15min_kw.csv --to json > summary.json
energylens report examples/office_15min_kw.csv -t examples/tariff.example.toml --from 2026-02-01 --until 2026-03-01 -o report.html
```


`examples/` 中是为本 README 生成的合成数据:一栋办公楼 12 周的 15 分钟 kW 数据(包含节假日、空调整夜未关的一天和一个寒冷早晨的峰值)、两周的 CP949 累计 kWh 读数(包含一次回零、一小时缺数和一次电表更换)、示例电价文件,以及最后一条命令输出的 `report.html`。

输出示例:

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

("CO2" 一行使用的是示例电价文件中的示例因子。上面的电费数字全部来自虚构的示例电价。)

### 电价文件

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

说明:电费按自然月而不是抄表周期计算,需量电费对只有部分数据的月份也全额计入。时间按文件中写的当地时间处理(会读取时区偏移但不应用)。所有电费都是估算值,请务必与实际账单核对。

## 许可证

可任选 [Apache License 2.0](LICENSE-APACHE) 或 [MIT License](LICENSE-MIT) 使用。
