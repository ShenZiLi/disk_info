#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod benchmark;
mod hardware;
mod platform;
mod store;

use ai::Config;
use hardware::Drive;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};
use store::{now, Analysis, History, Result, SavedSpec, Speed, Store};
use tauri::{AppHandle, Emitter, Manager, State};
use uuid::Uuid;

struct Runtime {
    db: Store,
    tool: PathBuf,
    latest: Mutex<(String, Vec<Drive>)>,
    slot: benchmark::Slot,
}
type Shared = Arc<Runtime>;

#[derive(serde::Serialize)]
struct Outcome<T> {
    #[serde(flatten)]
    item: T,
    saved: bool,
}

impl Runtime {
    fn device(&self, id: &str) -> Result<Drive> {
        self.latest
            .lock()
            .map_err(|_| "无法读取最近状态")?
            .1
            .iter()
            .find(|d| d.id == id)
            .cloned()
            .ok_or_else(|| "硬盘已移除，请重新检测。".into())
    }
    fn config(&self) -> Result<Config> {
        self.db.config()?.ok_or_else(|| "请先设置 AI 服务。".into())
    }
    fn diagnostic(&self, id: &str) -> Result<String> {
        let latest = self.latest.lock().map_err(|_| "无法读取检测结果")?;
        let d = latest
            .1
            .iter()
            .find(|d| d.id == id)
            .ok_or("硬盘已移除，请重新检测。")?;
        Ok(diagnostic_text(d, &latest.0))
    }
}
async fn background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T> + Send + 'static,
) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| "后台操作未能完成，请重试。".to_string())?
}

#[tauri::command]
async fn scan(runtime: State<'_, Shared>) -> Result<Vec<Drive>> {
    let rt = runtime.inner().clone();
    background(move || {
        let drives = hardware::scan(&rt.tool)?;
        let mut ids = std::collections::HashSet::new();
        if !drives.iter().all(|drive| ids.insert(&drive.id)) {
            return Err(
                "检测到重复的硬盘标识。请断开重复设备后重新检测，以免混淆历史记录。".into(),
            );
        }
        let at = now();
        // History failures must not obscure the current readings.
        if rt.db.sample(&drives, &at).is_err() {
            eprintln!("无法写入本次温度记录。")
        }
        *rt.latest.lock().map_err(|_| "无法更新检测结果。")? = (at, drives.clone());
        Ok(drives)
    })
    .await
}

#[tauri::command]
async fn history(runtime: State<'_, Shared>, id: String) -> Result<History> {
    let rt = runtime.inner().clone();
    background(move || rt.db.history(&id)).await
}

#[tauri::command]
async fn remove_record(
    runtime: State<'_, Shared>,
    id: String,
    kind: String,
    record_id: String,
) -> Result<()> {
    let rt = runtime.inner().clone();
    background(move || rt.db.remove(&id, &kind, &record_id)).await
}

#[tauri::command]
async fn benchmark(
    runtime: State<'_, Shared>,
    app: AppHandle,
    id: String,
    volume: String,
) -> Result<Outcome<Speed>> {
    let rt = runtime.inner().clone();
    background(move || {
        let job = rt.slot.start(&id)?;
        let device = rt.device(&id)?;
        let item = benchmark::measure(&device, &volume, &job, |p| {
            if app.emit("benchmark-progress", p).is_err() {
                let _ = rt.slot.cancel(&id);
            }
        })?;
        let saved = rt.db.save(&id, "speed", &item.id, &item).is_ok();
        Ok(Outcome { item, saved })
    })
    .await
}
#[tauri::command]
fn cancel_benchmark(runtime: State<'_, Shared>, id: String) -> Result<()> {
    runtime.slot.cancel(&id)
}

#[tauri::command]
async fn get_config(runtime: State<'_, Shared>) -> Result<Option<Config>> {
    let rt = runtime.inner().clone();
    background(move || rt.db.config()).await
}
#[tauri::command]
async fn save_config(
    runtime: State<'_, Shared>,
    config: Config,
    key: Option<String>,
) -> Result<()> {
    let rt = runtime.inner().clone();
    background(move || rt.db.set_config(&config, key.as_deref())).await
}
#[tauri::command]
async fn has_key(config: Config) -> Result<bool> {
    background(move || ai::has_key(&config)).await
}
#[tauri::command]
async fn models(config: Config, key: Option<String>) -> Result<Vec<String>> {
    background(move || ai::models(&config, key.as_deref())).await
}

fn summary(d: &Drive) -> String {
    let mut fields = vec![
        d.model.clone(),
        d.size.clone(),
        d.kind.clone(),
        d.state.clone(),
    ];
    if let Some(n) = d.score {
        fields.push(format!("{n} 分"))
    }
    if let Some(n) = d.temp {
        fields.push(format!("{n} °C"))
    }
    if let Some(n) = d.hours {
        fields.push(format!("{n} 小时"))
    }
    if let Some(n) = d.written_tb {
        fields.push(format!("累计写入 {:.1} TB", n))
    }
    fields.join(" · ")
}
fn diagnostic_text(d: &Drive, at: &str) -> String {
    // Explicit allowlist: never include the device identifier, volumes or provider settings.
    let mut rows = vec![
        "请分析硬盘健康、风险和优化建议。先说明是否需要备份，再列出可行操作和无法判断的项目。"
            .to_string(),
        summary(d),
        format!("检测时间 {at}"),
        d.reason.clone(),
        "S.M.A.R.T. / 健康日志".to_string(),
    ];
    for m in &d.metrics {
        rows.push(format!("{} ({})  {}  {}", m.name, m.key, m.value, m.status))
    }
    rows.join("\r\n")
}

#[tauri::command]
fn diagnostic(runtime: State<'_, Shared>, id: String) -> Result<String> {
    runtime.diagnostic(&id)
}
#[tauri::command]
fn copy_health(runtime: State<'_, Shared>, window: tauri::WebviewWindow, id: String) -> Result<()> {
    platform::copy(
        window.hwnd().map_err(|_| "无法取得窗口")?.0,
        &runtime.diagnostic(&id)?,
    )
}

#[tauri::command]
async fn analyze(runtime: State<'_, Shared>, id: String) -> Result<Outcome<Analysis>> {
    let rt = runtime.inner().clone();
    background(move || {
        let d = rt.device(&id)?;
        let config = rt.config()?;
        let mut health = rt.diagnostic(&id)?;
        let mut snapshot = summary(&d);
        if config.include_speed {
            if let Some(speed) = rt.db.history(&id)?.speeds.first() {
                let speeds = match (speed.seq_read, speed.seq_write) {
                    (Some(seq_read), Some(seq_write)) => format!(
                        "4 KiB 随机读取 {} MB/s、写入 {} MB/s；连续读取 {} MB/s、写入 {} MB/s（队列深度 1，{}）",
                        speed.read, speed.write, seq_read, seq_write, speed.at
                    ),
                    _ => format!(
                        "4 KiB 随机读取 {} MB/s，写入 {} MB/s（队列深度 1，{}）",
                        speed.read, speed.write, speed.at
                    ),
                };
                health.push_str("\r\n");
                health.push_str(&speeds);
                snapshot.push_str(" · ");
                snapshot.push_str(&speeds);
            }
        }
        let report = ai::analyze(&config, &health)?;
        let item = Analysis {
            id: Uuid::new_v4().to_string(),
            at: now(),
            service: format!("{} · {}", config.vendor, config.model),
            snapshot,
            report,
        };
        let saved = rt.db.save(&id, "ai", &item.id, &item).is_ok();
        Ok(Outcome { item, saved })
    })
    .await
}

#[tauri::command]
async fn lookup(runtime: State<'_, Shared>, id: String) -> Result<Outcome<SavedSpec>> {
    let rt = runtime.inner().clone();
    background(move || {
        let d = rt.device(&id)?;
        let spec = ai::lookup(&rt.config()?, &d.model, &d.size, &d.kind)?;
        let item = SavedSpec { at: now(), spec };
        let saved = rt.db.save(&id, "spec", "", &item).is_ok();
        Ok(Outcome { item, saved })
    })
    .await
}
#[tauri::command]
async fn open_source(runtime: State<'_, Shared>, id: String) -> Result<()> {
    let rt = runtime.inner().clone();
    background(move || {
        let spec = rt.db.history(&id)?.spec.ok_or("该设备暂无来源")?;
        platform::official_site(&spec.spec.url)
    })
    .await
}

#[tauri::command]
fn restart_elevated(app: AppHandle) -> Result<()> {
    platform::elevate()?;
    app.exit(0);
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let db_dir = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&db_dir)?;
            let tool = app.path().resource_dir()?.join("binaries/smartctl.exe");
            app.manage(Arc::new(Runtime {
                db: Store(db_dir.join("disklens.sqlite3")),
                tool,
                latest: Mutex::default(),
                slot: benchmark::Slot::default(),
            }));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            scan,
            history,
            remove_record,
            benchmark,
            cancel_benchmark,
            get_config,
            save_config,
            has_key,
            models,
            diagnostic,
            copy_health,
            analyze,
            lookup,
            open_source,
            restart_elevated
        ])
        .run(tauri::generate_context!())
        .expect("无法启动 DiskLens");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires Windows hardware and smartctl"]
    fn read_only_inventory() {
        let exe = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("binaries/smartctl.exe");
        let drives = hardware::scan(&exe).unwrap();
        assert!(!drives.is_empty());
        let mut ids = std::collections::HashSet::new();
        for d in &drives {
            assert!(ids.insert(&d.id));
            let diagnostic = diagnostic_text(d, &now());
            assert!(!diagnostic.contains(&d.id));
            for v in &d.volumes {
                assert!(!diagnostic.contains(&format!("({})", v.letter)))
            }
            println!(
                "{} {} {} score={:?} level={} temp={:?} fields={}",
                d.model,
                d.size,
                d.kind,
                d.score,
                d.level,
                d.temp,
                d.metrics.len()
            );
        }
    }
}
