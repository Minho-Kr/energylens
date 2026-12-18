[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md)

# energylens — 계량 데이터를 kWh, 최대 수요전력, 요금, CO2까지 한 장의 리포트로

energylens는 전력량계, AMI 포털, BMS가 내보내는 구간(interval) CSV — 15분 kW, 구간 kWh, 누적 kWh 지침 — 를 읽어 일별·월별 kWh, 최대 수요전력과 발생 시각, 부하율, 기저부하, 평일/주말 부하 패턴으로 바꿔 줘요. 요금 파일을 넣으면 계시별(TOU) 시간대, 기본요금, 수요요금을 적용해 요금을 추정하고, 배출계수를 넣으면 CO2도 추정해요. `energylens report`는 이 모든 내용을 시설 담당자에게 메일로 보낼 수 있는 HTML 파일 한 장으로 만들어 줘요.

## 핵심 기능

- **작은 TOML 파일로 쓰는 요금 엔진이에요.** 월별 계절, 시간대와 평일/주말로 나뉘는 계시별 구간, 공휴일, 전력량 요금, 특정 시간대로 한정할 수 있는 수요요금, 기본요금, 세금을 달력 월 단위로 계산하고 시간대별 내역도 보여 줘요. 함께 들어 있는 `examples/tariff.example.toml`은 **임의로 만든 숫자로 된 예시이며 실제 전력회사 요금표가 아니에요**.
- **CO2 추정**은 직접 정한 배출계수(`--co2-factor` 또는 요금 파일의 `co2_kg_per_kwh`)로 계산해요. 예시 값 0.45 kg/kWh는 예시일 뿐이니, 해당 전력망과 연도의 공식 계수를 쓰세요.
- **HTML 한 장짜리 리포트**: 날짜 × 시간 히트맵, 월별 막대 그래프, 월별 요금 표, 평일/주말 부하 패턴, 최대 수요 상위 10개, 그리고 **이상 사용일** — 같은 요일의 다른 날들과 비교해 사용량이 robust sigma 기준 N배 이상 벗어난 날(주말 내내 켜 둔 설비, 공휴일, 계량기 정지 등)을 보여 줘요.

## 기능

- 값의 종류를 자동으로 판별해요: kW 수요, 구간 kWh, 누적 지침(`kW`, `kWh`, `register`, `누적` 같은 헤더 단어와 데이터 모양으로 판단). `--kind`로 직접 지정할 수도 있어요.
- 누적 지침: 자릿수 넘침(예: 999 999 → 0)을 감지해 올바르게 계산하고, 넘침으로 볼 수 없는 하락은 계량기 리셋/교체로 보고해요. 빠진 검침값은 공백 구간에 고르게 나누고 추정값으로 표시해요.
- 타임스탬프는 기본적으로 구간 종료 시각으로 봐요(대부분의 계량기 방식). 구간 시작 시각이라면 `--interval-start`를 쓰세요.
- 최대 수요전력은 15분 창으로 계산해요(5분 데이터는 15분으로 평균, 1시간 데이터는 1시간 단위).
- 부하율(평균 ÷ 최대), 기저부하(수요 창의 5번째 백분위수), 온전한 하루 기준 평균 kWh.
- CSV 입력: `,` `;` 탭 `|` 구분자, 헤더 위의 메타데이터 줄, 날짜·시간 분리 열, 천 단위 구분 기호, UTF-8 또는 CP949(한글 엑셀 내보내기), ISO / 한국어(`오후 3:05`, `2026년 3월 9일`) / 미국식 날짜.
- `--from` / `--until`로 기간을 정할 수 있고, `--to text|json|csv`와 `--table daily|monthly|intervals`를 지원해요.

## 설치

```sh
cargo build --release
# binary: target/release/energylens  (energylens.exe on Windows)
```

## 사용법

```sh
energylens summary examples/office_15min_kw.csv
energylens init-tariff -o my-tariff.toml        # example with made-up numbers; enter your contract
energylens summary examples/office_15min_kw.csv -t examples/tariff.example.toml
energylens summary examples/register_kwh_cp949.csv --co2-factor 0.45
energylens summary examples/office_15min_kw.csv -t examples/tariff.example.toml --to csv --table monthly -o monthly.csv
energylens summary examples/office_15min_kw.csv --to json > summary.json
energylens report examples/office_15min_kw.csv -t examples/tariff.example.toml --from 2026-02-01 --until 2026-03-01 -o report.html
```


`examples/`에는 이 README를 위해 만든 합성 데이터가 들어 있어요. 사무소 건물의 12주치 15분 kW 데이터(공휴일, 냉난방을 밤새 켜 둔 날, 추운 아침의 최대 수요 포함), 자릿수 넘침·한 시간 누락·계량기 교체가 들어 있는 CP949 누적 kWh 지침 2주치, 예시 요금 파일, 그리고 마지막 명령의 결과물인 `report.html`이에요.

출력 예시:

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

("CO2" 줄은 예시 요금 파일의 예시 계수를 쓴 결과예요. 위의 요금 수치는 모두 임의로 만든 예시 단가로 계산한 값이에요.)

### 요금 파일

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

참고: 요금은 검침 주기가 아니라 달력 월 단위로 계산하고, 수요요금은 일부만 있는 달에도 전액 적용해요. 시간은 파일에 적힌 현지 시각 그대로 써요(시간대 오프셋은 읽기만 하고 적용하지 않아요). 모든 요금은 추정값이니 실제 청구서와 꼭 비교해 보세요.

## 라이선스

[Apache License 2.0](LICENSE-APACHE)과 [MIT 라이선스](LICENSE-MIT) 중 원하는 쪽을 골라 쓸 수 있어요.
