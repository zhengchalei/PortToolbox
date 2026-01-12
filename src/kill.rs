#[derive(Clone, Copy, Debug)]
pub enum KillMode {
    Normal,
    Force,
}

pub fn kill_process(pid: u32, mode: KillMode) -> anyhow::Result<()> {
    #[cfg(windows)]
    return kill_windows(pid, mode);

    #[cfg(unix)]
    return kill_unix(pid, mode);

    #[cfg(not(any(windows, unix)))]
    anyhow::bail!("当前平台不支持结束进程");
}

#[cfg(unix)]
fn kill_unix(pid: u32, mode: KillMode) -> anyhow::Result<()> {
    let sig = match mode {
        KillMode::Normal => libc::SIGTERM,
        KillMode::Force => libc::SIGKILL,
    };

    // 关键逻辑：Unix 上用 kill(2) 发送信号；失败通常是权限不足或 PID 不存在。
    let rc = unsafe { libc::kill(pid as i32, sig) };
    if rc != 0 {
        let err = std::io::Error::last_os_error();
        anyhow::bail!("kill({pid}, {sig}) 失败: {err}");
    }
    Ok(())
}

#[cfg(windows)]
fn kill_windows(pid: u32, mode: KillMode) -> anyhow::Result<()> {
    use anyhow::Context;

    // 关键逻辑：Windows 没有 SIGTERM/SIGKILL 等价物；这里用 taskkill 语义映射：
    // - Normal: taskkill /PID <pid> /T
    // - Force : taskkill /PID <pid> /T /F
    let mut cmd = std::process::Command::new("taskkill");
    cmd.arg("/PID").arg(pid.to_string()).arg("/T");
    if matches!(mode, KillMode::Force) {
        cmd.arg("/F");
    }
    let out = cmd.output().context("执行 taskkill 失败")?;
    if !out.status.success() {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr);
        anyhow::bail!("taskkill 失败: status={} stdout={stdout} stderr={stderr}", out.status);
    }
    Ok(())
}
