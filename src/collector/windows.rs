use super::{Collector, Listener, Proto};
use std::ffi::c_void;
use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, MIB_TCP6TABLE_OWNER_PID, MIB_TCP_STATE_LISTEN, MIB_TCPTABLE_OWNER_PID,
    TCP_TABLE_CLASS, TCP_TABLE_OWNER_PID_LISTENER,
};
use windows::Win32::Networking::WinSock::AF_INET6;

pub struct WindowsCollector;

impl WindowsCollector {
    pub fn new() -> Self {
        Self
    }
}

impl Collector for WindowsCollector {
    fn collect(&mut self) -> anyhow::Result<Vec<Listener>> {
        let mut out = Vec::new();
        out.extend(collect_v4()?);
        out.extend(collect_v6()?);
        Ok(out)
    }
}

fn collect_v4() -> anyhow::Result<Vec<Listener>> {
    // 关键逻辑：GetExtendedTcpTable 需要两次调用；第一次获取 buffer 大小，第二次填充数据。
    let mut size: u32 = 0;
    let ret = unsafe {
        GetExtendedTcpTable(
            None,
            &mut size,
            false,
            windows::Win32::Networking::WinSock::AF_INET.0 as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };

    if ret != ERROR_INSUFFICIENT_BUFFER.0 {
        // 部分系统上第一次调用可能返回 0 且 size=0（异常情况）；这里做防御处理。
        if ret == 0 && size > 0 {
            // ok
        } else if ret == 0 {
            return Ok(Vec::new());
        } else {
            anyhow::bail!("GetExtendedTcpTable(v4) 预取失败: {ret}");
        }
    }

    let mut buf = vec![0u8; size as usize];
    let ret = unsafe {
        GetExtendedTcpTable(
            Some(buf.as_mut_ptr().cast::<c_void>()),
            &mut size,
            false,
            windows::Win32::Networking::WinSock::AF_INET.0 as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        )
    };
    if ret != 0 {
        anyhow::bail!("GetExtendedTcpTable(v4) 失败: {ret}");
    }

    let table = unsafe { &*(buf.as_ptr().cast::<MIB_TCPTABLE_OWNER_PID>()) };
    let rows_ptr = table.table.as_ptr();
    let mut out = Vec::with_capacity(table.dwNumEntries as usize);
    for i in 0..table.dwNumEntries {
        let row = unsafe { *rows_ptr.add(i as usize) };
        if row.dwState != MIB_TCP_STATE_LISTEN.0 as u32 {
            continue;
        }

        // dwLocalPort 是网络字节序，低 16bit 存放端口（相当于 ntohs((u_short)dwLocalPort)）。
        let port = u16::from_be(row.dwLocalPort as u16);
        let pid = row.dwOwningPid;
        out.push(Listener {
            port,
            proto: Proto::Tcp4,
            pid: Some(pid),
            state: "LISTEN",
            local_addr: None,
        });
    }

    Ok(out)
}

fn collect_v6() -> anyhow::Result<Vec<Listener>> {
    let mut size: u32 = 0;
    let ret = unsafe {
        GetExtendedTcpTable(
            None,
            &mut size,
            false,
            AF_INET6.0 as u32,
            TCP_TABLE_CLASS(TCP_TABLE_OWNER_PID_LISTENER.0),
            0,
        )
    };

    if ret != ERROR_INSUFFICIENT_BUFFER.0 {
        if ret == 0 && size > 0 {
            // ok
        } else if ret == 0 {
            return Ok(Vec::new());
        } else {
            anyhow::bail!("GetExtendedTcpTable(v6) 预取失败: {ret}");
        }
    }

    let mut buf = vec![0u8; size as usize];
    let ret = unsafe {
        GetExtendedTcpTable(
            Some(buf.as_mut_ptr().cast::<c_void>()),
            &mut size,
            false,
            AF_INET6.0 as u32,
            TCP_TABLE_CLASS(TCP_TABLE_OWNER_PID_LISTENER.0),
            0,
        )
    };
    if ret != 0 {
        anyhow::bail!("GetExtendedTcpTable(v6) 失败: {ret}");
    }

    let table = unsafe { &*(buf.as_ptr().cast::<MIB_TCP6TABLE_OWNER_PID>()) };
    let rows_ptr = table.table.as_ptr();
    let mut out = Vec::with_capacity(table.dwNumEntries as usize);

    for i in 0..table.dwNumEntries {
        let row = unsafe { *rows_ptr.add(i as usize) };
        if row.dwState != MIB_TCP_STATE_LISTEN.0 as u32 {
            continue;
        }
        let port = u16::from_be(row.dwLocalPort as u16);
        let pid = row.dwOwningPid;
        out.push(Listener {
            port,
            proto: Proto::Tcp6,
            pid: Some(pid),
            state: "LISTEN",
            local_addr: None,
        });
    }

    Ok(out)
}
