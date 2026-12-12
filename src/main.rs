mod backup;
mod config;
mod monitor;
mod ui;

use std::io::IsTerminal;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::Result;
use crossterm::event::{self, Event, KeyEventKind};
use ratatui::DefaultTerminal;

use config::Config;
use monitor::Collector;
use ui::{AppState, dashboard};

fn main() -> Result<()> {
    if !std::io::stdout().is_terminal() {
        eprintln!("bymax-monitor harus dijalankan di terminal interaktif.");
        return Ok(());
    }

    // Argumen pertama (opsional) adalah path config.toml.
    let explicit = std::env::args().nth(1).map(PathBuf::from);
    let (cfg, notice) = config::load(explicit);

    // ratatui::init mengaktifkan raw mode dan alternate screen,
    // serta memasang panic hook yang memulihkan terminal.
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &cfg, notice);

    // Dipanggil selalu, termasuk saat terjadi error.
    ratatui::restore();
    result
}

/// Loop utama: menggambar UI, membaca input, dan mengambil snapshot sesuai interval.
fn run(terminal: &mut DefaultTerminal, cfg: &Config, notice: Option<String>) -> Result<()> {
    let tick = Duration::from_secs(cfg.general.refresh_interval);
    let mut collector = Collector::new(cfg);
    let mut app = AppState::new(notice);
    let mut snapshot = collector.collect(true);
    let mut last_tick = Instant::now();

    loop {
        terminal.draw(|frame| dashboard::render(frame, &snapshot, &app, cfg))?;

        // Tunggu input hingga tick berikutnya, sehingga CPU tidak terbuang untuk polling.
        let timeout = tick.saturating_sub(last_tick.elapsed());
        if event::poll(timeout)? {
            if let Event::Key(key) = event::read()? {
                // Hanya proses saat tombol ditekan, bukan saat dilepas.
                if key.kind == KeyEventKind::Press {
                    app.handle_key(key, snapshot.processes.len());
                }
            }
        }

        if app.should_quit {
            break;
        }

        if app.refresh_requested || last_tick.elapsed() >= tick {
            let forced = app.refresh_requested;
            snapshot = collector.collect(forced);
            app.refresh_requested = false;
            last_tick = Instant::now();
        }
    }

    Ok(())
}