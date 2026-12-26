use super::{Disk, Drive, Metric, Sample};
use serde_json::Value;

const OK: &str = "正常";
const WARN: &str = "需关注";
const FAIL: &str = "危险";
const INFO: &str = "—";

// --json=v provides *_s with full precision even for a 128-bit NVMe counter.
fn counter(object: &Value, field: &str) -> Option<u128> {
    object
        .get(format!("{field}_s"))
        .and_then(Value::as_str)
        .and_then(|v| v.parse().ok())
        .or_else(|| object[field].as_u64().map(u128::from))
}

fn size(bytes: u64) -> String {
    let gb = (bytes as f64 / 1e9).round();
    if gb >= 1000.0 {
        format!("{} TB", (gb / 10.0).round() / 100.0)
    } else {
        format!("{gb:.0} GB")
    }
}

// Decimal capacity with at most three integer digits: 312.1 GB, 2.3 TB.
fn human(bytes: f64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes.max(0.);
    let mut unit = 0;
    while value >= 999.95 && unit < UNITS.len() - 1 {
        value /= 1000.;
        unit += 1;
    }
    if unit == 0 {
        format!("{value:.0} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn status_for_errors(n: u128) -> &'static str {
    if n == 0 {
        OK
    } else {
        WARN
    }
}

#[derive(Default)]
struct Assessment {
    metrics: Vec<Metric>,
    // An eligible score needs enough protocol-specific evidence.
    sufficient: bool,
    wear: Option<u64>,
    pending: Option<u64>,
    written_tb: Option<f64>,
    hours: Option<u64>,
    cycles: Option<u64>,
    temp: Option<i32>,
}

impl Assessment {
    fn add(&mut self, name: &str, key: &str, value: impl ToString, status: &str, help: &str) {
        self.metrics.push(Metric {
            name: name.into(),
            key: key.into(),
            value: value.to_string(),
            status: status.into(),
            help: help.into(),
        });
    }

    fn nvme(&mut self, log: &Value) {
        let critical = log["critical_warning"].as_u64();
        let spare = log["available_spare"].as_u64().filter(|v| *v <= 100);
        let threshold = log["available_spare_threshold"]
            .as_u64()
            .filter(|v| *v <= 100);
        let media = counter(log, "media_errors");
        self.wear = log["percentage_used"].as_u64().filter(|n| *n <= 255);
        self.sufficient = critical.is_some()
            && media.is_some()
            && spare.is_some()
            && threshold.is_some()
            && self.wear.is_some();
        if let Some(n) = critical {
            let issues = [
                (1, "备用空间不足"),
                (2, "温度异常"),
                (4, "可靠性下降"),
                (8, "介质只读"),
                (16, "易失性存储备份失败"),
                (32, "持久内存区域异常"),
            ]
            .into_iter()
            .filter_map(|(bit, text)| (n & bit != 0).then_some(text))
            .collect::<Vec<_>>();
            let help = if issues.is_empty() {
                "控制器报告的关键状态位。0 表示未触发该组告警。".into()
            } else {
                format!(
                    "控制器告警：{}。请先备份数据，再查阅厂商诊断工具。",
                    issues.join("、")
                )
            };
            self.add(
                "严重警告",
                "Critical Warning",
                format!("0x{n:02X}"),
                if n == 0 { OK } else { FAIL },
                &help,
            );
        }
        if let Some(n) = spare {
            let status = match threshold {
                Some(t) if n < t => FAIL,
                Some(_) => OK,
                None => INFO,
            };
            self.add("可用备用空间","Available Spare",format!("{n}%"),status,"硬盘为替换失效存储单元预留的空间比例，与分区剩余容量无关。低于厂商阈值时建议尽快备份。");
        }
        if let Some(n) = threshold {
            self.add(
                "备用空间阈值",
                "Available Spare Threshold",
                format!("{n}%"),
                INFO,
                "厂商指定的备用空间警戒线，需与可用备用空间一起查看。",
            );
        }
        if let Some(n) = self.wear {
            self.add(
                "已用耐久度",
                "Percentage Used",
                format!("{n}%"),
                wear_status(n),
                "厂商估算的耐久度消耗比例，可能超过 100%。达到设计耐久度时请检查备份并评估更换。",
            );
        }
        if let Some(n) = media {
            self.add(
                "介质与数据完整性错误",
                "Media and Data Integrity Errors",
                n,
                status_for_errors(n),
                "控制器发现且无法校正的数据错误。若持续增加，请尽快备份。",
            );
        }
        if let Some(n) = counter(log, "data_units_written").filter(|n| *n > 0) {
            self.written_tb = Some(n as f64 * 512000.0 / 1e12);
            self.add(
                "主机写入量",
                "Data Units Written",
                human(n as f64 * 512000.0),
                INFO,
                "主机请求写入的累计数据量，按每单位 512,000 字节换算。首页采用十进制 TB。",
            );
        }
        if let Some(n) = counter(log, "unsafe_shutdowns") {
            self.add(
                "异常断电次数",
                "Unsafe Shutdowns",
                n,
                INFO,
                "硬盘没有收到正常关机通知的累计次数。若近期频繁增加，请检查供电。",
            );
        }
        if let Some(n) = counter(log, "num_err_log_entries") {
            self.add(
                "错误日志条数",
                "Error Information Log Entries",
                n,
                INFO,
                "控制器记录的错误条数，可能包含不支持的命令。请结合介质错误和严重警告判断。",
            );
        }
        self.hours = log["power_on_hours"].as_u64();
        self.cycles = log["power_cycles"].as_u64();
        self.temp = temperature(&log["temperature"]);
    }

    fn ata(&mut self, table: &[Value], disk: &Disk) {
        let hdd = disk.media == "HDD";
        let samsung = disk.model.to_ascii_lowercase().contains("samsung");
        let mut remapped = false;
        let mut uncorrectable = false;
        for row in table {
            let Some(id) = row["id"].as_u64().filter(|id| (1..=254).contains(id)) else {
                continue;
            };
            let name = row["name"].as_str().unwrap_or("");
            let Some(raw) = row["raw"]["value"].as_u64() else {
                continue;
            };
            let normalized = row["value"].as_u64();
            let mut value = raw.to_string();
            // ATA fields are vendor-defined: only parse a raw counter when its
            // smartmontools database name agrees with the expected meaning.
            let (label, mut status, help) = match (id, name) {
                (
                    5,
                    "Reallocated_Sector_Ct"
                    | "Reallocated_Sector_Count"
                    | "Reallocate_NAND_Blk_Cnt"
                    | "Reallocated_Block_Count",
                ) => {
                    remapped = true;
                    (
                        "已重映射扇区或块",
                        status_for_errors(raw.into()),
                        "硬盘使用备用区域替换损坏单元的累计数量。若继续增长，请优先备份。",
                    )
                }
                (9, "Power_On_Hours" | "Power-On_Hours") => {
                    self.hours = Some(raw);
                    continue;
                }
                (12, "Power_Cycle_Count") => {
                    self.cycles = Some(raw);
                    continue;
                }
                (
                    197,
                    "Current_Pending_Sector"
                    | "Current_Pending_Sector_Ct"
                    | "Current_Pending_Sector_Count",
                ) if hdd => {
                    self.pending = Some(raw);
                    (
                        "待处理扇区",
                        status_for_errors(raw.into()),
                        "读取不稳定、等待复查的扇区数。非零时建议先备份，避免写入测速。",
                    )
                }
                (198, "Offline_Uncorrectable" | "Offline_Uncorrectable_Ct") => {
                    uncorrectable = true;
                    (
                        "离线无法校正扇区",
                        status_for_errors(raw.into()),
                        "硬盘内部离线检查中无法修复的扇区数，非零时请先备份。",
                    )
                }
                (
                    187,
                    "Reported_Uncorrect" | "Reported_Uncorrectable" | "Uncorrectable_Error_Cnt",
                ) => {
                    uncorrectable = true;
                    (
                        "无法校正的错误",
                        status_for_errors(raw.into()),
                        "设备报告的无法修复错误次数，请关注近期是否增加。",
                    )
                }
                (199, "UDMA_CRC_Error_Count" | "CRC_Error_Count" | "UltraDMA_CRC_Error_Count") => (
                    "接口校验错误",
                    status_for_errors(raw.into()),
                    "硬盘与主机之间的数据传输校验失败次数。若持续增加，检查连接线和接口。",
                ),
                (179, "Used_Rsvd_Blk_Cnt_Tot" | "Used_Reserved_Block_Count") => (
                    "已使用预留块",
                    status_for_errors(raw.into()),
                    "固态硬盘已动用的备用块数量，持续增长时需注意介质状态。",
                ),
                (177, "Wear_Leveling_Count") if samsung && !hdd => {
                    self.wear = normalized.filter(|n| *n <= 100).map(|n| 100 - n);
                    if let Some(n) = self.wear {
                        value = format!("{}（归一化）", 100 - n);
                    }
                    ("磨损均衡计数",self.wear.map(wear_status).unwrap_or(INFO),"三星固态硬盘的磨损均衡指标。归一化值随擦写可能逐渐降低，不能由此推算剩余年限。")
                }
                (202, "Percent_Lifetime_Remain" | "Percent_Lifetime_Remaining") if !hdd => {
                    self.wear = normalized.filter(|n| *n <= 100).map(|n| 100 - n);
                    if let Some(n) = self.wear {
                        value = format!("{}（归一化）", 100 - n);
                    }
                    (
                        "耐久度指标",
                        self.wear.map(wear_status).unwrap_or(INFO),
                        "厂商定义的剩余耐久度归一化指标。请结合介质告警和不可修复错误判断。",
                    )
                }
                (241, "Total_LBAs_Written") if samsung && !hdd => {
                    self.written_tb = Some(raw as f64 * 512.0 / 1e12);
                    value = human(raw as f64 * 512.0);
                    (
                        "主机写入量",
                        INFO,
                        "主机写入的累计逻辑块数。该三星 SATA 型号按 512 字节一个逻辑块换算。",
                    )
                }
                (246, "Total_LBAs_Written")
                    if disk.model.to_ascii_lowercase().starts_with("micron_1100") =>
                {
                    self.written_tb = Some(raw as f64 * 512.0 / 1e12);
                    value = human(raw as f64 * 512.0);
                    (
                        "主机写入量",
                        INFO,
                        "主机写入的累计逻辑块数。该美光型号按每块 512 字节换算。",
                    )
                }
                (194, "Temperature_Celsius") | (190, "Airflow_Temperature_Cel") => {
                    self.temp = i32::try_from(raw & 0xff)
                        .ok()
                        .filter(|t| (1..=125).contains(t));
                    continue;
                }
                (4, "Start_Stop_Count") => (
                    "启停次数",
                    INFO,
                    "硬盘启停的累计次数，频繁休眠可能使此项增加。",
                ),
                (10, "Spin_Retry_Count") => (
                    "启动重试次数",
                    status_for_errors(raw.into()),
                    "机械盘未能一次启动、需要重试的次数。若持续增加，请检查供电和硬盘状态。",
                ),
                (11, "Calibration_Retry_Count") => (
                    "校准重试次数",
                    status_for_errors(raw.into()),
                    "磁头校准需要重试的累计次数。若出现增长，请备份并检查硬盘。",
                ),
                (171 | 181, "Program_Fail_Count" | "Program_Fail_Cnt_Total") => (
                    "编程失败计数",
                    status_for_errors(raw.into()),
                    "闪存编程未成功的累计次数。若持续增长，检查备用块和介质错误。",
                ),
                (172 | 182, "Erase_Fail_Count" | "Erase_Fail_Count_Total") => (
                    "擦除失败计数",
                    status_for_errors(raw.into()),
                    "闪存块擦除未成功的累计次数。若持续增长，建议备份。",
                ),
                (173, "Ave_Block-Erase_Count") => (
                    "平均擦除次数",
                    INFO,
                    "闪存块的平均擦除次数。不同型号的额定耐久度不同。",
                ),
                (174, "Unexpect_Power_Loss_Ct") | (235, "POR_Recovery_Count") => (
                    "异常掉电或复位",
                    INFO,
                    "设备记录的异常掉电或恢复次数。若频繁增长，请检查供电。",
                ),
                (180, "Unused_Reserve_NAND_Blk") => (
                    "未使用备用块",
                    INFO,
                    "设备保留、尚未用来替换坏块的闪存块数量。",
                ),
                (183, "Runtime_Bad_Block") => (
                    "运行时坏块",
                    status_for_errors(raw.into()),
                    "使用过程中发现的坏块数。若持续增长，建议备份数据。",
                ),
                (183, "SATA_Interfac_Downshift") => (
                    "接口降速次数",
                    INFO,
                    "设备记录的 SATA 接口协商降速次数。若持续增加，请检查连接。",
                ),
                (184, "Error_Correction_Count") | (195, "ECC_Error_Rate") => (
                    "硬件纠错指标",
                    INFO,
                    "设备内部使用纠错机制的统计值，原始编码由厂商定义。",
                ),
                (196, "Reallocated_Event_Count") => (
                    "重映射事件",
                    status_for_errors(raw.into()),
                    "尝试替换故障存储区域的事件数，与已替换单元数量不同。",
                ),
                (197, "Current_Pending_ECC_Cnt") => (
                    "待处理纠错计数",
                    status_for_errors(raw.into()),
                    "设备当前记录的待处理纠错事件，持续非零时请核查数据完整性。",
                ),
                (200, "Multi_Zone_Error_Rate") => (
                    "多区写入错误率",
                    INFO,
                    "不同区域写入时的厂商质量指标，原始数字不能直接当作坏扇区数。",
                ),
                (206, "Write_Error_Rate") => (
                    "写入错误率",
                    INFO,
                    "厂商统计的写入质量指标，请结合阈值和不可校正错误判断。",
                ),
                (210, "Success_RAIN_Recov_Cnt") => (
                    "冗余恢复计数",
                    INFO,
                    "固态硬盘通过内部冗余机制成功恢复数据的统计值。",
                ),
                (247, "Host_Program_Page_Count") => (
                    "主机编程页数",
                    INFO,
                    "由主机写入触发的闪存页编程统计，页大小由型号决定。",
                ),
                (248, "FTL_Program_Page_Count") => (
                    "内部编程页数",
                    INFO,
                    "闪存管理层执行的内部页写入量，包括用于管理存储空间的写入。",
                ),
                (193, "Load_Cycle_Count") => (
                    "磁头装卸次数",
                    INFO,
                    "机械盘磁头装卸次数，和电源管理设置有关。",
                ),
                (1, "Raw_Read_Error_Rate") => (
                    "原始读取错误率",
                    INFO,
                    "厂商编码的读取质量指标。原始数字不一定是实际错误次数。",
                ),
                (3, "Spin_Up_Time") => (
                    "转速建立时间",
                    INFO,
                    "机械盘达到工作转速的时间指标，计量方式随厂商变化。",
                ),
                (7, "Seek_Error_Rate") => (
                    "寻道错误率",
                    INFO,
                    "厂商定义的寻道质量指标，请结合阈值和变化趋势查看。",
                ),
                (192, "Power-Off_Retract_Count" | "Power-Off_Retract_Ct") => (
                    "断电磁头回收次数",
                    INFO,
                    "机械盘发生断电时磁头回收的累计次数。",
                ),
                _ => (
                    "厂商属性",
                    INFO,
                    "该属性的含义或编码取决于具体固件。仅展示原始值，不直接按次数扣分。",
                ),
            };
            if row["when_failed"] == "now" {
                status = FAIL
            } else if row["when_failed"] == "past" {
                status = WARN
            }
            let key = format!("{id:02X} · {name}");
            let details = match (normalized, row["thresh"].as_u64()) {
                (Some(n), Some(t)) => format!("{help} 归一化值 {n}，阈值 {t}，原始值 {raw}。"),
                _ => help.into(),
            };
            self.add(label, &key, value, status, &details);
        }
        self.sufficient = if hdd {
            remapped && self.pending.is_some() && uncorrectable
        } else {
            self.wear.is_some() && (remapped || uncorrectable)
        };
    }
}

fn temperature(v: &Value) -> Option<i32> {
    v.as_i64()
        .filter(|n| (1..=125).contains(n))
        .map(|n| n as i32)
}

fn wear_status(used: u64) -> &'static str {
    if used >= 90 {
        WARN
    } else {
        OK
    }
}

pub(super) fn drive(disk: Disk, sample: Result<Sample, &'static str>) -> Drive {
    let mut a = Assessment::default();
    let (system, status) = match disk.health.as_str() {
        "Healthy" => ("正常", OK),
        "Warning" => ("警告", WARN),
        "Unhealthy" => ("异常", FAIL),
        _ => ("未知", INFO),
    };
    a.add(
        "系统健康状态",
        "Windows HealthStatus",
        system,
        status,
        "Windows 存储服务报告的总体状态。仅有此项时，无法判断介质磨损和错误情况。",
    );
    let mut partial = false;
    let error = match sample {
        Ok(Sample { data, status }) => {
            partial = status & 7 != 0;
            let smart = data["smart_status"]["passed"].as_bool();
            let failed = smart == Some(false) || status & 0x18 != 0;
            if failed || smart.is_some() {
                a.add(
                    "硬盘自检状态",
                    "SMART overall health",
                    if failed { "未通过" } else { "通过" },
                    if failed { FAIL } else { OK },
                    "硬盘报告的总体健康结果。未通过时应优先备份数据，避免写入测速。",
                );
            }
            if status & 0x20 != 0 {
                a.add(
                    "历史阈值告警",
                    "SMART exit bit 5",
                    "曾越界",
                    WARN,
                    "存在历史属性阈值异常。即使当前读数恢复，也应持续复查。",
                );
            }
            if let Some(log) = data["nvme_smart_health_information_log"].as_object() {
                if !log.is_empty() {
                    a.nvme(&data["nvme_smart_health_information_log"]);
                }
            } else if let Some(table) = data["ata_smart_attributes"]["table"].as_array() {
                a.ata(table, &disk);
            }
            a.temp = temperature(&data["temperature"]["current"]).or(a.temp);
            a.hours = data["power_on_time"]["hours"].as_u64().or(a.hours);
            a.cycles = data["power_cycle_count"].as_u64().or(a.cycles);
            a.sufficient &= (smart.is_some() || failed) && status & 3 == 0;
            None
        }
        Err(error) => {
            a.add("健康日志", "SMART", "不可用", INFO, error);
            Some(error)
        }
    };
    a.temp = a
        .temp
        .or(disk.temperature.filter(|n| (1..=125).contains(n)));
    a.hours = a.hours.or(disk.hours);
    if error.is_some() {
        if let Some(n) = disk.wear {
            a.add(
                "已用耐久度",
                "Windows Wear",
                format!("{n}%"),
                wear_status(n),
                "系统提供的磨损比例。部分驱动可能不支持完整读数。",
            );
        }
        for (label, key, n) in [
            (
                "无法修复的读取错误",
                "Windows ReadErrorsUncorrected",
                disk.read_errors,
            ),
            (
                "无法修复的写入错误",
                "Windows WriteErrorsUncorrected",
                disk.write_errors,
            ),
        ] {
            if let Some(n) = n {
                a.add(
                    label,
                    key,
                    n,
                    status_for_errors(n.into()),
                    "系统记录的不可校正错误数，若持续增加，请备份并检查设备。",
                );
            }
        }
    }
    if let Some(n) = a.temp {
        a.add(
            "当前温度",
            "Temperature",
            format!("{n} °C"),
            INFO,
            "最近一次读取的传感器温度。持续超过厂商规定的工作范围时应改善散热。",
        );
    }
    if let Some(n) = a.hours {
        a.add(
            "通电时间",
            "Power On Hours",
            format!("{n} 小时"),
            INFO,
            "设备累计的通电时长，不能直接用来推算剩余寿命。",
        );
    }
    if let Some(n) = a.cycles {
        a.add(
            "通电次数",
            "Power Cycles",
            n,
            INFO,
            "硬盘断电后重新上电的累计次数，频繁开关机会使它增加。",
        );
    }
    a.metrics.sort_by_key(|m| match m.status.as_str() {
        FAIL => 0,
        WARN => 1,
        _ => 2,
    });
    let first = &a.metrics[0];
    let warnings = a.metrics.iter().filter(|m| m.status == WARN).count();
    // This is a transparent condition index, not a survival probability.
    // Never invent a score for an incomplete snapshot.
    let wear_penalty = a.wear.unwrap_or(0).min(100) * 35 / 100;
    let clean = 100 - wear_penalty as u8;
    let (level, state, score, mut reason) = if first.status == FAIL {
        (
            "critical",
            "存在风险",
            a.sufficient.then_some(30),
            format!("{}异常。请先备份重要数据，暂停测速并复查。", first.name),
        )
    } else if warnings > 0 {
        let cap = if a.pending.unwrap_or_default() > 0 {
            65
        } else {
            80
        };
        (
            "warn",
            "需要关注",
            a.sufficient.then_some(clean.min(cap)),
            format!(
                "{}等 {} 项需关注。请检查专业参数，优先备份。",
                first.name, warnings
            ),
        )
    } else if !a.sufficient {
        (
            "unknown",
            "暂无法评分",
            None,
            error
                .unwrap_or("健康日志缺少可靠的磨损或介质错误指标")
                .to_string(),
        )
    } else {
        let state = if clean >= 95 {
            "非常健康"
        } else if clean >= 85 {
            "健康"
        } else {
            "已有磨损"
        };
        let message = if let Some(wear) = a.wear {
            format!("未发现关键异常。磨损指标约为 {wear}%，综合评分已考虑耐久度消耗。")
        } else {
            "未发现待处理扇区、重映射或不可校正错误。".to_string()
        };
        ("good", state, Some(clean), message)
    };
    if partial {
        reason.push_str(" 部分命令未完成，仅使用成功读取的指标。");
    }
    if score.is_some() {
        let basis = if level == "critical" {
            "关键故障评级上限 30 分。"
        } else if level == "warn" {
            "存在待处理扇区时评分上限 65 分，其他告警上限 80 分。"
        } else if a.wear.is_some() {
            "磨损项按已用比例最多扣 35 分。"
        } else {
            "未触发扣分项。"
        };
        reason.push_str(&format!(" 规则 v1：{basis}"));
    }
    let model = if disk.model.is_empty()
        || [&disk.serial, &disk.uid].iter().any(|id| {
            id.len() >= 6
                && disk
                    .model
                    .to_ascii_uppercase()
                    .contains(&id.to_ascii_uppercase())
        }) {
        "未识别型号".into()
    } else {
        disk.model
            .chars()
            .filter(|c| !c.is_control())
            .take(100)
            .collect()
    };
    Drive {
        id: disk.identity(),
        model,
        kind: disk.kind().into(),
        size: size(disk.size),
        volumes: disk.volumes,
        score,
        state: state.into(),
        level: level.into(),
        reason,
        temp: a.temp,
        hours: a.hours,
        cycles: a.cycles,
        written_tb: a.written_tb,
        pending: a.pending,
        metrics: a.metrics,
    }
}
