//! Rendering dashboard TUI. Hanya membaca data dari `Snapshot` dan `AppState`.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Gauge, Paragraph, Row, Table, TableState},
};

use super::{AppState, Focus, Level, bar, color, fmt_age, fmt_bytes, fmt_rate, level};
use crate::backup::{BackupReport, BackupStatus};
use crate::config::{Config, SortBy};
use crate::monitor::Snapshot;
use crate::monitor::cpu::CpuInfo;
use crate::monitor::disk::DiskInfo;
use crate::monitor::network::NetworkInfo;

const MIN_WIDTH: u16 = 72;
const MIN_HEIGHT: u16 = 28;

pub fn render(frame: &mut Frame, snap: &Snapshot, app: &AppState, cfg: &Config) {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        render_too_small(frame, area);
        return;
    }

    let [header, top, middle, processes, backup, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(7),
        Constraint::Length(6),
        Constraint::Min(6),
        Constraint::Length(5),
        Constraint::Length(1),
    ])
    .areas(area);

    render_header(frame, header, snap);

    let [cpu_area, mem_area] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(top);
    render_cpu(frame, cpu_area, &snap.cpu);
    render_memory(frame, mem_area, snap);

    let [disk_area, net_area] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(middle);
    render_disk(frame, disk_area, &snap.disks);
    render_network(frame, net_area, &snap.network);

    render_processes(frame, processes, snap, app, cfg);
    render_backup(frame, backup, &snap.backup, app.focus == Focus::Backup);
    render_footer(frame, footer, app);
}

fn render_too_small(frame: &mut Frame, area: Rect) {
    let msg = format!(
        "Perbesar terminal (minimal {MIN_WIDTH}x{MIN_HEIGHT}). Ukuran sekarang {}x{}",
        area.width, area.height
    );
    frame.render_widget(
        Paragraph::new(msg).style(Style::new().fg(Color::Yellow)),
        area,
    );
}

fn render_header(frame: &mut Frame, area: Rect, snap: &Snapshot) {
    let overall = overall_level(snap);
    let line = Line::from(vec![
        Span::styled(
            " BYMAX MONITOR ",
            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ),
        Span::raw("   SERVER STATUS: "),
        Span::styled(
            overall.label(),
            Style::new().fg(color(overall)).add_modifier(Modifier::BOLD),
        ),
        Span::raw(format!(
            "   {}",
            snap.taken_at.format("%d %b %Y %H:%M:%S")
        )),
    ]);
    frame.render_widget(Paragraph::new(line).block(Block::bordered()), area);
}

fn overall_level(snap: &Snapshot) -> Level {
    let disk = snap
        .disks
        .first()
        .map_or(Level::Normal, |d| level(d.percent()));
    level(snap.cpu.usage as f64)
        .max(level(snap.memory.ram_percent()))
        .max(disk)
}

fn render_cpu(frame: &mut Frame, area: Rect, cpu: &CpuInfo) {
    let lvl = level(cpu.usage as f64);
    let block = panel(" CPU USAGE ", color(lvl));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let [gauge_area, detail_area] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(inner);
    frame.render_widget(
        gauge(cpu.usage as f64, format!("CPU {:.1}%", cpu.usage), lvl),
        gauge_area,
    );

    let load = match cpu.load {
        Some((a, b, c)) => format!("{a:.2} / {b:.2} / {c:.2}"),
        None => "N/A".to_string(),
    };
    let mut lines = vec![Line::from(format!(
        "Core: {}   Load 1/5/15m: {load}",
        cpu.cores.len()
    ))];
    lines.extend(cpu.cores.iter().enumerate().map(|(i, usage)| {
        let u = *usage as f64;
        Line::from(format!("CORE {:<2} {} {:>5.1}%", i + 1, bar(u, 16), u))
            .style(Style::new().fg(color(level(u))))
    }));
    frame.render_widget(Paragraph::new(lines), detail_area);
}

fn render_memory(frame: &mut Frame, area: Rect, snap: &Snapshot) {
    let m = &snap.memory;
    let ram_pct = m.ram_percent();
    let ram_lvl = level(ram_pct);
    let block = panel(" MEMORY USAGE ", color(ram_lvl));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = Layout::vertical([Constraint::Length(1); 5]).split(inner);

    frame.render_widget(
        Paragraph::new(format!(
            "RAM   {} / {}",
            fmt_bytes(m.used),
            fmt_bytes(m.total)
        )),
        rows[0],
    );
    frame.render_widget(gauge(ram_pct, format!("{ram_pct:.1}%"), ram_lvl), rows[1]);
    frame.render_widget(
        Paragraph::new(format!(
            "Available {}   Free {}",
            fmt_bytes(m.available),
            fmt_bytes(m.free)
        )),
        rows[2],
    );

    if m.swap_total == 0 {
        frame.render_widget(Paragraph::new("SWAP  N/A (tidak ada swap)"), rows[3]);
        frame.render_widget(gauge(0.0, "N/A".to_string(), Level::Normal), rows[4]);
    } else {
        let swap_pct = m.swap_percent();
        frame.render_widget(
            Paragraph::new(format!(
                "SWAP  {} / {}   Free {}",
                fmt_bytes(m.swap_used),
                fmt_bytes(m.swap_total),
                fmt_bytes(m.swap_free)
            )),
            rows[3],
        );
        frame.render_widget(
            gauge(swap_pct, format!("{swap_pct:.1}%"), level(swap_pct)),
            rows[4],
        );
    }
}

fn render_disk(frame: &mut Frame, area: Rect, disks: &[DiskInfo]) {
    let Some(d) = disks.first() else {
        let block = panel(" DISK USAGE ", Color::Gray);
        let inner = block.inner(area);
        frame.render_widget(block, area);
        frame.render_widget(
            Paragraph::new("Disk tidak terbaca. Cek [disk] mount_point di config.toml"),
            inner,
        );
        return;
    };

    let pct = d.percent();
    let lvl = level(pct);
    let block = panel(format!(" DISK USAGE  {} ", d.mount_point), color(lvl));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = Layout::vertical([Constraint::Length(1); 4]).split(inner);
    frame.render_widget(Paragraph::new(format!("Filesystem: {}", d.filesystem)), rows[0]);
    frame.render_widget(gauge(pct, format!("{pct:.1}%"), lvl), rows[1]);
    frame.render_widget(
        Paragraph::new(format!(
            "{} / {} terpakai",
            fmt_bytes(d.used),
            fmt_bytes(d.total)
        )),
        rows[2],
    );
    frame.render_widget(
        Paragraph::new(format!(
            "Tersedia {}   Mount lain: {}",
            fmt_bytes(d.available),
            disks.len() - 1
        )),
        rows[3],
    );
}

fn render_network(frame: &mut Frame, area: Rect, net: &NetworkInfo) {
    let block = panel(" NETWORK ", Color::Gray);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if !net.available {
        frame.render_widget(
            Paragraph::new(format!(
                "Interface '{}' tidak ditemukan. Cek config.toml",
                net.interface
            ))
            .style(Style::new().fg(Color::Yellow)),
            inner,
        );
        return;
    }

    let rows = Layout::vertical([Constraint::Length(1); 4]).split(inner);
    frame.render_widget(
        Paragraph::new(format!("Interface: {}", net.interface)),
        rows[0],
    );
    frame.render_widget(
        Paragraph::new(format!("RX  (diterima) {}", fmt_rate(net.rx_bps))),
        rows[1],
    );
    frame.render_widget(
        Paragraph::new(format!("TX  (dikirim)  {}", fmt_rate(net.tx_bps))),
        rows[2],
    );
    frame.render_widget(
        Paragraph::new(format!(
            "Total RX {}   TX {}",
            fmt_bytes(net.rx_total),
            fmt_bytes(net.tx_total)
        )),
        rows[3],
    );
}

fn render_processes(frame: &mut Frame, area: Rect, snap: &Snapshot, app: &AppState, cfg: &Config) {
    let sort = match cfg.process.sort_by {
        SortBy::Cpu => "CPU",
        SortBy::Memory => "MEMORY",
    };
    let title = format!(" PROCESSES  (urut: {sort}, maks {}) ", cfg.process.max_rows);
    let block = panel(title, focus_color(app.focus == Focus::Processes));

    let header = Row::new(["PID", "NAME", "CPU", "MEMORY", "STATUS"])
        .style(Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD));

    let rows = snap.processes.iter().map(|p| {
        Row::new(vec![
            p.pid.to_string(),
            p.name.clone(),
            format!("{:.1}%", p.cpu),
            fmt_bytes(p.memory),
            p.status.clone(),
        ])
    });

    let widths = [
        Constraint::Length(8),
        Constraint::Min(14),
        Constraint::Length(8),
        Constraint::Length(10),
        Constraint::Length(12),
    ];

    let table = Table::new(rows, widths)
        .header(header)
        .block(block)
        .row_highlight_style(Style::new().add_modifier(Modifier::REVERSED))
        .highlight_symbol("> ");

    let mut state = TableState::default();
    if !snap.processes.is_empty() {
        state.select(Some(app.selected.min(snap.processes.len() - 1)));
    }
    frame.render_stateful_widget(table, area, &mut state);
}

fn render_backup(frame: &mut Frame, area: Rect, report: &BackupReport, focused: bool) {
    let st_color = match report.status {
        BackupStatus::Success => Color::Green,
        BackupStatus::Warning => Color::Yellow,
        BackupStatus::Failed | BackupStatus::NotFound => Color::Red,
        BackupStatus::Unknown => Color::Gray,
    };

    let block = panel(" BACKUP STATUS ", focus_color(focused));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let rows = Layout::vertical([Constraint::Length(1); 3]).split(inner);

    let name = report.latest_name.as_deref().unwrap_or("-");
    let size = report.latest_size.map_or_else(|| "-".to_string(), fmt_bytes);
    frame.render_widget(
        Paragraph::new(format!(
            "Latest: {name} ({size})   Dir: {}",
            report.directory
        )),
        rows[0],
    );

    let age = report.age.map_or_else(|| "-".to_string(), fmt_age);
    let last = report
        .last_backup
        .map_or_else(|| "-".to_string(), |t| t.format("%d %b %Y %H:%M").to_string());
    frame.render_widget(
        Line::from(vec![
            Span::raw("Status: "),
            Span::styled(
                report.status.label(),
                Style::new().fg(st_color).add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!(
                "   Last: {last}   Umur: {age}   Files: {}",
                report.count
            )),
        ]),
        rows[1],
    );

    frame.render_widget(
        Paragraph::new(report.message.clone()).style(Style::new().fg(st_color)),
        rows[2],
    );
}

fn render_footer(frame: &mut Frame, area: Rect, app: &AppState) {
    let keys = [
        ("Q", "Quit"),
        ("R", "Refresh"),
        ("P", "Processes"),
        ("B", "Backup"),
        ("Tab", "Pindah"),
        ("↑↓", "Pilih"),
    ];

    let mut spans = Vec::new();
    for (key, desc) in keys {
        spans.push(Span::styled(
            format!(" {key} "),
            Style::new().fg(Color::Black).bg(Color::Cyan),
        ));
        spans.push(Span::raw(format!(" {desc}  ")));
    }
    if let Some(notice) = &app.notice {
        spans.push(Span::styled(
            format!(" {notice}"),
            Style::new().fg(Color::Yellow),
        ));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn panel(title: impl Into<Line<'static>>, border: Color) -> Block<'static> {
    Block::bordered()
        .title(title)
        .border_style(Style::new().fg(border))
}

fn focus_color(focused: bool) -> Color {
    if focused { Color::Cyan } else { Color::Gray }
}

fn gauge(percent: f64, label: String, lvl: Level) -> Gauge<'static> {
    Gauge::default()
        .gauge_style(Style::new().fg(color(lvl)))
        .ratio((percent / 100.0).clamp(0.0, 1.0))
        .label(label)
}