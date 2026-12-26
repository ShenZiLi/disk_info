# DiskLens IPC contract

Tauri 2 invoke names below. Args and all returned JSON camelCase. Errors reject with Chinese strings. All times ISO 8601 UTC strings. Field null means unavailable. Rust public structs derive Clone, Serialize, Deserialize, fields pub. Rust snake_case and serde rename_all="camelCase".

hardware.rs owns Drive, Volume, Metric. pub fn scan(smartctl:&std::path::Path)->Result<Vec<Drive>,String>.
```ts
type Volume={letter:string, freeBytes:number} // "C:" includes colon
type Metric={name:string, key:string, value:string, status:string, help:string} // status '正常'|'需关注'|'危险'|'—'
type Drive={id:string, model:string, kind:string, size:string, volumes:Volume[], score:number|null,state:string, reason:string, level:string, temp:number|null,hours:number|null, cycles:number|null,writtenTb:number|null,pending:number|null, metrics:Metric[]}
// kind 'NVMe SSD'|'SATA SSD'|'HDD'|'SSD'|'其他'. level 'good'|'warn'|'critical'|'unknown'. score integer 0..100, temp i32, hours cycles pending and freeBytes u64, writtenTb f64. id stable opaque (digest). speed disabled for critical, pending>0, no eligible volume. Only fixed local volume letters in volumes. no serial numbers.
// ai.rs owns Config, Report, Spec. all strings unless noted
type Config={vendor:string,protocol:string,endpoint:string,model:string,includeSpeed:boolean} // protocol 'responses'|'chat'|'anthropic'|'gemini'|'ollama'. base endpoint includes /v1 or /v1beta or /api as appropriate. vendor is display name.
type Report={finding:string,advice:string}
type Spec={read:number|null,write:number|null,transfer:number|null,source:string,url:string,note:string} // all speeds f64 MB/s
type Speed={id:string,at:string,read:number,write:number,volume:string}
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
- benchmark({id,volume}) -> Speed & {saved: boolean} (1 GiB one pass write then read only explicit start. ensure warning temporary 1 GiB write). Global Tauri event 'benchmark-progress' payload {id:string,percent:number,read:number|null,write:number|null} id is drive id.
- cancel_benchmark({id}) -> void
- get_config() -> Config|null
- has_key({config}) -> boolean
- save_config({config,key}) -> void (key string|null, null means unchanged, empty string deletes)
- models({config,key}) -> string[] (same nullable key)
- analyze({id}) -> Analysis & {saved: boolean}
- lookup({id}) -> SavedSpec & {saved: boolean}
- restart_elevated() -> void (explicit user action, Windows UAC)
- diagnostic({id}) -> string (copy via navigator.clipboard.writeText or invoke('copy_health',{id}) -> void available)
- open_source({id}) -> void (opens saved manufacturer's URL)
AI first use user must knowingly send selected data to chosen service, no automatic calls. setup prompt if no config. Theme prefs localStorage. No demo data. See reviewed design.

benchmark, analyze and lookup include a top-level saved boolean. If false, the view keeps the result in memory, marks it unsaved and excludes it from persisted history.
