//! One user-initiated 4 KiB random read then write pass through a fresh, delete-on-close file.
//! The benchmark has no interface accepting a path or a raw device.
use crate::{
    hardware::{self, Drive},
    store::{self, Result, Speed},
};
use serde::Serialize;
use std::{
    fs::{File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Instant,
};
use uuid::Uuid;
use windows_sys::Win32::Storage::FileSystem::*;

const BLOCK: usize = 4096;
const CHUNK: usize = 1024 * 1024;
const CHUNKS: usize = 1024;
const SIZE: u64 = (CHUNK * CHUNKS) as u64;
// Random offsets are spread over the whole prepared file.
const BLOCKS: usize = (CHUNK * CHUNKS) / BLOCK;
// Each random phase runs at least this long, and at least this many operations.
const PHASE: f64 = 5.;
const MIN_OPS: usize = 256;

#[derive(Clone, Serialize)]
pub struct Progress {
    id: String,
    percent: usize,
    read: Option<f64>,
    write: Option<f64>,
}

#[derive(Default)]
pub struct Slot(Mutex<Option<(String, Arc<AtomicBool>)>>);
pub struct Job<'a> {
    slot: &'a Slot,
    stop: Arc<AtomicBool>,
}
impl Slot {
    pub fn start(&self, id: &str) -> Result<Job<'_>> {
        let mut state = self.0.lock().map_err(|_| "测速状态异常")?;
        if state.is_some() {
            return Err("已有测速正在进行。".into());
        }
        let stop = Arc::new(AtomicBool::new(false));
        *state = Some((id.to_owned(), stop.clone()));
        Ok(Job { slot: self, stop })
    }
    pub fn cancel(&self, id: &str) -> Result<()> {
        if let Some((drive, flag)) = &*self.0.lock().map_err(|_| "测速状态异常")? {
            if id == drive {
                flag.store(true, Ordering::Release);
            }
        }
        Ok(())
    }
}
impl Drop for Job<'_> {
    fn drop(&mut self) {
        if let Ok(mut slot) = self.slot.0.lock() {
            *slot = None;
        }
    }
}
impl Job<'_> {
    fn check(&self) -> Result<()> {
        if self.stop.load(Ordering::Acquire) {
            Err("已取消测速".into())
        } else {
            Ok(())
        }
    }
}

fn eligible(d: &Drive, volume: &str) -> Result<()> {
    if d.level == "critical" || d.pending.unwrap_or(0) > 0 {
        return Err("检测到数据风险，请先备份，已暂停写入测速。".into());
    }
    if !matches!(volume.as_bytes(), [b'A'..=b'Z', b':'])
        || !d.volumes.iter().any(|v| v.letter == volume)
    {
        return Err("无效的本地卷，请重新检测。".into());
    }
    Ok(())
}

fn temporary(volume: &str) -> Result<File> {
    let root = format!("{volume}\\");
    let wide: Vec<_> = root.encode_utf16().chain([0]).collect();
    let mut free = 0;
    // SAFETY: NUL-terminated root, one valid output pointer, optional outputs null.
    if unsafe {
        GetDiskFreeSpaceExW(
            wide.as_ptr(),
            &mut free,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    } == 0
        || free < SIZE
    {
        return Err("无法确认剩余空间，或可用空间不足 1 GiB。".into());
    }
    let name = format!(".disklens-{}.tmp", Uuid::new_v4());
    let temp = std::env::temp_dir();
    let mut folders = vec![PathBuf::from(&root)];
    if temp
        .to_string_lossy()
        .to_ascii_uppercase()
        .starts_with(&root)
    {
        folders.insert(0, temp);
    }
    for folder in folders {
        let result = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .share_mode(0)
            .custom_flags(
                FILE_FLAG_DELETE_ON_CLOSE
                    | FILE_FLAG_NO_BUFFERING
                    | FILE_FLAG_WRITE_THROUGH
                    | FILE_FLAG_RANDOM_ACCESS,
            )
            .open(folder.join(&name));
        if let Ok(file) = result {
            // Check the resolved drive too, including redirected temporary directories.
            let mut buf = vec![0u16; 32768];
            // SAFETY: open handle and buffer with its actual capacity.
            let n = unsafe {
                GetFinalPathNameByHandleW(
                    file.as_raw_handle(),
                    buf.as_mut_ptr(),
                    buf.len() as u32,
                    0,
                )
            } as usize;
            if n > 0
                && n < buf.len()
                && String::from_utf16_lossy(&buf[..n])
                    .to_ascii_uppercase()
                    .starts_with(&format!(r"\\?\{root}"))
            {
                return Ok(file);
            }
        }
    }
    Err("无法在该卷创建独占临时文件，请检查写入权限和卷状态。".into())
}

fn mb_per_sec(bytes: usize, start: Instant) -> f64 {
    (bytes as f64 / start.elapsed().as_secs_f64().max(1e-6) / 100_000.).round() / 10.
}

// A sector-aligned slice is required for FILE_FLAG_NO_BUFFERING.
struct Scratch {
    data: Vec<u8>,
    offset: usize,
}
impl Scratch {
    fn new() -> Self {
        const ALIGN: usize = 65536;
        let data = vec![0u8; CHUNK + ALIGN - 1];
        let offset = data.as_ptr().align_offset(ALIGN);
        let mut scratch = Self { data, offset };
        let mut seed = Uuid::new_v4().as_u128() as u64;
        for chunk in scratch.chunk().as_chunks_mut::<8>().0 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            chunk.copy_from_slice(&seed.to_ne_bytes());
        }
        scratch
    }
    fn chunk(&mut self) -> &mut [u8] {
        &mut self.data[self.offset..self.offset + CHUNK]
    }
    fn block(&mut self) -> &mut [u8] {
        &mut self.data[self.offset..self.offset + BLOCK]
    }
}

fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

// Preparing the file is not measured: 0 to 40 percent.
fn fill<T: Write>(
    file: &mut T,
    id: &str,
    job: &Job<'_>,
    scratch: &mut Scratch,
    chunks: usize,
    emit: &mut dyn FnMut(Progress),
) -> Result<()> {
    for i in 1..=chunks {
        job.check()?;
        scratch.chunk()[..8].copy_from_slice(&(i as u64).to_le_bytes());
        file.write_all(scratch.chunk())
            .map_err(|_| "写入中断，请检查设备和可用空间。")?;
        if i % 16 == 0 {
            emit(Progress {
                id: id.to_string(),
                percent: i * 40 / chunks,
                read: None,
                write: None,
            });
        }
    }
    Ok(())
}

// One timed random phase. `base` is the progress percentage at its start.
struct Phase {
    blocks: usize,
    writing: bool,
    base: usize,
    seconds: f64,
}

// Synchronous 4 KiB operations at random offsets: queue depth 1, no host cache.
fn scatter<T: Read + Write + Seek>(
    file: &mut T,
    id: &str,
    job: &Job<'_>,
    scratch: &mut Scratch,
    phase: Phase,
    emit: &mut dyn FnMut(Progress),
) -> Result<f64> {
    let Phase {
        blocks,
        writing,
        base,
        seconds,
    } = phase;
    let mut seed = Uuid::new_v4().as_u128() as u64;
    let start = Instant::now();
    let mut done = 0usize;
    loop {
        job.check()?;
        let offset = (next(&mut seed) as usize % blocks) * BLOCK;
        file.seek(SeekFrom::Start(offset as u64))
            .map_err(|_| "临时文件定位失败")?;
        let block = scratch.block();
        let n = if writing {
            block[..8].copy_from_slice(&(done as u64 + 1).to_le_bytes());
            file.write(block)
        } else {
            file.read(block)
        }
        .map_err(|_| "读写中断，请检查设备和可用空间。")?;
        if n != BLOCK {
            return Err("读写不完整，已终止测速。".into());
        }
        done += 1;
        if done % 128 == 0 {
            let elapsed = start.elapsed().as_secs_f64();
            let rate = mb_per_sec(done * BLOCK, start);
            emit(Progress {
                id: id.to_string(),
                percent: base + (30. * (elapsed / seconds).min(1.)) as usize,
                read: (!writing).then_some(rate),
                write: writing.then_some(rate),
            });
            // A very slow device may not reach the operation floor in time.
            if done >= MIN_OPS && elapsed >= seconds
                || seconds > 0. && done >= 32 && elapsed >= seconds * 3.
            {
                return Ok(rate);
            }
        }
    }
}

pub fn measure(
    d: &Drive,
    volume: &str,
    job: &Job<'_>,
    mut emit: impl FnMut(Progress),
) -> Result<Speed> {
    eligible(d, volume)?;
    hardware::check_volume(&d.id, volume)?;
    job.check()?;
    let mut file = temporary(volume)?;
    let mut scratch = Scratch::new();
    fill(&mut file, &d.id, job, &mut scratch, CHUNKS, &mut emit)?;
    let read = scatter(
        &mut file,
        &d.id,
        job,
        &mut scratch,
        Phase {
            blocks: BLOCKS,
            writing: false,
            base: 40,
            seconds: PHASE,
        },
        &mut emit,
    )?;
    let write = scatter(
        &mut file,
        &d.id,
        job,
        &mut scratch,
        Phase {
            blocks: BLOCKS,
            writing: true,
            base: 70,
            seconds: PHASE,
        },
        &mut emit,
    )?;
    job.check()?;
    drop(file);
    Ok(Speed {
        id: Uuid::new_v4().to_string(),
        at: store::now(),
        volume: volume.to_string(),
        read,
        write,
        mode: "random".into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    #[test]
    fn random_phases_and_cancel() {
        let slot = Slot::default();
        let job = slot.start("one").unwrap();
        assert!(slot.start("two").is_err());
        let mut f = Cursor::new(vec![]);
        let mut scratch = Scratch::new();
        let mut seen: Vec<usize> = vec![];
        fill(&mut f, "one", &job, &mut scratch, 16, &mut |p| seen.push(p.percent)).unwrap();
        assert_eq!(seen.last(), Some(&40));
        let mut seen: Vec<Progress> = vec![];
        let read = scatter(
            &mut f,
            "one",
            &job,
            &mut scratch,
            Phase {
                blocks: 4096,
                writing: false,
                base: 40,
                seconds: 0.,
            },
            &mut |p| seen.push(p),
        )
        .unwrap();
        assert!(read > 0.);
        assert_eq!(seen.len(), 2);
        assert_eq!((seen[1].percent, seen[1].read.is_some(), seen[1].write), (70, true, None));
        let write = scatter(
            &mut f,
            "one",
            &job,
            &mut scratch,
            Phase {
                blocks: 4096,
                writing: true,
                base: 70,
                seconds: 0.,
            },
            &mut |p| seen.push(p),
        )
        .unwrap();
        assert!(write > 0.);
        assert_eq!((seen[3].percent, seen[3].write.is_some()), (100, true));
        slot.cancel("two").unwrap();
        assert!(job.check().is_ok());
        assert!(scatter(
            &mut f,
            "one",
            &job,
            &mut scratch,
            Phase {
                blocks: 4096,
                writing: true,
                base: 70,
                seconds: 5.,
            },
            &mut |_| slot.cancel("one").unwrap()
        )
        .is_err());
        drop(job);
        assert!(slot.start("two").is_ok());
    }
    #[test]
    fn exclusive_scratch_file_is_removed_on_close() {
        let temp = std::env::temp_dir();
        let dir = temp.to_str().unwrap();
        if dir.as_bytes().get(1) != Some(&b':') {
            return;
        }
        let mut f = temporary(&dir[..2].to_ascii_uppercase()).unwrap();
        let mut path = vec![0u16; 32768];
        let n = unsafe { GetFinalPathNameByHandleW(f.as_raw_handle(), path.as_mut_ptr(), 32768, 0) }
            as usize;
        let p = PathBuf::from(String::from_utf16_lossy(&path[..n]));
        assert!(p.exists());
        let slot = Slot::default();
        let job = slot.start("scratch").unwrap();
        let mut scratch = Scratch::new();
        fill(&mut f, "scratch", &job, &mut scratch, 16, &mut |_| {}).unwrap();
        let phase = |writing, base| Phase {
            blocks: 4096,
            writing,
            base,
            seconds: 0.,
        };
        let read = scatter(
            &mut f,
            "scratch",
            &job,
            &mut scratch,
            phase(false, 40),
            &mut |_| {},
        )
        .unwrap();
        let write = scatter(
            &mut f,
            "scratch",
            &job,
            &mut scratch,
            phase(true, 70),
            &mut |_| {},
        )
        .unwrap();
        assert!(read > 0. && write > 0.);
        assert_eq!(f.metadata().unwrap().len(), (16 * CHUNK) as u64);
        drop(f);
        assert!(!p.exists());
    }
}
