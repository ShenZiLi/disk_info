# DiskLens IPC contract

Tauri 2 invoke names below. Args and all returned JSON camelCase. Errors reject with Chinese strings. All times ISO 8601 UTC strings. Field null means unavailable. Rust public structs derive Clone, Serialize, Deserialize, fields pub. Rust snake_case and serde rename_all="camelCase".

hardware.rs owns Drive, Volume, Metric. pub fn scan(smartctl:&std::path::Path)->Result<Vec<Drive>,String>.
```ts
type Volume={letter:string, freeBytes:number} // "C:" includes colon
type Metric={name:string, key:string, value:string, status:string, help:string} // status '正常'|'需关注'|'危险'|'—'
type Drive={id:string, model:string, kind:string, size:string, volumes:Volume[], score:number|null,state:string, reason:string, level:string, temp:number|null,hours:number|null, cycles:number|null,writtenTb:number|null,pending:number|null, metrics:Metric[]}
// kind 'NVMe SSD'|'SATA SSD'|'HDD'|'SSD'|'其他'. level 'good'|'warn'|'critical'|'unknown'. score integer 0..100, temp i32, hours cycles pending and freeBytes u64, writtenTb f64. id stable opaque (digest). speed disabled for critical, pending>0, no eligible volume. Only fixed local volume letters in volumes. no serial numbers. Metric.value for written bytes is decimal with at most three integer digits (29.2 TB); power-on hours is "<n> 小时".
// ai.rs owns Config, Report, Point, Spec. all strings unless noted
type Config={vendor:string,protocol:string,endpoint:string,model:string,includeSpeed:boolean} // protocol 'responses'|'chat'|'anthropic'|'gemini'|'ollama'. base endpoint includes /v1 or /v1beta or /api as appropriate. vendor is display name.
type Point={title:string,detail:string}
type Section=Point[]|string // numbered points; string only in reports saved before points existed
type Report={finding:Section,advice:Section} // 1..4 points each, advice ordered by priority
type Spec={read:number|null,write:number|null,transfer:number|null,randomRead?:number|null,randomWrite?:number|null,endurance?:number|null,interface?:string|null,source:string,url:string,note:string} // speeds f64 MB/s, randomRead randomWrite IOPS, endurance TB. Missing optional fields were absent in earlier saved specs.
type Speed={id:string,at:string,read:number,write:number,seqRead?:number|null,seqWrite?:number|null,volume:string,mode?:'full'|'random'|'sequential'} // read/write: 4 KiB queue-depth-1 MB/s; seqRead/seqWrite: 1 MiB sequential MB/s. Missing mode is a sequential record from an earlier version; 'random' is random-only.
type Analysis={id:string,at:string,service:string,snapshot:string,report:Report}
type SavedSpec={at:string,spec:Spec}
type History={speeds:Speed[],analyses:Analysis[],spec:SavedSpec|null,temps:{at:string,temp:number}[]}
// speeds analyses newest first, temps oldest first
```
ai.rs pub functions (blocking), all Result<T,String>:
- has_key(config:&Config) -> bool
- set_key(config:&Config,key:&str) -> () (empty means delete)
- models(config:&Config,key:Option<&str>) -> Vec<String> (None uses stored key)
- analyze(config:&Config,diagnostic:&str) -> Report
- lookup(config:&Config,model:&str,size:&str,kind:&str) -> Spec

IPC names and args -> result, all implemented by root:
- scan() -> Drive[] (async refresh all, also called by frontend every 5min while open, do not overlap)
- history({id}) -> History
- remove_record({id,kind,recordId}) -> void (kind 'speed'|'ai'|'spec', recordId empty string for spec)
- benchmark({id,volume}) -> Speed & {saved: boolean} (only explicit start. Fills a fresh 1 GiB delete-on-close file, then measures 4 KiB random read, random write and 1 MiB sequential read, sequential write at queue depth 1; each phase runs about 5 seconds. ensure warning temporary 1 GiB write and about one minute). Global Tauri event 'benchmark-progress' payload {id:string,percent:number,phase?:string,read:number|null,write:number|null,seqRead?:number|null,seqWrite?:number|null} id is drive id. percent 0-20 fill, 20-40 random read, 40-60 random write, 60-80 seq read, 80-100 seq write; phase 'prepare'|'random_read'|'random_write'|'seq_read'|'seq_write'.
- cancel_benchmark({id}) -> void
- get_config() -> Config|null
- has_key({config}) -> boolean
- save_config({config,key}) -> void (key string|null, null means unchanged, empty string deletes)
- models({config,key}) -> string[] (same nullable key)
- analyze({id}) -> Analysis & {saved: boolean}
- lookup({id}) -> SavedSpec & {saved: boolean} (standard fields: sequential read/write, transfer rate, random 4K IOPS, endurance TBW, interface. Every figure is parsed from a verbatim snippet of the manufacturer page; unknown fields stay null and render as 未公布. Shown as reference only, never compared with the measured random result)
- restart_elevated() -> void (explicit user action, Windows UAC)
- diagnostic({id}) -> string (copy via navigator.clipboard.writeText or invoke('copy_health',{id}) -> void available)
- open_source({id}) -> void (opens saved manufacturer's URL)
AI first use user must knowingly send selected data to chosen service, no automatic calls. setup prompt if no config. Theme prefs and the hours/days switch (localStorage 'hoursUnit', applies to every power-on time in the app) are persisted. No demo data. All selects are the styled listbox Select.vue. Page scrollbars are hidden while scrolling stays available; window zoom hotkeys are enabled. Device cards wrap instead of paging sideways. See reviewed design.

benchmark, analyze and lookup include a top-level saved boolean. If false, the view keeps the result in memory, marks it unsaved and excludes it from persisted history.
