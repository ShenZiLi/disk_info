//! One user-initiated sequential pass through a fresh, delete-on-close file.
//! The benchmark has no interface accepting a path or a raw device.
use crate::{
    hardware::{self, Drive},
    store::{self, Result, Speed},
};
use serde::Serialize;
use std::{
    fs::{File, OpenOptions},
    io::{Read, Seek, Write},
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

const BLOCK: usize = 1024 * 1024;
const COUNT: usize = 1024;
const SIZE: u64 = (BLOCK * COUNT) as u64;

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
                    | FILE_FLAG_SEQUENTIAL_SCAN,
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

fn pass<T: Read + Write + Seek>(
    file: &mut T,
    id: &str,
    job: &Job<'_>,
    count: usize,
    mut emit: impl FnMut(Progress),
) -> Result<(f64, f64)> {
    // A sector-aligned slice is required for FILE_FLAG_NO_BUFFERING.
    const ALIGN: usize = 65536;
    let mut buffer = vec![0u8; BLOCK + ALIGN - 1];
    let offset = buffer.as_ptr().align_offset(ALIGN);
    let bytes = &mut buffer[offset..offset + BLOCK];
    let mut seed = Uuid::new_v4().as_u128() as u64;
    for chunk in bytes.as_chunks_mut::<8>().0 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        chunk.copy_from_slice(&seed.to_ne_bytes());
    }
    let mut write = None;
    let mut read = None;
    for reading in [false, true] {
        if reading {
            file.rewind().map_err(|_| "临时文件定位失败")?
        }
        let start = Instant::now();
        for i in 1..=count {
            job.check()?;
            let n = if reading {
                file.read(bytes)
            } else {
                bytes[..8].copy_from_slice(&(i as u64).to_le_bytes());
                file.write(bytes)
            }
            .map_err(|_| "读写中断，请检查设备和可用空间。")?;
            if n != BLOCK {
                return Err("读写不完整，已终止测速。".into());
            }
            if i % 16 == 0 || i == count {
                let rate = Some(mb_per_sec(i * BLOCK, start));
                if reading {
                    read = rate
                } else {
                    write = rate
                }
                emit(Progress {
                    id: id.to_string(),
                    percent: (if reading { 50 } else { 0 }) + i * 50 / count,
                    read,
                    write,
                });
            }
        }
    }
    job.check()?;
    Ok((read.ok_or("未完成读取")?, write.ok_or("未完成写入")?))
}

pub fn measure(
    d: &Drive,
    volume: &str,
    job: &Job<'_>,
    emit: impl FnMut(Progress),
) -> Result<Speed> {
    eligible(d, volume)?;
    hardware::check_volume(&d.id, volume)?;
    job.check()?;
    let mut file = temporary(volume)?;
    let (read, write) = pass(&mut file, &d.id, job, COUNT, emit)?;
    drop(file);
    Ok(Speed {
        id: Uuid::new_v4().to_string(),
        at: store::now(),
        volume: volume.to_string(),
        read,
        write,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    #[test]
    fn both_phases_and_cancel() {
        let slot = Slot::default();
        let job = slot.start("one").unwrap();
        assert!(slot.start("two").is_err());
        let mut f = Cursor::new(vec![]);
        let mut seen = vec![];
        pass(&mut f, "one", &job, 1, |p| seen.push(p.percent)).unwrap();
        assert_eq!(seen, [50, 100]);
        slot.cancel("two").unwrap();
        assert!(job.check().is_ok());
        assert!(pass(&mut f, "one", &job, 1, |_| slot.cancel("one").unwrap()).is_err());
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
        let (read, write) = pass(&mut f, "scratch", &job, 1, |_| {}).unwrap();
        assert!(read > 0. && write > 0.);
        assert_eq!(f.metadata().unwrap().len(), BLOCK as u64);
        drop(f);
        assert!(!p.exists());
    }
}
