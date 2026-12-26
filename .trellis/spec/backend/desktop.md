# DiskLens desktop

## 1. Scope and trigger

Apply when editing src-tauri/src, Vue panels in src, or release resources. The HTML prototype is offline review material. Production reads physical devices only through Rust.

## 2. Signatures

[CONTRACT.md](../../../CONTRACT.md) defines the IPC payloads. Keep src/api.ts, the handler registration in main.rs and the serde camelCase types aligned. Store opens SQLite under app_local_data_dir, with samples(device, at, temp), records(device, kind, id, payload) and settings(name, payload). Primary keys are (device, at), (device, kind, id) and name respectively. Timestamps use UTC. Only samples expire after seven days.

## 3. Contracts

- scan() returns Drive[]. Serialize scans in App.vue. Skip while a dialog is open and disable hardware actions during a scan. Device identity comes from hardware.rs. Persist the opaque id and keep raw identifiers in the collector.
- benchmark({id,volume}), analyze({id}) and lookup({id}) return the flattened result with saved. On saved=false retain the result in store.unsaved[kind][id]. Only refreshHistory writes to the persisted view, guarded by per-device revisions.
- remove_record({id,kind,recordId}) targets one tuple. Use an empty recordId for the single replaceable spec. Retain the last valid value on lookup failure.
- save_config({config,key}) keeps non-secret configuration in settings under ai. Null keeps the credential and an empty string deletes it. Windows Credential Manager identity includes vendor, protocol and normalized endpoint. diagnostic_text builds the clipboard text from a field allowlist. AI actions require explicit user intent.

## 4. Validation and error matrix

| Condition | Expected behavior |
| --- | --- |
| Duplicate ids or hardware mapping changed | Reject ambiguous scan before caching or writing samples. Recheck volume identity before benchmark I/O. |
| Missing critical SMART fields | Unknown score unless an observed risk establishes a warning. Display missing readings as a dash. |
| Critical health, pending sectors, unmapped volume or insufficient free space | Reject benchmark. No arbitrary path input. |
| Stop or failed benchmark | Close the exclusive delete-on-close file. Do not insert a completed speed. |
| Invalid model claim, unknown host or unsupported capacity | Keep the previous verified spec. Never infer both directions from one transfer rate. |
| Late history response or failed save | Drop stale responses. Label session-only results as unsaved. |

## 5. Good, base and bad cases

Two separate physical disks can have the same model. Use distinct ids for comparison. A fresh device has no speed ratio. A single transfer number remains informational. Results above a valid limit may exceed 100%.

## 6. Tests required

Run the build and Rust tests in README.md. Confirm persistence_and_targeted_delete, model discovery against localhost and exclusive_scratch_file_is_removed_on_close (one 1 MiB block). The ignored inventory test reads local devices. Verify the unpacked app with Windows text scaling, the question popover, theme change and left/right swap. Release builds use custom-protocol to embed dist. Keep the WebView2 loader beside the executable on GNU builds.

## 7. Wrong and correct

Wrong: replace a missing score with 100 or derive identity from a drive letter. Correct: render null explicitly, key state by Drive.id, and check the volume mapping in hardware::check_volume before opening the temporary file.
