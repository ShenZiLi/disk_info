//! Read-only Windows inventory and health acquisition. Keep device identities and
//! raw tool output on this side of the IPC boundary.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

mod decode;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Drive {
    pub id: String,
    pub model: String,
    pub kind: String,
    pub size: String,
    pub volumes: Vec<Volume>,
    pub score: Option<u8>,
    pub state: String,
    pub reason: String,
    pub level: String,
    pub temp: Option<i32>,
    pub hours: Option<u64>,
    pub cycles: Option<u64>,
    pub written_tb: Option<f64>,
    pub pending: Option<u64>,
    pub metrics: Vec<Metric>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Volume {
    pub letter: String,
    pub free_bytes: u64,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Metric {
    pub name: String,
    pub key: String,
    pub value: String,
    pub status: String,
    pub help: String,
}

// Never serialize this structure or forward smartctl's stderr to the UI.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Disk {
    number: u32,
    model: String,
    serial: String,
    uid: String,
    size: u64,
    bus: String,
    media: String,
    health: String,
    offline: bool,
    elevated: bool,
    volumes: Vec<Volume>,
    temperature: Option<i32>,
    hours: Option<u64>,
    wear: Option<u64>,
    read_errors: Option<u64>,
    write_errors: Option<u64>,
}

impl Disk {
    fn kind(&self) -> &'static str {
        match (self.bus.as_str(), self.media.as_str()) {
            ("NVMe", _) => "NVMe SSD",
            (_, "HDD") => "HDD",
            ("SATA" | "ATA", "SSD") => "SATA SSD",
            (_, "SSD") => "SSD",
            _ => "其他",
        }
    }

    fn identity(&self) -> String {
        let token = if self.serial.is_empty() && self.uid.is_empty() {
            // Last resort for bridges exposing neither hardware identifier.
            format!("slot:{}", self.number)
        } else {
            format!("{}\0{}", self.serial, self.uid)
        };
        let bytes = format!("{}\0{}\0{}", self.model, self.size, token);
        format!("{:x}", Sha256::digest(bytes.as_bytes()))
    }
}

// Drain stdout concurrently: verbose JSON can exceed a Windows pipe buffer.
// Both child runtime and waiting for inherited stdout handles are bounded.
fn capture(command: &mut Command, deadline: Instant) -> Result<(u32, Vec<u8>), &'static str> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    const LIMIT: u64 = 2 * 1024 * 1024;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法启动硬盘读取工具")?;
    let pipe = child.stdout.take().ok_or("读取工具无输出")?;
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if pipe.take(LIMIT).read_to_end(&mut bytes).is_ok() {
            let _ = tx.send(bytes);
        }
    });
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let bytes = rx
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .map_err(|_| "读取硬盘输出超时")?;
                return Ok((status.code().unwrap_or(1) as u32, bytes));
            }
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(35)),
            _ => {
                let _ = child.kill();
                let _ = child.try_wait();
                return Err("读取硬盘信息超时，请重新检测");
            }
        }
    }
}

fn inventory() -> Result<Vec<Disk>, String> {
    let root = std::env::var_os("SystemRoot").ok_or("仅支持 Windows 桌面系统")?;
    let mut command =
        Command::new(Path::new(&root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
    command.args([
        "-NoProfile",
        "-NoLogo",
        "-NonInteractive",
        "-Command",
        include_str!("hardware/disks.ps1"),
    ]);
    let (code, bytes) = capture(&mut command, Instant::now() + Duration::from_secs(15))?;
    if code != 0 {
        return Err("无法枚举物理硬盘，请检查 Windows 存储服务和 PowerShell 权限".into());
    }
    serde_json::from_slice(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&bytes))
        .map_err(|_| "Windows 存储服务返回了无法识别的设备信息".into())
}

struct Sample {
    data: Value,
    status: u32,
}

fn read_smart(path: &Path, disk: &Disk, deadline: Instant) -> Result<Sample, &'static str> {
    if disk.offline {
        return Err("设备离线");
    }
    if !path.is_file() {
        return Err("缺少 smartctl，请检查安装文件");
    }
    let mut command = Command::new(path);
    // Read only identity, health and attributes; never enable SMART, issue
    // self-tests, or attempt passthrough on an unknown controller.
    command.args(["--json=v", "-i", "-H", "-A"]);
    match disk.bus.as_str() {
        "NVMe" => {
            command.args(["-d", "nvme"]);
        }
        "SATA" | "ATA" => {
            command.args(["-d", "ata"]);
            if disk.media != "SSD" {
                command.args(["-n", "standby,3,5"]);
            }
        }
        _ => return Err("暂不支持此控制器的健康日志"),
    }
    command.arg(format!("/dev/pd{}", disk.number));
    let (status, bytes) = capture(&mut command, deadline)?;
    // Exit codes 3 and 5 are explicitly selected above for power-mode checks.
    if disk.media != "SSD" && disk.bus != "NVMe" {
        match status {
            3 => return Err("硬盘正在休眠，已跳过读取"),
            5 => return Err("无法确认硬盘电源状态，已跳过读取"),
            _ => {}
        }
    }
    let data: Value = serde_json::from_slice(&bytes).map_err(|_| "无法读取 SMART 日志")?;
    // Windows often exposes an NVMe namespace EUI/NGUID as "SerialNumber".
    // Never compare this to the controller serial; match model and size.
    if disk.bus == "NVMe" {
        if data["model_name"]
            .as_str()
            .is_some_and(|m| !m.trim().eq_ignore_ascii_case(&disk.model))
            || data["user_capacity"]["bytes"]
                .as_u64()
                .is_some_and(|size| size != disk.size)
        {
            return Err("设备标识已变化，请重新检测");
        }
    } else if let Some(serial) = data["serial_number"].as_str() {
        let normalize = |s: &str| {
            s.chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_uppercase()
        };
        if !disk.serial.is_empty()
            && !serial.is_empty()
            && normalize(&disk.serial) != normalize(serial)
        {
            return Err("设备标识已变化，请重新检测");
        }
    }
    if data.get("smart_status").is_none()
        && data.get("nvme_smart_health_information_log").is_none()
        && data.get("ata_smart_attributes").is_none()
        && status & 0x18 == 0
    {
        return Err(if !disk.elevated {
            "健康日志访问受限，可尝试以管理员身份运行"
        } else {
            "控制器未返回健康日志"
        });
    }
    Ok(Sample { data, status })
}

/// Independently process disks, preserving boot-first inventory order. Timeout
/// on one device must not discard useful readings from other controllers.
pub fn scan(smartctl: &Path) -> Result<Vec<Drive>, String> {
    let disks = inventory()?;
    let deadline = Instant::now() + Duration::from_secs(9);
    thread::scope(|scope| {
        let workers: Vec<_> = disks
            .into_iter()
            .map(|disk| {
                scope.spawn(move || {
                    let sample = read_smart(smartctl, &disk, deadline);
                    decode::drive(disk, sample)
                })
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| worker.join().map_err(|_| "硬盘数据解析失败".into()))
            .collect()
    })
}

/// Re-resolve the chosen letter immediately before the caller creates its
/// temporary test file. The frontend's prior scan may no longer be current.
pub fn check_volume(id: &str, letter: &str) -> Result<(), String> {
    if !matches!(letter.as_bytes(), [b'A'..=b'Z', b':']) {
        return Err("请选择本地固定磁盘的盘符".into());
    }
    verify_mapping(&inventory()?, id, letter)
}

fn verify_mapping(disks: &[Disk], id: &str, letter: &str) -> Result<(), String> {
    let mut matches = disks
        .iter()
        .filter(|d| d.volumes.iter().any(|v| v.letter == letter));
    let target = matches.next().ok_or("卷已移除或无法写入，请重新检测")?;
    if matches.next().is_some()
        || target.offline
        || target.health != "Healthy"
        || (target.serial.is_empty() && target.uid.is_empty())
        || target.identity() != id
        || disks.iter().filter(|d| d.identity() == id).count() != 1
    {
        return Err("无法确认当前卷对应原硬盘，或系统报告异常。请重新检测。".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
