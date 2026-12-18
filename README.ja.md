[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# energylens — メーターデータを kWh・最大需要電力・料金・CO2 まで 1 枚のレポートに

energylens は、電力量計、AMI ポータル、BMS が出力するインターバル CSV(15 分 kW、区間 kWh、または累積 kWh の指示値)を読み込み、日別・月別 kWh、最大需要電力とその発生時刻、負荷率、ベースロード、平日/休日の負荷プロファイルに変換します。料金ファイルを追加すると時間帯別(TOU)区分・基本料金・デマンド料金を適用して料金を推定し、排出係数を指定すると CO2 も推定します。`energylens report` は、すべてを施設管理者にメールで送れる自己完結型の HTML 1 ページにまとめます。

## 主な特長

- **小さな TOML ファイルで動く料金エンジン。** 月ごとの季節、時刻と平日/休日による時間帯区分、祝日、電力量料金、特定の時間帯に限定できるデマンド料金、基本料金、税を暦月単位で計算し、時間帯別の内訳も出します。同梱の `examples/tariff.example.toml` は**架空の数値による例であり、実在の電力会社の料金ではありません**。
- **CO2 推定**は、ユーザーが設定した排出係数(`--co2-factor` または料金ファイルの `co2_kg_per_kwh`)で計算します。例の 0.45 kg/kWh はあくまで例です。対象の系統と年度の公式係数を使ってください。
- **1 ページの HTML レポート**:日 × 時のヒートマップ、月別の棒グラフ、月別料金表、平日/休日の負荷プロファイル、最大需要の上位 10 件、そして**異常日**(同じ曜日の他の日と比べて使用量がロバストなシグマで N 倍以上離れている日。週末の消し忘れ、祝日、メーター停止など)。

## 機能

- 値の種類を自動判別:kW 需要、区間 kWh、累積指示値(`kW`、`kWh`、`register`、`누적` などのヘッダー語とデータの形から判断)。`--kind` で指定も可能です。
- 累積指示値:桁あふれ(例:999 999 → 0)を検出して正しく計上し、桁あふれとして妥当でない減少はメーターのリセット/交換として報告します。欠測した指示値は欠測区間に均等に配分し、推定値として印を付けます。
- タイムスタンプは既定で区間の終了時刻として扱います(多くのメーターの方式)。開始時刻の場合は `--interval-start` を指定してください。
- 最大需要電力は 15 分窓で計算します(5 分データは 15 分に平均、1 時間データは 1 時間単位)。
- 負荷率(平均 ÷ 最大)、ベースロード(需要窓の 5 パーセンタイル)、欠けのない日の平均 kWh。
- CSV 入力:`,` `;` タブ `|` 区切り、ヘッダー上のメタデータ行、日付と時刻の別列、桁区切り記号、UTF-8 または CP949(韓国語 Excel 出力)、ISO / 韓国語(`오후 3:05`、`2026년 3월 9일`)/ 米国式の日付。
- `--from` / `--until` で期間を指定でき、`--to text|json|csv` と `--table daily|monthly|intervals` に対応します。

## インストール

```sh
cargo build --release
# binary: target/release/energylens  (energylens.exe on Windows)
```

## 使い方

```sh
energylens summary examples/office_15min_kw.csv
energylens init-tariff -o my-tariff.toml        # example with made-up numbers; enter your contract
energylens summary examples/office_15min_kw.csv -t examples/tariff.example.toml
energylens summary examples/register_kwh_cp949.csv --co2-factor 0.45
energylens summary examples/office_15min_kw.csv -t examples/tariff.example.toml --to csv --table monthly -o monthly.csv
energylens summary examples/office_15min_kw.csv --to json > summary.json
energylens report examples/office_15min_kw.csv -t examples/tariff.example.toml --from 2026-02-01 --until 2026-03-01 -o report.html
```


`examples/` には、この README 用に作成した合成データが入っています。オフィスビルの 12 週間分の 15 分 kW データ(祝日、空調を夜通し運転した日、寒い朝のピークを含む)、桁あふれ・1 時間の欠測・メーター交換を含む CP949 の累積 kWh 指示値 2 週間分、例の料金ファイル、そして最後のコマンドの出力 `report.html` です。

出力例:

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

(「CO2」の行は例の料金ファイルにある例の係数を使っています。上の料金はすべて架空の例単価から計算したものです。)

### 料金ファイル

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

補足:料金は検針期間ではなく暦月単位で計算し、デマンド料金は一部しかデータのない月にも全額を適用します。時刻はファイルに書かれた現地時刻のまま扱います(タイムゾーンのオフセットは読み取りますが適用しません)。料金はすべて推定値なので、実際の請求書と必ず照合してください。

## ライセンス

[Apache License 2.0](LICENSE-APACHE) または [MIT License](LICENSE-MIT) のいずれかを選んで利用できます。
