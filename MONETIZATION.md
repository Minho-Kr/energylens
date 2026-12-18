# Monetization — energylens

## English

**Who pays:** facility and energy managers of offices, factories, hospitals and campuses who receive 15-minute meter data (AMI portals, BMS power meters) but no clear picture of where the bill comes from; ESCOs and energy consultants who prepare audit and savings reports; BMS integrators who want a quick energy report to hand over with a project.

**Model:** free CLI (this repo, binary releases) + paid **energylens Pro** desktop app sold as a one-time license (e.g. Gumroad or Lemon Squeezy; Microsoft Store for the Windows build). Optional paid service: preparing a tariff file for a customer's contract.

**Suggested price:** CLI free; Pro around USD 59 one-time per seat; a consultant license (white-label reports, many sites) around USD 249. These are starting points to test, not researched figures.

**Pro ideas:**
1. Multi-meter portfolio: compare sites and sub-meters side by side, kWh/m² intensity, ranking of buildings.
2. "What if" tariff and demand analysis: compare two tariffs on the same data, simulate peak shaving (e.g. limit demand to X kW) and show the saving per month.
3. Branded PDF/HTML report with the consultant's logo, savings opportunities list and a before/after (baseline vs. reporting period) comparison.

**To do before launch (your steps):**
- [ ] Test with real exports from 2–3 meters/portals you use (including a KEPCO/AMI-style export if you have one) and fix any format that is not detected.
- [ ] Write tariff files for the contracts you work with from the official tariff documents yourself; keep the shipped example clearly marked as made-up.
- [ ] Choose the emission factor guidance to recommend (official source for your country/year) and link it in the README.
- [ ] Decide the Pro feature list and price; set up the store page (check the store's fees and payout terms yourself).
- [ ] Build signed release binaries for Windows/macOS/Linux and publish them on the GitHub releases page.
- [ ] Add a disclaimer to the Pro build: cost and CO2 figures are estimates, not a bill.

## 한국어

**누가 돈을 내나요:** 15분 계량 데이터(AMI 포털, BMS 전력량계)는 받지만 요금이 어디서 나오는지 한눈에 보기 어려운 사무소·공장·병원·캠퍼스의 시설/에너지 담당자예요. 진단·절감 보고서를 쓰는 ESCO와 에너지 컨설턴트, 프로젝트 인계 때 간단한 에너지 리포트를 함께 주고 싶은 BMS 시공사도 대상이에요.

**모델:** 무료 CLI(이 저장소, 바이너리 배포) + 유료 **energylens Pro** 데스크톱 앱을 일회성 라이선스로 판매해요(예: Gumroad, Lemon Squeezy, Windows 빌드는 Microsoft Store). 고객 계약에 맞춘 요금 파일 작성은 유료 서비스로 제공할 수 있어요.

**제안 가격:** CLI 무료, Pro 1인 일회성 약 USD 59, 컨설턴트 라이선스(화이트라벨 리포트, 다수 현장) 약 USD 249. 조사한 수치가 아니라 시험해 볼 출발점이에요.

**Pro 아이디어:**
1. 다중 계량기 포트폴리오: 현장과 서브미터를 나란히 비교하고 kWh/m² 원단위, 건물 순위를 보여 줘요.
2. "만약에" 요금·수요 분석: 같은 데이터로 두 요금제를 비교하고, 피크 저감(예: 수요를 X kW로 제한)을 시뮬레이션해 월별 절감액을 보여 줘요.
3. 컨설턴트 로고가 들어간 PDF/HTML 리포트, 절감 기회 목록, 기준 기간과 보고 기간 비교.

**출시 전 할 일 (직접 하실 단계):**
- [ ] 사용 중인 계량기/포털 2~3곳의 실제 내보내기 파일(가능하면 한전/AMI 형식 포함)로 시험하고 감지되지 않는 형식을 고쳐요.
- [ ] 다루는 계약의 요금 파일은 공식 요금표 문서를 보고 직접 작성해요. 함께 배포하는 예시는 임의의 숫자라는 표시를 계속 분명히 유지해요.
- [ ] 권장할 배출계수 안내(해당 국가/연도의 공식 출처)를 정하고 README에 링크해요.
- [ ] Pro 기능 목록과 가격을 정하고 스토어 페이지를 만들어요(스토어 수수료와 정산 조건은 직접 확인해 주세요).
- [ ] Windows/macOS/Linux용 서명된 릴리스 바이너리를 만들어 GitHub releases에 올려요.
- [ ] Pro 빌드에 "요금과 CO2 수치는 추정값이며 청구서가 아니에요"라는 고지를 넣어요.
