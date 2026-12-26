use crate::store::Result;
use std::{ffi::OsStr, os::windows::ffi::OsStrExt, ptr};
use windows_sys::Win32::{
    Foundation::{GlobalFree, HWND},
    System::{
        DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData},
        Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE},
    },
    UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL},
};

pub fn copy(hwnd: HWND, text: &str) -> Result<()> {
    let data: Vec<u16> = text.encode_utf16().chain([0]).collect();
    // SAFETY: CF_UNICODETEXT requires NUL-terminated UTF-16 in a movable allocation.
    // Windows owns it only on successful SetClipboardData.
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(data.as_slice()));
        if memory.is_null() {
            return Err("无法分配剪贴板内存".into());
        }
        let dest = GlobalLock(memory);
        if dest.is_null() {
            GlobalFree(memory);
            return Err("无法写入剪贴板".into());
        }
        ptr::copy_nonoverlapping(data.as_ptr(), dest.cast(), data.len());
        GlobalUnlock(memory);
        let mut ok = false;
        if OpenClipboard(hwnd) != 0 {
            ok = EmptyClipboard() != 0 && !SetClipboardData(13, memory).is_null();
            CloseClipboard();
        }
        if !ok {
            GlobalFree(memory);
            return Err("无法访问剪贴板".into());
        }
    }
    Ok(())
}

fn shell(verb: &str, target: &OsStr) -> Result<()> {
    let op: Vec<_> = verb.encode_utf16().chain([0]).collect();
    let path: Vec<_> = target.encode_wide().chain([0]).collect();
    // SAFETY: both inputs are terminated wide strings with validated callers.
    let code = unsafe {
        ShellExecuteW(
            ptr::null_mut(),
            op.as_ptr(),
            path.as_ptr(),
            ptr::null(),
            ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    if code as isize <= 32 {
        return Err("操作已取消或 Windows 无法打开目标。".into());
    }
    Ok(())
}

pub fn official_site(url: &str) -> Result<()> {
    if !crate::ai::valid_source(url) {
        return Err("非厂商官方地址。".into());
    }
    shell("open", OsStr::new(url))
}
pub fn elevate() -> Result<()> {
    let exe = std::env::current_exe().map_err(|_| "无法定位程序")?;
    shell("runas", exe.as_os_str())
}
