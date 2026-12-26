use crate::{
    ai::{Config, Report, Spec},
    hardware::Drive,
};
use chrono::{DateTime, Duration, SecondsFormat, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, String>;
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Speed {
    pub id: String,
    pub at: String,
    pub read: f64,
    pub write: f64,
    // Sequential read/write MB/s. Missing in records saved before four-metric runs.
    #[serde(default, alias = "seq_read")]
    pub seq_read: Option<f64>,
    #[serde(default, alias = "seq_write")]
    pub seq_write: Option<f64>,
    pub volume: String,
    // "full" for four-metric runs; "random" or "sequential" for records from earlier versions.
    #[serde(default = "sequential")]
    pub mode: String,
}
fn sequential() -> String {
    "sequential".into()
}
#[derive(Serialize, Deserialize)]
pub struct Analysis {
    pub id: String,
    pub at: String,
    pub service: String,
    pub snapshot: String,
    pub report: Report,
}
#[derive(Serialize, Deserialize)]
pub struct SavedSpec {
    pub at: String,
    pub spec: Spec,
}
#[derive(Serialize)]
pub struct Point {
    at: String,
    temp: i32,
}
#[derive(Serialize)]
pub struct History {
    pub speeds: Vec<Speed>,
    analyses: Vec<Analysis>,
    pub spec: Option<SavedSpec>,
    temps: Vec<Point>,
}

pub fn timestamp(date: DateTime<Utc>) -> String {
    date.to_rfc3339_opts(SecondsFormat::Millis, true)
}
pub fn now() -> String {
    timestamp(Utc::now())
}

fn db_error(e: rusqlite::Error) -> String {
    format!("无法访问本地记录，请检查磁盘空间与权限。{e}")
}
fn json<T: Serialize>(obj: &T) -> Result<String> {
    serde_json::to_string(obj).map_err(|_| "无法保存数据。".to_string())
}
fn parse<T: DeserializeOwned>(data: String) -> Result<T> {
    serde_json::from_str(&data).map_err(|_| "本地记录格式无效。".to_string())
}

pub struct Store(pub PathBuf);
impl Store {
    fn open(&self) -> Result<Connection> {
        let db = Connection::open(&self.0).map_err(db_error)?;
        db.busy_timeout(std::time::Duration::from_secs(4))
            .map_err(db_error)?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS samples(device TEXT NOT NULL, at TEXT NOT NULL, temp INTEGER NOT NULL, PRIMARY KEY(device,at));
  CREATE TABLE IF NOT EXISTS records(device TEXT NOT NULL, kind TEXT NOT NULL, id TEXT NOT NULL, payload TEXT NOT NULL, PRIMARY KEY(device,kind,id));
  CREATE TABLE IF NOT EXISTS settings(name TEXT PRIMARY KEY, payload TEXT NOT NULL);").map_err(db_error)?;
        Ok(db)
    }
    pub fn sample(&self, drives: &[Drive], at: &str) -> Result<()> {
        let mut db = self.open()?;
        let tx = db.transaction().map_err(db_error)?;
        tx.execute(
            "DELETE FROM samples WHERE at < ?1",
            [timestamp(Utc::now() - Duration::days(7))],
        )
        .map_err(db_error)?;
        for d in drives {
            if let Some(temp) = d.temp {
                tx.execute(
                    "INSERT OR REPLACE INTO samples VALUES (?1,?2,?3)",
                    params![d.id, at, temp],
                )
                .map_err(db_error)?;
            }
        }
        tx.commit().map_err(db_error)
    }
    pub fn config(&self) -> Result<Option<Config>> {
        self.open()?
            .query_row("SELECT payload FROM settings WHERE name='ai'", [], |r| {
                r.get(0)
            })
            .optional()
            .map_err(db_error)?
            .map(parse)
            .transpose()
    }
    pub fn set_config(&self, config: &Config, key: Option<&str>) -> Result<()> {
        crate::ai::validate(config)?;
        let mut db = self.open()?;
        let tx = db.transaction().map_err(db_error)?;
        tx.execute(
            "INSERT OR REPLACE INTO settings VALUES ('ai',?)",
            [json(config)?],
        )
        .map_err(db_error)?;
        if let Some(secret) = key {
            crate::ai::set_key(config, secret)?;
        }
        tx.commit().map_err(db_error)
    }
    pub fn save<T: Serialize>(&self, device: &str, kind: &str, id: &str, item: &T) -> Result<()> {
        self.open()?
            .execute(
                "INSERT OR REPLACE INTO records VALUES (?1,?2,?3,?4)",
                params![device, kind, id, json(item)?],
            )
            .map_err(db_error)?;
        Ok(())
    }
    pub fn remove(&self, device: &str, kind: &str, id: &str) -> Result<()> {
        if !matches!(kind, "ai" | "speed" | "spec") || (kind == "spec") != id.is_empty() {
            return Err("无效的记录类型或编号".into());
        }
        self.open()?
            .execute(
                "DELETE FROM records WHERE device=?1 AND kind=?2 AND id=?3",
                params![device, kind, id],
            )
            .map_err(db_error)?;
        Ok(())
    }
    pub fn history(&self, device: &str) -> Result<History> {
        let db = self.open()?;
        let mut h = History {
            speeds: vec![],
            analyses: vec![],
            temps: vec![],
            spec: None,
        };
        let mut query = db
            .prepare("SELECT kind,payload FROM records WHERE device=?1 ORDER BY rowid DESC")
            .map_err(db_error)?;
        let rows = query
            .query_map([device], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(db_error)?;
        for row in rows {
            let (kind, data) = row.map_err(db_error)?;
            match kind.as_str() {
                "speed" => h.speeds.push(parse(data)?),
                "ai" => h.analyses.push(parse(data)?),
                "spec" => h.spec = Some(parse(data)?),
                _ => (),
            }
        }
        let mut query = db
            .prepare("SELECT at,temp FROM samples WHERE device=?1 ORDER BY at")
            .map_err(db_error)?;
        h.temps = query
            .query_map([device], |r| {
                Ok(Point {
                    at: r.get(0)?,
                    temp: r.get(1)?,
                })
            })
            .map_err(db_error)?
            .collect::<rusqlite::Result<_>>()
            .map_err(db_error)?;
        Ok(h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{Point, Section};
    #[test]
    fn persistence_and_targeted_delete() {
        let db = Store(std::env::temp_dir().join(format!("disklens-{}.db", uuid::Uuid::new_v4())));
        let speed = Speed {
            id: "one".into(),
            at: now(),
            volume: "Z:".into(),
            read: 2.,
            write: 1.,
            seq_read: Some(500.),
            seq_write: Some(450.),
            mode: "random".into(),
        };
        for disk in ["left", "right"] {
            db.save(disk, "speed", "one", &speed).unwrap();
        }
        let report = Analysis {
            id: "one".into(),
            at: now(),
            service: "test".into(),
            snapshot: "ok".into(),
            report: Report {
                finding: Section::Legacy("f".into()),
                advice: Section::Legacy("a".into()),
            },
        };
        db.save("left", "ai", "one", &report).unwrap();
        let structured = Analysis {
            id: "two".into(),
            at: now(),
            service: "test".into(),
            snapshot: "ok".into(),
            report: Report {
                finding: Section::Points(vec![Point {
                    title: "t".into(),
                    detail: "d".into(),
                }]),
                advice: Section::Points(vec![]),
            },
        };
        db.save("left", "ai", "two", &structured).unwrap();
        let spec = SavedSpec {
            at: now(),
            spec: Spec {
                read: Some(3.),
                write: None,
                transfer: None,
                random_read: None,
                random_write: None,
                endurance: None,
                interface: None,
                url: String::new(),
                source: String::new(),
                note: String::new(),
            },
        };
        db.save("left", "spec", "", &spec).unwrap();
        db.remove("left", "speed", "one").unwrap();
        let h = db.history("left").unwrap();
        assert!(h.speeds.is_empty());
        assert_eq!(h.analyses.len(), 2);
        assert!(matches!(h.analyses[1].report.finding, Section::Legacy(_)));
        assert!(matches!(h.analyses[0].report.finding, Section::Points(_)));
        assert!(h.spec.is_some());
        assert_eq!(db.history("right").unwrap().speeds.len(), 1);
        db.remove("left", "spec", "").unwrap();
        db.remove("left", "ai", "one").unwrap();
        db.remove("left", "ai", "two").unwrap();
        let h = db.history("left").unwrap();
        assert!(h.analyses.is_empty() && h.spec.is_none());
        let recent = &db.history("right").unwrap().speeds[0];
        assert_eq!(recent.mode, "random");
        assert_eq!((recent.seq_read, recent.seq_write), (Some(500.), Some(450.)));
        let old = parse::<Speed>(
            r#"{"id":"old","at":"t","read":2.0,"write":1.0,"volume":"Z:"}"#.to_string(),
        )
        .unwrap();
        assert_eq!(old.mode, "sequential");
        assert_eq!((old.seq_read, old.seq_write), (None, None));
        let saved = serde_json::to_value(&speed).unwrap();
        assert_eq!(saved["seqRead"], 500.);
        assert!(saved.get("seq_read").is_none());
        let snake = parse::<Speed>(
            r#"{"id":"snake","at":"t","read":2.0,"write":1.0,"seq_read":300.0,"volume":"Z:"}"#
                .to_string(),
        )
        .unwrap();
        assert_eq!(snake.seq_read, Some(300.));
        std::fs::remove_file(db.0).unwrap();
    }
}
