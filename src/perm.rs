#[cfg(windows)]
pub fn is_admin() -> bool {
    // 关键逻辑：非管理员模式下，部分 PID/进程信息与结束进程操作会受限，需要显式提示用户。
    unsafe { windows::Win32::UI::Shell::IsUserAnAdmin().as_bool() }
}

#[cfg(unix)]
pub fn is_admin() -> bool {
    unsafe { libc::geteuid() == 0 }
}

#[cfg(not(any(windows, unix)))]
pub fn is_admin() -> bool {
    false
}

