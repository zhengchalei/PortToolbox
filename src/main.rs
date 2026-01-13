mod app;
mod collector;
mod format;
mod kill;
mod perm;
mod ui;

use anyhow::Context;
use app::{App, AppMode};
use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::{io, time::Duration};

fn main() -> anyhow::Result<()> {
    let cli = parse_args();
    if cli.snapshot {
        return run_snapshot();
    }

    // 关键逻辑：TUI 必须在异常退出时还原终端，否则会导致用户的终端处于 Raw 模式不可用。
    let mut terminal = setup_terminal().context("初始化终端失败")?;
    let result = run(&mut terminal, cli.run_seconds.map(Duration::from_secs));
    restore_terminal(&mut terminal).ok();
    result
}

#[derive(Default)]
struct CliArgs {
    snapshot: bool,
    run_seconds: Option<u64>,
}

fn parse_args() -> CliArgs {
    // 关键逻辑：保持零依赖解析；仅用于 --snapshot / --run-seconds=<n>。
    let mut out = CliArgs::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        if arg == "--snapshot" {
            out.snapshot = true;
            continue;
        }
        if arg == "--run-seconds" {
            if let Some(v) = it.next() {
                out.run_seconds = v.parse().ok();
            }
            continue;
        }
        if let Some(v) = arg.strip_prefix("--run-seconds=") {
            out.run_seconds = v.parse().ok();
        }
    }
    out
}

fn run_snapshot() -> anyhow::Result<()> {
    // 关键逻辑：用于非交互验证/调试：采集一次端口数据并打印（不会进入 TUI）。  
    let mut collector = collector::default_collector();
    let mut app = App::new();
    app.refresh_system();

    let listeners = collector.collect()?;
    app.update_listeners(listeners);

    println!("PORT\tPIDS\tPID\tPROCESS\tPROTO\tSTATE");
    for g in app.view_groups() {
        let rows = app.group_rows(g);

        let mut has_tcp4 = false;
        let mut has_tcp6 = false;
        for r in rows {
            match r.proto {
                "TCP4" => has_tcp4 = true,
                "TCP6" => has_tcp6 = true,
                _ => {}
            }
        }
        let proto = match (has_tcp4, has_tcp6) {
            (true, true) => "TCP4/6".to_string(),
            (true, false) => "TCP4".to_string(),
            (false, true) => "TCP6".to_string(),
            (false, false) => "-".to_string(),
        };

        let mut pids: Vec<u32> = rows.iter().filter_map(|r| r.pid).collect();
        pids.sort_unstable();
        pids.dedup();

        let pid = if pids.len() == 1 {
            pids[0].to_string()
        } else {
            "-".to_string()
        };

        let process = match pids.len() {
            0 => "-".to_string(),
            1 => {
                let pid = pids[0];
                rows.iter()
                    .find(|r| r.pid == Some(pid))
                    .map(|r| r.process_name.clone())
                    .unwrap_or_else(|| "-".to_string())
            }
            n => format!("{} +{}", rows[0].process_name, n - 1),
        };

        println!(
            "{}\t{}\t{}\t{}\t{}\tLISTEN",
            g.port,
            pids.len(),
            pid,
            process,
            proto
        );
    }
    Ok(())
}

fn setup_terminal() -> anyhow::Result<ratatui::Terminal<ratatui::backend::CrosstermBackend<io::Stdout>>> {
    enable_raw_mode().context("enable_raw_mode 失败")?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen).context("进入备用屏幕失败")?;
    let backend = ratatui::backend::CrosstermBackend::new(stdout);
    let terminal = ratatui::Terminal::new(backend).context("创建 Terminal 失败")?;
    Ok(terminal)
}

fn restore_terminal(
    terminal: &mut ratatui::Terminal<ratatui::backend::CrosstermBackend<io::Stdout>>,
) -> anyhow::Result<()> {
    disable_raw_mode().ok();
    execute!(terminal.backend_mut(), LeaveAlternateScreen).ok();
    terminal.show_cursor().ok();
    Ok(())
}

fn run(
    terminal: &mut ratatui::Terminal<ratatui::backend::CrosstermBackend<io::Stdout>>,
    exit_after: Option<Duration>,
) -> anyhow::Result<()> {
    let mut collector = collector::default_collector();
    let mut app = App::new();
    let mut last_tick = std::time::Instant::now();
    let started = std::time::Instant::now();
    let tick_rate = Duration::from_secs(1);
    let blink_rate = Duration::from_millis(500);

    loop {
        if let Some(d) = exit_after {
            if started.elapsed() >= d {
                break;
            }
        }

        app.refresh_system();

        // 每秒刷新一次监听端口；也允许按 R 强制刷新。
        if app.consume_force_refresh() || last_tick.elapsed() >= tick_rate {
            last_tick = std::time::Instant::now();
            let listeners = collector.collect().unwrap_or_else(|err| {
                app.set_status(format!("采集失败: {err:#}"));
                Vec::new()
            });
            app.update_listeners(listeners);
        }

        // 光标闪烁：只在编辑模式显示。
        if app.mode() == AppMode::Edit && app.last_blink_elapsed() >= blink_rate {
            app.toggle_cursor_blink();
        }

        terminal.draw(|frame| ui::draw(frame, &mut app))?;

        // 事件处理：以 tick 为超时上限，保证 UI 不会阻塞刷新。
        let timeout = tick_rate
            .checked_sub(last_tick.elapsed())
            .unwrap_or_else(|| Duration::from_millis(0));

        if event::poll(timeout).context("事件轮询失败")? {
            if let Event::Key(key) = event::read().context("读取事件失败")? {
                if handle_key(&mut app, key)? {
                    break;
                }
            }
        }
    }

    Ok(())
}

fn handle_key(app: &mut App, key: KeyEvent) -> anyhow::Result<bool> {
    // 关键逻辑：Windows/部分终端会同时上报 Press/Release；如果不滤掉 Release，
    // 会导致按一次键被当作两次输入（例如输入 `d` 变成 `dd`）。
    if matches!(key.kind, KeyEventKind::Release) {
        return Ok(false);
    }

    // 通用：安全退出
    if key.code == KeyCode::Char('q')
        || key.code == KeyCode::Char('Q')
        || (key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL))
    {
        return Ok(true);
    }

    // Modal 优先级最高：只有确认框在响应按键。
    if app.kill_modal_open() {
        return Ok(handle_kill_modal(app, key)?);
    }

    match app.mode() {
        AppMode::Edit => handle_key_edit(app, key),
        AppMode::Navigation => handle_key_nav(app, key),
    }
}

fn handle_kill_modal(app: &mut App, key: KeyEvent) -> anyhow::Result<bool> {
    match key.code {
        KeyCode::Esc => {
            app.close_kill_modal();
        }
        KeyCode::Char('y') | KeyCode::Char('Y') => {
            app.close_kill_modal();
            if let Some(pid) = app.selected_pid() {
                kill::kill_process(pid, kill::KillMode::Normal)
                    .map(|_| app.set_status(format!("已发送 Normal 结束信号: PID={pid}")))
                    .unwrap_or_else(|e| app.set_status(format!("结束失败: {e:#}")));
                app.force_refresh();
            } else {
                app.set_status("当前端口没有 PID，无法结束进程".to_string());
            }
        }
        KeyCode::Char('f') | KeyCode::Char('F') => {
            app.close_kill_modal();
            if let Some(pid) = app.selected_pid() {
                kill::kill_process(pid, kill::KillMode::Force)
                    .map(|_| app.set_status(format!("已发送 Force 结束信号: PID={pid}")))
                    .unwrap_or_else(|e| app.set_status(format!("强制结束失败: {e:#}")));
                app.force_refresh();
            } else {
                app.set_status("当前端口没有 PID，无法强制结束进程".to_string());
            }
        }
        _ => {}
    }
    Ok(false)
}

fn handle_key_edit(app: &mut App, key: KeyEvent) -> anyhow::Result<bool> {
    match key.code {
        KeyCode::Esc => {
            app.clear_filter();
            app.set_mode(AppMode::Navigation);
        }
        KeyCode::Backspace => app.backspace_filter(),
        KeyCode::Enter | KeyCode::Tab => app.set_mode(AppMode::Navigation),
        KeyCode::BackTab => {}
        KeyCode::Char('/') => {}
        KeyCode::Up => app.select_prev(),
        KeyCode::Down => app.select_next(),
        KeyCode::PageDown => app.page_down(),
        KeyCode::PageUp => app.page_up(),
        KeyCode::Home => app.select_first_row(),
        KeyCode::End => app.select_last_row(),
        KeyCode::Char(c) => {
            // 关键逻辑：编辑模式下，输入直接写入过滤器（实时增量过滤）。
            if !key.modifiers.contains(KeyModifiers::CONTROL) && !key.modifiers.contains(KeyModifiers::ALT) {
                app.push_filter(c);
            }
        }
        _ => {}
    }
    Ok(false)
}

fn handle_key_nav(app: &mut App, key: KeyEvent) -> anyhow::Result<bool> {
    match key.code {
        KeyCode::Char(':') | KeyCode::Char('/') | KeyCode::BackTab => app.set_mode(AppMode::Edit),
        KeyCode::Char('r') | KeyCode::Char('R') => app.force_refresh(),
        KeyCode::Right | KeyCode::Char('d') | KeyCode::Char('D') => app.open_detail(),
        KeyCode::Left => app.close_detail(),
        KeyCode::Esc => {
            if !app.filter().is_empty() {
                app.clear_filter();
            }
        }
        KeyCode::Char('k') | KeyCode::Char('K') => {
            if app.selected_pid().is_some() {
                app.open_kill_modal();
            } else {
                let msg = match app.selected_group_rows() {
                    None => "未选中任何端口".to_string(),
                    Some(rows) if rows.is_empty() => "未选中任何端口".to_string(),
                    Some(rows) => {
                        let mut pids: Vec<u32> = rows.iter().filter_map(|r| r.pid).collect();
                        pids.sort_unstable();
                        pids.dedup();
                        match pids.len() {
                            0 => "当前端口没有 PID，无法结束进程".to_string(),
                            1 => "当前端口包含未知 PID，无法安全结束进程".to_string(),
                            n => format!("该端口对应多个 PID（{n}），请在详情中确认后再结束"),
                        }
                    }
                };
                app.set_status(msg);
            }
        }
        KeyCode::Down => app.select_next(),
        KeyCode::Up => app.select_prev(),
        KeyCode::Home | KeyCode::Char('g') => app.select_first_row(),
        KeyCode::End | KeyCode::Char('G') => app.select_last_row(),
        KeyCode::PageDown => app.page_down(),
        KeyCode::PageUp => app.page_up(),
        KeyCode::Tab => {}
        _ => {}
    }
    Ok(false)
}
