# DiskLens

**English** | [简体中文](README.zh-CN.md)

DiskLens is a local Windows disk health tool for checking the physical drives inside a PC: health score, S.M.A.R.T. attributes, temperature history, benchmark speed, official specification lookup, two-drive comparison, and optional AI-assisted analysis. The UI is in Simplified Chinese.

> Current version: **0.1.0** · Windows 10 / 11 x64 · Requires Microsoft Edge WebView2 Runtime · **Unsigned build**

All screenshots below are real captures of DiskLens 0.1.0 running on a Windows machine with six physical drives (captured on 2026-12-26). The data, drive models and AI report shown are from that test machine, not mock-ups.

![DiskLens home dashboard with six physical drives, health score, temperature chart and summary cards](docs/screenshots/readme/01-home.png)

---

## Features

### 1. Physical drive overview and health score

- Every detected physical drive gets a card showing its drive letters, type/capacity, model and health status. Cards wrap onto additional rows when there are many drives instead of scrolling sideways.
- Click a card to switch the dashboard to that drive. The toolbar shows the total drive count and a **重新检测** button to rescan manually; while the app is open it also rescans about every five minutes.
- The health score (0–100) is calculated from S.M.A.R.T. warnings, media errors, wear and related readings. Drives are labeled **非常健康 / 需关注 / 危险** or data-insufficient states; if key readings are missing, a score may not be available.
- Click the **i** button on the score card to open **评分依据**, which explains how the current score was derived.

![健康评分 card with score 99 and the score rationale dialog](docs/screenshots/readme/04-score-rationale.png)

> A high score reflects the currently readable attributes only — it does not predict whether or when a drive will fail. Back up important data when warnings appear.

### 2. Temperature trend and drive metrics

- The temperature card shows the current temperature and a trend line for the selected drive. While DiskLens is running, a sample is recorded roughly every five minutes and up to seven days of samples are kept; closing the app stops sampling.
- Hover over the chart to see the exact time and temperature at the nearest sample.

![Temperature card showing current temperature, history chart and hover tooltip](docs/screenshots/readme/03-temperature.png)

- **通电时间**: click the value to toggle between hours and days. Every power-on time in the app switches together and the choice is remembered.
- The second summary card shows total written data (for example `29.3 TB`) when available, pending sectors for HDDs that report them, or power-on cycles as a fallback.

### 3. S.M.A.R.T. technical parameters

- Click **专业参数 S.M.A.R.T.** to expand the full attribute table for the selected drive.
- Each row lists the detection item, S.M.A.R.T. attribute ID, raw value and status. Rows that need attention are sorted to the top.
- Click the **?** beside any row to open a tooltip with an explanation and the current reading.

![Expanded S.M.A.R.T. table with a tooltip explaining the System Health Status row](docs/screenshots/readme/02-smart.png)

- If Windows requires administrator rights to read a drive, the UI offers **以管理员身份重启**: Windows shows a UAC prompt and restarts DiskLens with elevated permissions.
- Some devices — USB bridges, RAID controllers and special controllers — may not expose complete S.M.A.R.T. data.

### 4. Copy a sanitized health snapshot

- The copy button in the toolbar copies a sanitized health snapshot for the selected drive, ready to paste into a web AI chat. No AI configuration is needed for copying.
- The snapshot omits serial numbers and other device identifiers. If the clipboard API is unavailable, DiskLens opens a manual-copy dialog with the text selected.

### 5. Speed test and speed history

- **硬盘测速** is started manually for the selected drive. DiskLens creates an exclusive 1 GiB temporary file on the target volume, writes it sequentially, then runs four queue-depth-1 tests: **4 KiB random read**, **4 KiB random write**, **1 MiB sequential read** and **1 MiB sequential write** — about five seconds per phase and about one minute overall.
- Results appear on four gauges at once and are saved together as one speed record. The test can be stopped; the temporary file is deleted when its handle is closed.
- Choose the target volume from the selector, watch the progress bar and open **测速记录** to review older runs. Records saved by older versions are labeled as legacy sequential or random-only runs.
- Delete a record with its trash button and confirm in the **删除这条记录？** dialog.

![Speed test dialog with four gauges, official specification card, target volume and record list](docs/screenshots/readme/05-speed.png)

![Delete-record confirmation dialog over the speed test panel](docs/screenshots/readme/06-delete-confirm.png)

### 6. Official specification lookup

- In the speed test panel, click **AI 查官方参数** to look up the drive's official specifications.
- Results use standardized fields: sequential read/write, maximum transfer rate, random read/write IOPS, endurance (TBW) and interface. Fields the vendor does not publish are shown as **未公布**.
- Matching prefers built-in vendor data first. For other supported models, the configured AI provides 1–3 candidate official pages; DiskLens tries each one and checks every number against the page text. Saved specifications show their source, timestamp and link to the manufacturer page, and can be refreshed or deleted.
- Official figures are vendor peak ratings; sequential figures can be compared with measured sequential results, while 4 KiB queue-depth-1 random results should not be compared directly with high-queue-depth IOPS ratings.

### 7. Two-drive comparison

- **双盘对比** opens a side-by-side panel for any two drives. Use the pickers to change either drive, or click the swap button to reverse the left/right order.
- Compare health score, type/capacity, current temperature, power-on time, power-on cycles and total written data.
- Benchmark comparison is split into two rows: **随机读写** (random read/write) and **连续读写** (sequential read/write). Each drive shows read and write values with bars; read bars are always blue and write bars are always green. Legacy records without a metric show a missing-value label instead of a wrong number.
- **查看测速** opens the speed panel for that drive; drives without a run show **去测速**.

![Two-drive comparison dialog with health, attributes, random read/write and sequential read/write rows](docs/screenshots/readme/07-compare.png)

### 8. AI-assisted analysis

- Open **AI 分析** for the selected drive. If no AI service is configured yet, DiskLens opens the settings panel first.
- Before sending, a confirmation dialog shows the provider, model, endpoint and exactly what will be sent: model, capacity, health metrics and — when enabled —

  latest benchmark results. The provider may charge for usage; nothing is sent until you click **确认发送**.

![AI analysis report with numbered findings, suggestions, snapshot and expandable history](docs/screenshots/readme/08-ai-analysis.png)

![Consent dialog showing endpoint and data scope before sending a request to the AI service](docs/screenshots/readme/09-ai-consent.png)

- Reports contain numbered **健康分析** findings and prioritized **优化建议**, followed by a sanitized snapshot and service/time stamp. Expand **分析记录** to read older reports; each record can be deleted. If saving fails, the result is marked **未保存**, kept only for the current run and not added to history.

### 9. AI settings

- Choose a provider and API key, then click **检测模型** to fetch available models and pick one from the list. If model discovery is unavailable, enter the model ID manually.
- Supported providers include OpenAI, DeepSeek, Qwen (通义千问), Anthropic, Gemini, local Ollama and OpenAI-compatible custom endpoints.
- **高级设置** exposes the API protocol, endpoint and the option to include latest benchmark results in analyses. Custom endpoints should only point to services you trust.
- API keys are stored separately per provider, protocol and endpoint in **Windows Credential Manager** (never in the local SQLite database). Changing providers does not remove old credentials; tick the delete-on-save option to remove a saved key.

![AI settings dialog with provider, saved API key placeholder, model detection and advanced settings](docs/screenshots/readme/10-settings.png)

### 10. Light and dark themes, compact layout

- Switch between light and dark appearance from the toolbar; the choice is saved and restored on the next launch.
- Animations respect the reduced-motion preference, window zoom hotkeys (Ctrl + plus/minus) are enabled, scrollbars are hidden without disabling wheel/trackpad scrolling, and the layout adapts to narrower windows.

![DiskLens home dashboard in dark theme](docs/screenshots/readme/11-dark-mode.png)

---

## Local data and privacy

| Data | Storage |
| --- | --- |
| Temperature samples (up to 7 days) | SQLite database |
| Benchmark records, diagnostic snapshots, AI reports, saved specs | SQLite database |
| Non-secret settings | SQLite database |
| API keys | Windows Credential Manager (separate per provider / protocol / endpoint) |

- Database location: `%LOCALAPPDATA%\io.disklens.desktop\disklens.sqlite3`.
- Deleting the program directory does not delete local history or credentials.
- AI requests are only sent after an explicit confirmation in the consent dialog (analysis and specification lookup); copying a health snapshot and scanning drives work fully offline.

## Installation and running

Requirements: **Windows 10 / 11 x64** and the **Microsoft Edge WebView2 Runtime**.

- Run the installer `release/DiskLens_0.1.0_x64-setup.exe`, or
- Extract `release/DiskLens-0.1.0-windows-x64.zip` and keep the whole `DiskLens` folder — run `DiskLens.exe` from that folder and keep `WebView2Loader.dll` and the `binaries` directory beside it.

The current build is unsigned, so Windows SmartScreen may show a warning.

## Build from source

Prerequisites: Node.js 22.12+, Rust 1.88+, a Windows C/C++ toolchain and WebView2. Run these commands from the repository root:

```powershell
npm ci
npm run tauri -- dev
```

```powershell
npm run build
cargo test --locked --manifest-path src-tauri/Cargo.toml --release --features custom-protocol
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --release --all-targets --features custom-protocol -- -D warnings
./scripts/package.ps1
```

- `npm run tauri -- dev` runs the Vite dev server and loads it in the desktop window.
- `./scripts/package.ps1` builds the frontend and release binary and generates the portable folder and ZIP under `release/`. Add `-Installer` to also build the NSIS installer.
- `custom-protocol` is a default Cargo feature, so a plain `cargo build --release` also embeds the built frontend from `dist/`. Run `npm run build` first after frontend changes.
- Tests operate on isolated temporary files. An additional real-hardware read-only inventory test can be enabled with `cargo test ... -- --include-ignored`.
- Running the browser development page alone cannot read local disks; it needs the desktop app.

## Project structure

| Path | Purpose |
| --- | --- |
| `src/` | Vue 3 frontend: dashboard, panels, API wrapper and styles |
| `src-tauri/` | Rust/Tauri backend: hardware scan, benchmark, AI client, storage, packaging config |
| `index.html` | Page shell, inline SVG icons and background |
| `scripts/` | Packaging, notices and icon helpers |
| `docs/screenshots/readme/` | Screenshots used in this README |

## Known limitations

- Windows only; reading some drives can require administrator rights.
- Scores are estimates from available attributes and cannot guarantee future drive reliability; missing readings may leave a drive without a score.
- Some hardware (USB adapters, RAID, special controllers) may return incomplete data.
- Benchmark results depend on the selected volume, drive state and system load.

## Third-party components

`smartctl` comes from the [smartmontools 7.5 Windows release](https://github.com/smartmontools/smartmontools/releases/tag/RELEASE_7_5). The `binaries` directory includes the corresponding source archive, drive database, authors and license files. `THIRD-PARTY.txt` in the portable package lists other dependencies and notices.

## License

This repository does not include a license file. Reuse or redistribution requires permission from the author.
