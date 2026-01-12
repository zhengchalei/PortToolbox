use super::{Collector, Listener, Proto};
use anyhow::Context;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

pub struct LinuxCollector;

impl LinuxCollector {
    pub fn new() -> Self {
        Self
    }
}

impl Collector for LinuxCollector {
    fn collect(&mut self) -> anyhow::Result<Vec<Listener>> {
        // 关键逻辑：Linux 监听端口来源于 /proc/net/tcp(/tcp6)，但 PID 绑定需要 inode -> /proc/<pid>/fd 扫描。
        let mut sockets = Vec::new();
        sockets.extend(parse_proc_net_tcp("/proc/net/tcp", Proto::Tcp4)?);
        sockets.extend(parse_proc_net_tcp("/proc/net/tcp6", Proto::Tcp6)?);

        let wanted_inodes: HashSet<u64> = sockets.iter().map(|s| s.inode).collect();
        let inode_to_pid = build_inode_pid_map(&wanted_inodes)?;

        Ok(sockets
            .into_iter()
            .map(|s| Listener {
                port: s.port,
                proto: s.proto,
                pid: inode_to_pid.get(&s.inode).copied(),
                state: "LISTEN",
                local_addr: Some(s.local_addr),
            })
            .collect())
    }
}

#[derive(Clone, Debug)]
struct ProcSocket {
    port: u16,
    inode: u64,
    proto: Proto,
    local_addr: String,
}

fn parse_proc_net_tcp(path: &str, proto: Proto) -> anyhow::Result<Vec<ProcSocket>> {
    let content = fs::read_to_string(path).with_context(|| format!("读取 {path} 失败"))?;
    let mut out = Vec::new();
    for (idx, line) in content.lines().enumerate() {
        // 第一行是表头
        if idx == 0 {
            continue;
        }
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 10 {
            continue;
        }

        let local = cols[1];
        let state = cols[3];
        if state != "0A" {
            continue; // 0A = TCP_LISTEN
        }

        let inode: u64 = cols[9].parse().unwrap_or(0);
        if inode == 0 {
            continue;
        }

        if let Some((addr, port)) = parse_hex_addr_port(local, proto) {
            out.push(ProcSocket {
                port,
                inode,
                proto,
                local_addr: addr,
            });
        }
    }
    Ok(out)
}

fn parse_hex_addr_port(input: &str, proto: Proto) -> Option<(String, u16)> {
    let mut parts = input.split(':');
    let addr_hex = parts.next()?;
    let port_hex = parts.next()?;
    let port = u16::from_str_radix(port_hex, 16).ok()?;

    let addr = match proto {
        Proto::Tcp4 => {
            if addr_hex.len() != 8 {
                return None;
            }
            let raw = u32::from_str_radix(addr_hex, 16).ok()?;
            let bytes = raw.to_le_bytes();
            format!("{}.{}.{}.{}", bytes[0], bytes[1], bytes[2], bytes[3])
        }
        Proto::Tcp6 => {
            if addr_hex.len() != 32 {
                return None;
            }
            // /proc/net/tcp6 是 32 个 hex 字符，按小端 32bit 分组。
            let mut bytes = [0u8; 16];
            for i in 0..4 {
                let chunk = &addr_hex[i * 8..(i + 1) * 8];
                let raw = u32::from_str_radix(chunk, 16).ok()?;
                bytes[i * 4..(i + 1) * 4].copy_from_slice(&raw.to_le_bytes());
            }
            let addr = std::net::Ipv6Addr::from(bytes);
            addr.to_string()
        }
    };

    Some((addr, port))
}

fn build_inode_pid_map(wanted_inodes: &HashSet<u64>) -> anyhow::Result<HashMap<u64, u32>> {
    let mut out: HashMap<u64, u32> = HashMap::new();
    let proc_dir = Path::new("/proc");
    for entry in fs::read_dir(proc_dir).context("遍历 /proc 失败")? {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        let file_name = entry.file_name();
        let pid_str = match file_name.to_str() {
            Some(s) => s,
            None => continue,
        };
        let pid: u32 = match pid_str.parse() {
            Ok(p) => p,
            Err(_) => continue,
        };

        // 关键逻辑：socket inode 通过 /proc/<pid>/fd/<n> 的符号链接暴露出来。
        let fd_dir = entry.path().join("fd");
        let dir_iter = match fs::read_dir(&fd_dir) {
            Ok(it) => it,
            Err(_) => continue, // 权限不足或进程瞬时退出
        };

        for fd in dir_iter.flatten() {
            let link = match fs::read_link(fd.path()) {
                Ok(l) => l,
                Err(_) => continue,
            };
            let link_str = match link.to_str() {
                Some(s) => s,
                None => continue,
            };
            if let Some(inode) = parse_socket_inode(link_str) {
                if !wanted_inodes.contains(&inode) {
                    continue;
                }
                out.entry(inode).or_insert(pid);
                if out.len() == wanted_inodes.len() {
                    return Ok(out);
                }
            }
        }
    }
    Ok(out)
}

fn parse_socket_inode(link: &str) -> Option<u64> {
    // socket:[12345]
    let prefix = "socket:[";
    if !link.starts_with(prefix) || !link.ends_with(']') {
        return None;
    }
    link[prefix.len()..link.len() - 1].parse().ok()
}

