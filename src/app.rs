use crate::{collector::Listener, format, perm};
use ratatui::widgets::TableState;
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessesToUpdate, System};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppMode {
    Edit,
    Navigation,
}

#[derive(Clone, Debug)]
pub struct RowData {
    pub port: u16,
    pub local_addr: String,
    pub proto: &'static str,
    pub pid: Option<u32>,
    pub state: &'static str,
    pub process_name: String,
    pub user: String,
    pub mem_bytes: u64,
    pub exe: String,
    pub cmd: String,
}

pub struct App {
    mode: AppMode,
    filter: String,
    cursor_on: bool,
    last_blink: Instant,

    is_admin: bool,
    status: String,
    force_refresh: bool,

    show_detail: bool,
    show_kill_modal: bool,

    system: System,
    cpu_pct: f32,
    mem_used: u64,
    mem_total: u64,

    listeners: Vec<Listener>,
    all_rows: Vec<RowData>,
    view_rows: Vec<RowData>,

    selected_key: Option<(u32, u16)>,
    viewport_rows: usize,
    table_state: TableState,
}

impl App {
    pub fn new() -> Self {
        let mut system = System::new_all();
        system.refresh_all();

        let mut app = Self {
            mode: AppMode::Navigation,
            filter: String::new(),
            cursor_on: true,
            last_blink: Instant::now(),
            is_admin: perm::is_admin(),
            status: String::new(),
            force_refresh: true,
            show_detail: false,
            show_kill_modal: false,
            cpu_pct: 0.0,
            mem_used: 0,
            mem_total: 0,
            listeners: Vec::new(),
            all_rows: Vec::new(),
            view_rows: Vec::new(),
            selected_key: None,
            viewport_rows: 10,
            table_state: TableState::default(),
            system,
        };

        if !app.is_admin {
            app.status = "权限受限：非管理员模式（部分 PID/用户信息与结束进程可能失败）".to_string();
        }

        app
    }

    pub fn mode(&self) -> AppMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: AppMode) {
        self.mode = mode;
        self.cursor_on = true;
        self.last_blink = Instant::now();
    }

    pub fn show_detail(&self) -> bool {
        self.show_detail
    }

    pub fn open_detail(&mut self) {
        self.show_detail = true;
    }

    pub fn close_detail(&mut self) {
        self.show_detail = false;
    }

    pub fn kill_modal_open(&self) -> bool {
        self.show_kill_modal
    }

    pub fn open_kill_modal(&mut self) {
        self.show_kill_modal = true;
    }

    pub fn close_kill_modal(&mut self) {
        self.show_kill_modal = false;
    }

    pub fn is_admin(&self) -> bool {
        self.is_admin
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    pub fn cursor_on(&self) -> bool {
        self.cursor_on
    }

    pub fn last_blink_elapsed(&self) -> Duration {
        self.last_blink.elapsed()
    }

    pub fn toggle_cursor_blink(&mut self) {
        self.cursor_on = !self.cursor_on;
        self.last_blink = Instant::now();
    }

    pub fn set_status(&mut self, msg: String) {
        self.status = msg;
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub fn cpu_pct(&self) -> f32 {
        self.cpu_pct
    }

    pub fn mem_used(&self) -> u64 {
        self.mem_used
    }

    pub fn mem_total(&self) -> u64 {
        self.mem_total
    }

    pub fn port_count(&self) -> usize {
        self.view_rows.len()
    }

    pub fn refresh_system(&mut self) {
        // 关键逻辑：sysinfo 的 CPU 使用率需要周期性 refresh 才能稳定。
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system.refresh_processes(ProcessesToUpdate::All, true);

        self.cpu_pct = self.system.global_cpu_usage();
        self.mem_used = self.system.used_memory();
        self.mem_total = self.system.total_memory();
    }

    pub fn force_refresh(&mut self) {
        self.force_refresh = true;
    }

    pub fn consume_force_refresh(&mut self) -> bool {
        let v = self.force_refresh;
        self.force_refresh = false;
        v
    }

    pub fn update_listeners(&mut self, listeners: Vec<Listener>) {
        self.selected_key = self.current_selected_key();

        self.listeners = listeners;
        self.all_rows = self
            .listeners
            .iter()
            .map(|l| self.enrich_listener(l))
            .collect();
        self.all_rows
            .sort_by_key(|r| (r.port, r.pid.unwrap_or_default(), r.proto));

        self.apply_filter();
        self.restore_selection();
    }

    pub fn set_viewport_rows(&mut self, rows: usize) {
        self.viewport_rows = rows.max(1);
        self.ensure_visible();
    }

    pub fn view_rows(&self) -> &[RowData] {
        &self.view_rows
    }

    pub fn table_state_mut(&mut self) -> &mut TableState {
        &mut self.table_state
    }

    pub fn selected_pid(&self) -> Option<u32> {
        self.selected_row().and_then(|r| r.pid)
    }

    pub fn selected_row(&self) -> Option<&RowData> {
        self.table_state
            .selected()
            .and_then(|i| self.view_rows.get(i))
    }

    pub fn clear_filter(&mut self) {
        self.filter.clear();
        self.apply_filter();
        self.restore_selection();
    }

    pub fn backspace_filter(&mut self) {
        self.filter.pop();
        self.apply_filter();
        self.restore_selection();
    }

    pub fn push_filter(&mut self, c: char) {
        self.filter.push(c);
        self.apply_filter();
        self.restore_selection();
    }

    pub fn select_first_row(&mut self) {
        if self.view_rows.is_empty() {
            self.table_state.select(None);
            return;
        }
        self.table_state.select(Some(0));
        self.ensure_visible();
    }

    pub fn select_last_row(&mut self) {
        if self.view_rows.is_empty() {
            self.table_state.select(None);
            return;
        }
        self.table_state.select(Some(self.view_rows.len() - 1));
        self.ensure_visible();
    }

    pub fn select_next(&mut self) {
        if self.view_rows.is_empty() {
            self.table_state.select(None);
            return;
        }
        let next = match self.table_state.selected() {
            Some(i) => (i + 1).min(self.view_rows.len() - 1),
            None => 0,
        };
        self.table_state.select(Some(next));
        self.ensure_visible();
    }

    pub fn select_prev(&mut self) {
        if self.view_rows.is_empty() {
            self.table_state.select(None);
            return;
        }
        let prev = match self.table_state.selected() {
            Some(i) => i.saturating_sub(1),
            None => 0,
        };
        self.table_state.select(Some(prev));
        self.ensure_visible();
    }

    pub fn page_down(&mut self) {
        if self.view_rows.is_empty() {
            return;
        }
        let step = self.viewport_rows.saturating_sub(1).max(1);
        let next = match self.table_state.selected() {
            Some(i) => (i + step).min(self.view_rows.len() - 1),
            None => 0,
        };
        self.table_state.select(Some(next));
        self.ensure_visible();
    }

    pub fn page_up(&mut self) {
        if self.view_rows.is_empty() {
            return;
        }
        let step = self.viewport_rows.saturating_sub(1).max(1);
        let prev = match self.table_state.selected() {
            Some(i) => i.saturating_sub(step),
            None => 0,
        };
        self.table_state.select(Some(prev));
        self.ensure_visible();
    }

    fn enrich_listener(&self, l: &Listener) -> RowData {
        let (process_name, mem_bytes, exe, cmd, user) = match l.pid {
            Some(pid) => self.process_snapshot(pid),
            None => ("-".to_string(), 0, "-".to_string(), "-".to_string(), "-".to_string()),
        };

        RowData {
            port: l.port,
            local_addr: l.local_addr.clone().unwrap_or_else(|| "-".to_string()),
            proto: l.proto.as_str(),
            pid: l.pid,
            state: l.state,
            process_name,
            user,
            mem_bytes,
            exe,
            cmd,
        }
    }

    fn process_snapshot(&self, pid: u32) -> (String, u64, String, String, String) {
        let pid = Pid::from_u32(pid);
        let Some(p) = self.system.process(pid) else {
            return ("<exited>".to_string(), 0, "-".to_string(), "-".to_string(), "-".to_string());
        };

        // sysinfo 的不同平台实现存在差异：尽量用“有就展示，没有就占位”的策略。
        let name = p.name().to_string_lossy().to_string();
        let mem = p.memory();
        let exe = p
            .exe()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| "-".to_string());
        let cmd = if p.cmd().is_empty() {
            "-".to_string()
        } else {
            p.cmd()
                .iter()
                .map(|s| s.to_string_lossy().to_string())
                .collect::<Vec<_>>()
                .join(" ")
        };

        let user = p
            .user_id()
            .map(|u| u.to_string())
            .unwrap_or_else(|| "-".to_string());

        (name, mem, exe, cmd, user)
    }

    fn apply_filter(&mut self) {
        self.view_rows = self
            .all_rows
            .iter()
            .cloned()
            .filter(|r| format::fuzzy_match(&self.filter, r.port, &r.process_name))
            .collect();
        if self.view_rows.is_empty() {
            self.table_state.select(None);
        } else if self.table_state.selected().is_none() {
            self.table_state.select(Some(0));
        }
        self.ensure_visible();
    }

    fn current_selected_key(&self) -> Option<(u32, u16)> {
        let row = self.selected_row()?;
        Some((row.pid?, row.port))
    }

    fn restore_selection(&mut self) {
        // 关键逻辑：刷新后优先按 (PID,PORT) 锁定选择；其次按 PID；最后保持原 index（如果仍有效）。
        let Some((pid, port)) = self.selected_key else {
            if self.table_state.selected().is_none() && !self.view_rows.is_empty() {
                self.table_state.select(Some(0));
            }
            self.ensure_visible();
            return;
        };

        if let Some(i) = self
            .view_rows
            .iter()
            .position(|r| r.pid == Some(pid) && r.port == port)
        {
            self.table_state.select(Some(i));
            self.ensure_visible();
            return;
        }

        if let Some(i) = self.view_rows.iter().position(|r| r.pid == Some(pid)) {
            self.table_state.select(Some(i));
            self.ensure_visible();
            return;
        }

        // 找不到就尽量保留当前 index（可能因过滤变化而越界）
        if let Some(i) = self.table_state.selected() {
            if i >= self.view_rows.len() {
                self.table_state.select(self.view_rows.len().checked_sub(1));
            }
        }
        self.ensure_visible();
    }

    fn ensure_visible(&mut self) {
        let Some(selected) = self.table_state.selected() else {
            return;
        };

        // TableState 里维护 offset；让选中行尽量保持在视口内。
        let offset = self.table_state.offset();
        if selected < offset {
            *self.table_state.offset_mut() = selected;
        } else if selected >= offset + self.viewport_rows {
            *self.table_state.offset_mut() = selected.saturating_sub(self.viewport_rows - 1);
        }
    }
}
