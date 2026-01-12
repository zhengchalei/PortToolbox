#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Proto {
    Tcp4,
    Tcp6,
}

impl Proto {
    pub fn as_str(self) -> &'static str {
        match self {
            Proto::Tcp4 => "TCP4",
            Proto::Tcp6 => "TCP6",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Listener {
    pub port: u16,
    pub proto: Proto,
    pub pid: Option<u32>,
    pub state: &'static str,
    pub local_addr: Option<String>,
}

pub trait Collector {
    fn collect(&mut self) -> anyhow::Result<Vec<Listener>>;
}

pub fn default_collector() -> Box<dyn Collector> {
    #[cfg(windows)]
    return Box::new(windows::WindowsCollector::new());

    #[cfg(target_os = "linux")]
    return Box::new(linux::LinuxCollector::new());

    #[cfg(target_os = "macos")]
    return Box::new(macos::MacosCollector::new());

    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    return Box::new(unsupported::UnsupportedCollector);
}

#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
mod linux;

#[cfg(target_os = "macos")]
mod macos;

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod unsupported {
    use super::*;

    pub struct UnsupportedCollector;

    impl Collector for UnsupportedCollector {
        fn collect(&mut self) -> anyhow::Result<Vec<Listener>> {
            anyhow::bail!("当前平台暂不支持端口采集");
        }
    }
}
