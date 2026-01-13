use crate::{app::App, format};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols::border,
    text::{Line, Span},
    widgets::{Block, Clear, Paragraph, Row, Table, Wrap},
    Frame,
};

pub fn draw(frame: &mut Frame, app: &mut App) {
    let root = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1), Constraint::Length(2)])
        .split(root);

    draw_header(frame, app, chunks[0]);
    draw_main(frame, app, chunks[1]);
    draw_footer(frame, app, chunks[2]);

    if app.kill_modal_open() {
        draw_kill_modal(frame, app, root);
    }
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let header_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    let left = Line::from(vec![
        Span::styled(env!("CARGO_PKG_NAME"), Style::new().add_modifier(Modifier::BOLD)),
        Span::raw(" "),
        Span::styled(env!("CARGO_PKG_VERSION"), Style::new().fg(Color::Gray)),
    ]);

    let mut right_spans = vec![
        Span::styled(format!("CPU {:>3.0}%", app.cpu_pct()), Style::new().fg(Color::Cyan)),
        Span::raw("  "),
        Span::styled(
            format!("MEM {}/{}", format::human_bytes(app.mem_used()), format::human_bytes(app.mem_total())),
            Style::new().fg(Color::Cyan),
        ),
        Span::raw("  "),
        Span::styled(format!("PORTS {}", app.port_count()), Style::new().fg(Color::Cyan)),
    ];

    if !app.is_admin() {
        right_spans.push(Span::raw("  "));
        right_spans.push(Span::styled("⚠ 权限受限", Style::new().fg(Color::Red)));
    }

    frame.render_widget(Paragraph::new(left), header_chunks[0]);
    frame.render_widget(
        Paragraph::new(Line::from(right_spans)).alignment(Alignment::Right),
        header_chunks[1],
    );
}

fn draw_main(frame: &mut Frame, app: &mut App, area: Rect) {
    let (table_area, detail_area) = if app.show_detail() {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
            .split(area);
        (chunks[0], Some(chunks[1]))
    } else {
        (area, None)
    };

    draw_table(frame, app, table_area);
    if let Some(detail_area) = detail_area {
        draw_detail(frame, app, detail_area);
    }
}

#[derive(Clone, Copy)]
struct Columns {
    show_proto: bool,
    show_user: bool,
    show_mem: bool,
}

fn compute_columns(width: u16) -> Columns {
    if width < 80 {
        Columns {
            show_proto: false,
            show_user: false,
            show_mem: false,
        }
    } else if width > 100 {
        Columns {
            show_proto: true,
            show_user: true,
            show_mem: true,
        }
    } else {
        Columns {
            show_proto: true,
            show_user: false,
            show_mem: true,
        }
    }
}

fn draw_table(frame: &mut Frame, app: &mut App, area: Rect) {
    let cols = compute_columns(area.width);
    let highlight_symbol = "➔ ";

    // 尽量按真实可用宽度做文本截断（表格不会自动显示省略号）。
    let inner_width = area.width.saturating_sub(2); // block borders
    let col_count = 4u16
        + if cols.show_proto { 1 } else { 0 }
        + if cols.show_user { 1 } else { 0 }
        + if cols.show_mem { 1 } else { 0 };
    let spacing = col_count.saturating_sub(1); // column_spacing=1
    let highlight_width = format::display_width(highlight_symbol) as u16;
    let fixed_without_process = 6u16 // PORT
        + if cols.show_proto { 6 } else { 0 }
        + 8u16 // PID
        + if cols.show_user { 12 } else { 0 }
        + if cols.show_mem { 8 } else { 0 }
        + 8u16; // STATE
    let process_col_width = inner_width
        .saturating_sub(highlight_width)
        .saturating_sub(spacing)
        .saturating_sub(fixed_without_process)
        .max(1) as usize;

    // 估算可视行数：扣掉 Block 边框与表头。
    let viewport_rows = area
        .height
        .saturating_sub(2) // block borders
        .saturating_sub(1) // header row
        .max(1) as usize;
    app.set_viewport_rows(viewport_rows);

    let mut headers = vec![
        Span::styled("PORT", Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD)),
        Span::styled("PID", Style::new().add_modifier(Modifier::BOLD)),
        Span::styled("PROCESS", Style::new().add_modifier(Modifier::BOLD)),
        Span::styled("STATE", Style::new().add_modifier(Modifier::BOLD)),
    ];
    if cols.show_proto {
        headers.insert(1, Span::styled("PROTO", Style::new().add_modifier(Modifier::BOLD)));
    }
    if cols.show_user {
        headers.insert(headers.len() - 1, Span::styled("USER", Style::new().add_modifier(Modifier::BOLD)));
    }
    if cols.show_mem {
        headers.insert(headers.len() - 1, Span::styled("MEM", Style::new().add_modifier(Modifier::BOLD)));
    }

    let header = Row::new(headers)
        .style(Style::new().fg(Color::White))
        .bottom_margin(0);

    let rows: Vec<Row> = app
        .view_rows()
        .iter()
        .map(|r| {
            let mut cells: Vec<ratatui::widgets::Cell> = Vec::new();
            cells.push(ratatui::widgets::Cell::from(Span::styled(
                r.port.to_string(),
                Style::new().fg(Color::Yellow),
            )));
            if cols.show_proto {
                cells.push(ratatui::widgets::Cell::from(r.proto));
            }
            cells.push(ratatui::widgets::Cell::from(
                r.pid.map(|p| p.to_string()).unwrap_or_else(|| "-".to_string()),
            ));
            cells.push(ratatui::widgets::Cell::from(format::truncate_with_ellipsis(
                &r.process_name,
                process_col_width,
            )));
            if cols.show_user {
                cells.push(ratatui::widgets::Cell::from(r.user.clone()));
            }
            if cols.show_mem {
                cells.push(ratatui::widgets::Cell::from(format::human_bytes(r.mem_bytes)));
            }
            let state_style = if r.state == "LISTEN" {
                Style::new().fg(Color::Green)
            } else {
                Style::new().fg(Color::Gray)
            };
            cells.push(ratatui::widgets::Cell::from(Span::styled(r.state, state_style)));

            Row::new(cells)
        })
        .collect();

    // 列宽：优先保证 PORT/STATE/PID 固定，其余自适应。
    let mut widths: Vec<Constraint> = vec![Constraint::Length(6)];
    if cols.show_proto {
        widths.push(Constraint::Length(6));
    }
    widths.push(Constraint::Length(8)); // PID
    widths.push(Constraint::Min(10)); // PROCESS
    if cols.show_user {
        widths.push(Constraint::Length(12));
    }
    if cols.show_mem {
        widths.push(Constraint::Length(8));
    }
    widths.push(Constraint::Length(8)); // STATE

    let table = Table::new(rows, widths)
        .header(header)
        .block(
            Block::bordered()
                .border_set(border::ROUNDED)
                .title("TCP LISTEN"),
        )
        .column_spacing(1)
        .row_highlight_style(Style::new().add_modifier(Modifier::REVERSED))
        .highlight_symbol(highlight_symbol);

    frame.render_stateful_widget(table, area, app.table_state_mut());
}

fn draw_detail(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::bordered().border_set(border::ROUNDED).title("DETAIL");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let detail = match app.selected_row() {
        Some(r) => vec![
            Line::from(vec![Span::styled("PID: ", Style::new().fg(Color::Gray)), Span::raw(r.pid.map(|p| p.to_string()).unwrap_or_else(|| "-".to_string()))]),
            Line::from(vec![Span::styled("ADDR: ", Style::new().fg(Color::Gray)), Span::raw(r.local_addr.clone())]),
            Line::from(vec![Span::styled("PORT: ", Style::new().fg(Color::Gray)), Span::raw(r.port.to_string())]),
            Line::from(vec![Span::styled("PROTO: ", Style::new().fg(Color::Gray)), Span::raw(r.proto)]),
            Line::from(vec![Span::styled("STATE: ", Style::new().fg(Color::Gray)), Span::styled(r.state, Style::new().fg(Color::Green))]),
            Line::from(vec![Span::styled("PROC: ", Style::new().fg(Color::Gray)), Span::raw(r.process_name.clone())]),
            Line::from(vec![Span::styled("USER: ", Style::new().fg(Color::Gray)), Span::raw(r.user.clone())]),
            Line::from(vec![Span::styled("MEM: ", Style::new().fg(Color::Gray)), Span::raw(format::human_bytes(r.mem_bytes))]),
            Line::from(vec![Span::styled("EXE: ", Style::new().fg(Color::Gray)), Span::raw(r.exe.clone())]),
            Line::from(vec![Span::styled("CMD: ", Style::new().fg(Color::Gray)), Span::raw(r.cmd.clone())]),
        ],
        None => vec![Line::from(Span::styled("未选中任何行", Style::new().fg(Color::Gray)))],
    };

    frame.render_widget(
        Paragraph::new(detail).wrap(Wrap { trim: true }),
        inner,
    );
}

fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Length(1)])
        .split(area);

    let mode = match app.mode() {
        crate::app::AppMode::Edit => {
            Span::styled("FILTER", Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD))
        }
        crate::app::AppMode::Navigation => {
            Span::styled("LIST", Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD))
        }
    };

    let cursor = if app.mode() == crate::app::AppMode::Edit && app.cursor_on() {
        "█"
    } else {
        ""
    };

    let line1 = Line::from(vec![
        Span::raw("["),
        mode,
        Span::raw("] "),
        Span::styled("Filter: ", Style::new().fg(Color::Gray)),
        Span::raw(format!("{}{}", app.filter(), cursor)),
        Span::raw("  "),
        Span::styled(app.status(), Style::new().fg(Color::White)),
    ]);

    let help = match app.mode() {
        crate::app::AppMode::Edit => {
            "Enter=确认返回  Esc=清空并退出  Backspace=删除  ↑/↓=移动  Q/Ctrl+C=退出"
        }
        crate::app::AppMode::Navigation => {
            "↑/↓=移动  PgUp/PgDn=翻页  Home/End=首尾  →=详情  ←=列表  :=筛选  k=Kill  r=刷新  Q/Ctrl+C=退出"
        }
    };

    frame.render_widget(Paragraph::new(line1), chunks[0]);
    frame.render_widget(Paragraph::new(help).style(Style::new().fg(Color::Gray)), chunks[1]);
}

fn draw_kill_modal(frame: &mut Frame, app: &App, area: Rect) {
    let overlay = Block::default().style(Style::new().bg(Color::Black));
    frame.render_widget(overlay, area);

    let w = 52u16.min(area.width.saturating_sub(2));
    let h = 7u16.min(area.height.saturating_sub(2));
    let x = area.x + (area.width.saturating_sub(w)) / 2;
    let y = area.y + (area.height.saturating_sub(h)) / 2;
    let modal = Rect { x, y, width: w, height: h };

    frame.render_widget(Clear, modal);
    let block = Block::bordered()
        .border_set(border::ROUNDED)
        .title(Span::styled("确认结束进程", Style::new().fg(Color::Red).add_modifier(Modifier::BOLD)));
    let inner = block.inner(modal);
    frame.render_widget(block, modal);

    let mut lines = match app
        .selected_row()
        .and_then(|r| r.pid.map(|p| (p, r.process_name.clone(), r.port)))
    {
        Some((pid, name, port)) => {
            let name = format::truncate_with_ellipsis(&name, inner.width as usize);
            vec![Line::from(format!("PID={pid}  :{port}")), Line::from(name)]
        }
        None => vec![Line::from("当前行没有 PID")],
    };

    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled("Y", Style::new().fg(Color::Green).add_modifier(Modifier::BOLD)),
        Span::raw("=Normal  "),
        Span::styled("F", Style::new().fg(Color::Red).add_modifier(Modifier::BOLD)),
        Span::raw("=Force  "),
        Span::styled("Esc", Style::new().fg(Color::Gray).add_modifier(Modifier::BOLD)),
        Span::raw("=Cancel"),
    ]));

    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center), inner);
}
