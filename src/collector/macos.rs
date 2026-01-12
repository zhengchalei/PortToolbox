use super::{Collector, Listener, Proto};
use anyhow::Context;
use libc::{c_int, c_void};
use std::mem;

pub struct MacosCollector;

impl MacosCollector {
    pub fn new() -> Self {
        Self
    }
}

impl Collector for MacosCollector {
    fn collect(&mut self) -> anyhow::Result<Vec<Listener>> {
        // 关键逻辑：macOS 通过 libproc 枚举进程->FD->socket 信息，过滤出 TCP LISTEN。
        let pids = list_all_pids().context("获取 PID 列表失败")?;
        let mut out = Vec::new();

        for pid in pids {
            if pid <= 0 {
                continue;
            }

            let fds = match list_pid_fds(pid) {
                Ok(v) => v,
                Err(_) => continue, // 权限不足/进程瞬时退出
            };

            for fd in fds {
                if fd.proc_fdtype != PROX_FDTYPE_SOCKET {
                    continue;
                }
                let mut sfi: socket_fdinfo = unsafe { mem::zeroed() };
                let got = unsafe {
                    proc_pidfdinfo(
                        pid,
                        fd.proc_fd,
                        PROC_PIDFDSOCKETINFO,
                        (&mut sfi as *mut socket_fdinfo).cast::<c_void>(),
                        mem::size_of::<socket_fdinfo>() as c_int,
                    )
                };
                if got as usize != mem::size_of::<socket_fdinfo>() {
                    continue;
                }

                if sfi.psi.soi_kind != SOCKINFO_TCP {
                    continue;
                }
                if sfi.psi.soi_protocol != libc::IPPROTO_TCP {
                    continue;
                }

                let tcp = unsafe { sfi.psi.soi_proto.pri_tcp };
                if tcp.tcpsi_state != TSI_S_LISTEN {
                    continue;
                }

                // insi_lport 是网络字节序。
                let port = u16::from_be(tcp.tcpsi_ini.insi_lport as u16);
                if port == 0 {
                    continue;
                }

                out.push(Listener {
                    port,
                    proto: match tcp.tcpsi_ini.insi_vflag as u32 {
                        INI_IPV6 => Proto::Tcp6,
                        _ => Proto::Tcp4,
                    },
                    pid: Some(pid as u32),
                    state: "LISTEN",
                    local_addr: None,
                });
            }
        }

        Ok(out)
    }
}

fn list_all_pids() -> anyhow::Result<Vec<c_int>> {
    // proc_listpids 返回填充的字节数；buffer 元素类型是 pid_t(int)。
    let mut cap = 4096usize;
    loop {
        let mut buf = vec![0i32; cap];
        let bytes = unsafe {
            proc_listpids(
                PROC_ALL_PIDS,
                0,
                buf.as_mut_ptr().cast::<c_void>(),
                (buf.len() * mem::size_of::<i32>()) as c_int,
            )
        };
        if bytes <= 0 {
            anyhow::bail!("proc_listpids 返回 {bytes}");
        }
        let count = (bytes as usize) / mem::size_of::<i32>();
        if count < buf.len() {
            buf.truncate(count);
            return Ok(buf);
        }
        cap *= 2;
    }
}

fn list_pid_fds(pid: c_int) -> anyhow::Result<Vec<proc_fdinfo>> {
    let mut cap = 256usize;
    loop {
        let mut buf = vec![proc_fdinfo::default(); cap];
        let bytes = unsafe {
            proc_pidinfo(
                pid,
                PROC_PIDLISTFDS,
                0,
                buf.as_mut_ptr().cast::<c_void>(),
                (buf.len() * mem::size_of::<proc_fdinfo>()) as c_int,
            )
        };
        if bytes <= 0 {
            anyhow::bail!("proc_pidinfo(PROC_PIDLISTFDS) 返回 {bytes}");
        }
        let count = (bytes as usize) / mem::size_of::<proc_fdinfo>();
        if count < buf.len() {
            buf.truncate(count);
            return Ok(buf);
        }
        cap *= 2;
    }
}

// ===== libproc FFI（结构/常量来自 Apple XNU 的 proc_info.h）=====

const PROC_ALL_PIDS: u32 = 1;
const PROC_PIDLISTFDS: c_int = 1;
const PROC_PIDFDSOCKETINFO: c_int = 3;
const PROX_FDTYPE_SOCKET: u32 = 2;
const SOCKINFO_TCP: c_int = 2;
const TSI_S_LISTEN: c_int = 1;

const INI_IPV6: u32 = 0x2;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct proc_fdinfo {
    proc_fd: i32,
    proc_fdtype: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct proc_fileinfo {
    fi_openflags: u32,
    fi_status: u32,
    fi_offset: libc::off_t,
    fi_type: i32,
    fi_guardflags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct vinfo_stat {
    vst_dev: u32,
    vst_mode: u16,
    vst_nlink: u16,
    vst_ino: u64,
    vst_uid: libc::uid_t,
    vst_gid: libc::gid_t,
    vst_atime: i64,
    vst_atimensec: i64,
    vst_mtime: i64,
    vst_mtimensec: i64,
    vst_ctime: i64,
    vst_ctimensec: i64,
    vst_birthtime: i64,
    vst_birthtimensec: i64,
    vst_size: libc::off_t,
    vst_blocks: i64,
    vst_blksize: i32,
    vst_flags: u32,
    vst_gen: u32,
    vst_rdev: u32,
    vst_qspare: [i64; 2],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct sockbuf_info {
    sbi_cc: u32,
    sbi_hiwat: u32,
    sbi_mbcnt: u32,
    sbi_mbmax: u32,
    sbi_lowat: u32,
    sbi_flags: i16,
    sbi_timeo: i16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct in4in6_addr {
    i46a_pad32: [u32; 3],
    i46a_addr4: libc::in_addr,
}

#[repr(C)]
#[derive(Clone, Copy)]
union in4in6_addr_union {
    ina_46: in4in6_addr,
    ina_6: libc::in6_addr,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct in_sockinfo {
    insi_fport: c_int,
    insi_lport: c_int,
    insi_gencnt: u64,
    insi_flags: u32,
    insi_flow: u32,
    insi_vflag: u8,
    insi_ip_ttl: u8,
    rfu_1: u32,
    insi_faddr: in4in6_addr_union,
    insi_laddr: in4in6_addr_union,
    insi_v4: in_sockinfo_v4,
    insi_v6: in_sockinfo_v6,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct in_sockinfo_v4 {
    in4_tos: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct in_sockinfo_v6 {
    in6_hlim: u8,
    in6_cksum: c_int,
    in6_ifindex: u16,
    in6_hops: i16,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct tcp_sockinfo {
    tcpsi_ini: in_sockinfo,
    tcpsi_state: c_int,
    tcpsi_timer: [c_int; 4],
    tcpsi_mss: c_int,
    tcpsi_flags: u32,
    rfu_1: u32,
    tcpsi_tp: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct un_sockinfo {
    unsi_conn_so: u64,
    unsi_conn_pcb: u64,
    unsi_addr: sockaddr_un_union,
    unsi_caddr: sockaddr_un_union,
}

#[repr(C)]
#[derive(Clone, Copy)]
union sockaddr_un_union {
    ua_sun: libc::sockaddr_un,
    ua_dummy: [u8; libc::SOCK_MAXADDRLEN as usize],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ndrv_info {
    ndrvsi_if_family: u32,
    ndrvsi_if_unit: u32,
    ndrvsi_if_name: [u8; 16], // IF_NAMESIZE
}

#[repr(C)]
#[derive(Clone, Copy)]
struct kern_event_info {
    kesi_vendor_code_filter: u32,
    kesi_class_filter: u32,
    kesi_subclass_filter: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct kern_ctl_info {
    kcsi_id: u32,
    kcsi_reg_unit: u32,
    kcsi_flags: u32,
    kcsi_recvbufsize: u32,
    kcsi_sendbufsize: u32,
    kcsi_unit: u32,
    kcsi_name: [u8; 96], // MAX_KCTL_NAME
}

#[repr(C)]
#[derive(Clone, Copy)]
struct vsock_sockinfo {
    local_cid: u32,
    local_port: u32,
    remote_cid: u32,
    remote_port: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
union socket_info_proto {
    pri_in: in_sockinfo,
    pri_tcp: tcp_sockinfo,
    pri_un: un_sockinfo,
    pri_ndrv: ndrv_info,
    pri_kern_event: kern_event_info,
    pri_kern_ctl: kern_ctl_info,
    pri_vsock: vsock_sockinfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct socket_info {
    soi_stat: vinfo_stat,
    soi_so: u64,
    soi_pcb: u64,
    soi_type: c_int,
    soi_protocol: c_int,
    soi_family: c_int,
    soi_options: i16,
    soi_linger: i16,
    soi_state: i16,
    soi_qlen: i16,
    soi_incqlen: i16,
    soi_qlimit: i16,
    soi_timeo: i16,
    soi_error: u16,
    soi_oobmark: u32,
    soi_rcv: sockbuf_info,
    soi_snd: sockbuf_info,
    soi_kind: c_int,
    rfu_1: u32,
    soi_proto: socket_info_proto,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct socket_fdinfo {
    pfi: proc_fileinfo,
    psi: socket_info,
}

unsafe extern "C" {
    fn proc_listpids(
        type_: u32,
        typeinfo: u32,
        buffer: *mut c_void,
        buffersize: c_int,
    ) -> c_int;

    fn proc_pidinfo(
        pid: c_int,
        flavor: c_int,
        arg: u64,
        buffer: *mut c_void,
        buffersize: c_int,
    ) -> c_int;

    fn proc_pidfdinfo(
        pid: c_int,
        fd: c_int,
        flavor: c_int,
        buffer: *mut c_void,
        buffersize: c_int,
    ) -> c_int;
}
