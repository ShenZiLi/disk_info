use super::*;
use serde_json::json;

fn disk() -> Disk {
    serde_json::from_value(json!({
        "number":2,"model":"Test SSD","serial":"fake-serial123","uid":"private-id123",
        "size":512110190592u64,"bus":"NVMe","media":"SSD","offline":false,"elevated":false,
        "health":"Healthy","volumes":[{"letter":"Z:","freeBytes":1000}]
    }))
    .unwrap()
}

fn sample(data: Value, status: u32) -> Result<Sample, &'static str> {
    Ok(Sample { data, status })
}

fn nvme() -> Value {
    json!({
      "smart_status":{"passed":true},
      "nvme_smart_health_information_log":{
         "critical_warning":0,"available_spare":100,"available_spare_threshold":10,
         "media_errors":0,"percentage_used":7,"temperature":38,
         "data_units_written_s":"25000000","power_cycles":1200,"power_on_hours":4512
      }
    })
}

#[test]
fn nvme_reads_units_without_exposing_identifiers() {
    let drive = decode::drive(disk(), sample(nvme(), 0));
    assert_eq!(drive.kind, "NVMe SSD");
    assert_eq!(drive.score, Some(98));
    assert_eq!(drive.hours, Some(4512));
    assert_eq!(drive.temp, Some(38));
    assert_eq!(drive.cycles, Some(1200));
    assert_eq!(drive.pending, None);
    assert_eq!(drive.written_tb, Some(12.8));
    assert_eq!(metric(&drive, "Data Units Written"), Some("12.8 TB"));
    assert_eq!(metric(&drive, "Power On Hours"), Some("4512 小时"));
    assert_eq!(drive.size, "512 GB");
    assert!(drive.metrics.iter().all(|metric| !metric.help.is_empty()));
    let json = serde_json::to_string(&drive).unwrap();
    assert!(json.contains("writtenTb"));
    assert!(!json.contains("fake-serial") && !json.contains("private-id"));
}

#[test]
fn nvme_keeps_wide_counter_and_warning_when_missing_others() {
    let data =
        json!({"nvme_smart_health_information_log":{"media_errors_s":"18446744073709551616"}});
    let drive = decode::drive(disk(), sample(data, 0));
    assert_eq!(drive.metrics[0].value, "18446744073709551616");
    assert_eq!(drive.level, "warn");
    assert_eq!(drive.score, None);
    assert_eq!(drive.temp, None);
}

#[test]
fn critical_warning_overrides_clean_values() {
    for bit in [0x08, 0x10] {
        let drive = decode::drive(disk(), sample(nvme(), bit));
        assert_eq!(drive.level, "critical");
        assert!(drive.score.is_some_and(|s| s <= 30));
    }
    let mut data = nvme();
    data["nvme_smart_health_information_log"]["critical_warning"] = json!(4);
    let drive = decode::drive(disk(), sample(data, 0));
    assert_eq!(drive.level, "critical");
    assert!(drive.metrics[0].help.contains("可靠性下降"));
}

#[test]
fn hdd_partial_status_retains_pending_and_decodes_temperature() {
    let mut disk = disk();
    disk.bus = "SATA".into();
    disk.media = "HDD".into();
    let data = json!({"smart_status":{"passed":true},"ata_smart_attributes":{"table":[
        {"id":5,"name":"Reallocated_Sector_Ct","raw":{"value":0}},
        {"id":194,"name":"Temperature_Celsius","raw":{"value":274878496791u64}},
        {"id":197,"name":"Current_Pending_Sector","raw":{"value":4}},
        {"id":198,"name":"Offline_Uncorrectable","raw":{"value":0}}
    ]}});
    let drive = decode::drive(disk, sample(data, 4));
    assert_eq!(drive.temp, Some(23));
    assert_eq!(drive.pending, Some(4));
    assert_eq!(drive.level, "warn");
    assert_eq!(drive.score, Some(65));
    assert!(drive.reason.contains("部分命令"));
}

#[test]
fn sata_wear_needs_supported_name_and_brand() {
    let mut d = disk();
    d.bus = "SATA".into();
    let data = json!({"smart_status":{"passed":true},"ata_smart_attributes":{"table":[
      {"id":5,"name":"Reallocated_Sector_Ct","raw":{"value":0}},
      {"id":177,"name":"Wear_Leveling_Count","value":90,"raw":{"value":16}},
      {"id":241,"name":"Total_LBAs_Written","raw":{"value":1000000000}}
    ]}});
    let drive = decode::drive(d, sample(data.clone(), 0));
    assert_eq!(drive.score, None);
    assert_eq!(drive.written_tb, None);
    let mut samsung = disk();
    samsung.bus = "SATA".into();
    samsung.model = "Samsung SSD".into();
    let drive = decode::drive(samsung, sample(data, 0));
    assert_eq!(drive.score, Some(97));
    assert_eq!(drive.written_tb, Some(0.512));
    assert_eq!(metric(&drive, "Data Units Written"), None);
    assert_eq!(metric(&drive, "F1 · Total_LBAs_Written"), Some("512.0 GB"));
}

fn metric<'a>(drive: &'a Drive, key: &str) -> Option<&'a str> {
    drive
        .metrics
        .iter()
        .find(|m| m.key == key)
        .map(|m| m.value.as_str())
}

#[test]
fn missing_health_data_is_not_a_passing_score() {
    let drive = decode::drive(disk(), Err("权限不足"));
    assert_eq!(drive.level, "unknown");
    assert_eq!(drive.reason, "权限不足");
    assert!(drive.score.is_none());
    assert!(drive.hours.is_none());
    let mut d = disk();
    d.health = "Unhealthy".into();
    assert_eq!(decode::drive(d, Err("权限不足")).level, "critical");
}

#[test]
fn verifies_current_volume_and_physical_id() {
    let id = disk().identity();
    assert!(verify_mapping(&[disk()], &id, "Z:").is_ok());
    assert!(verify_mapping(&[disk()], &id, "C:").is_err());
    assert!(verify_mapping(&[disk(), disk()], &id, "Z:").is_err());
    let mut replacement = disk();
    replacement.serial = "replacement".into();
    assert!(verify_mapping(&[replacement], &id, "Z:").is_err());
    assert!(check_volume(&id, r"Z:\other").is_err());
}
