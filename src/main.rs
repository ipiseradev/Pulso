mod checker;
mod config;
mod stats;
mod ui;

use anyhow::{Result, bail};
use clap::{Args, Parser, Subcommand};
use config::Config;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::widgets::TableState;
use stats::{Sample, Stats, fmt_ms};
use std::{path::PathBuf, time::{Duration, Instant}};
use tokio::{sync::mpsc, time::MissedTickBehavior};

#[derive(Parser)]
#[command(name = "pulso", version, about = "Monitor de APIs en tu terminal: uptime, latencia y errores.")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Dashboard en vivo en la terminal
    Watch(Target),
    /// Chequeo único, ideal para CI: sale con código 1 si algo falla
    Check {
        #[command(flatten)]
        target: Target,
        /// También falla si la latencia supera este valor (en ms)
        #[arg(long)]
        max_latency: Option<u64>,
    },
    /// Crea un archivo pulso.toml de ejemplo
    Init {
        #[arg(short, long, default_value = "pulso.toml")]
        output: PathBuf,
        /// Pisar el archivo si ya existe
        #[arg(long)]
        force: bool,
    },
    /// Sobre pulso y cómo apoyar el proyecto
    About,
}

#[derive(Args)]
struct Target {
    /// URLs a monitorear (ej: api.miapp.com/health)
    urls: Vec<String>,
    /// Archivo de configuración (por defecto usa ./pulso.toml si existe)
    #[arg(short, long)]
    config: Option<PathBuf>,
    /// Segundos entre chequeos (pisa lo del archivo)
    #[arg(short, long)]
    interval: Option<u64>,
    /// Segundos de timeout (pisa lo del archivo)
    #[arg(short, long)]
    timeout: Option<u64>,
}

impl Target {
    fn load(&self) -> Result<Config> {
        let mut cfg = if !self.urls.is_empty() {
            Config::from_urls(&self.urls, self.interval.unwrap_or(5), self.timeout.unwrap_or(10))?
        } else {
            let path = match &self.config {
                Some(p) => p.clone(),
                None => {
                    let d = PathBuf::from("pulso.toml");
                    if !d.exists() {
                        bail!("pasame una URL (pulso watch api.miapp.com) o creá un pulso.toml con `pulso init`");
                    }
                    d
                }
            };
            Config::from_file(&path)?
        };
        if let Some(i) = self.interval {
            if i == 0 {
                bail!("--interval tiene que ser mayor a 0");
            }
            cfg.interval_secs = i;
        }
        if let Some(t) = self.timeout {
            if t == 0 {
                bail!("--timeout tiene que ser mayor a 0");
            }
            cfg.timeout_secs = t;
        }
        Ok(cfg)
    }
}

#[tokio::main]
async fn main() {
    let code = match run().await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e:#}");
            2
        }
    };
    std::process::exit(code);
}

async fn run() -> Result<i32> {
    match Cli::parse().cmd {
        Cmd::Watch(t) => {
            watch(t.load()?).await?;
            Ok(0)
        }
        Cmd::Check { target, max_latency } => check(target.load()?, max_latency).await,
        Cmd::Init { output, force } => {
            if output.exists() && !force {
                bail!("{} ya existe (usá --force para pisarlo)", output.display());
            }
            std::fs::write(&output, config::SAMPLE_CONFIG)?;
            println!("✔ creé {}. Editalo y corré: pulso watch", output.display());
            Ok(0)
        }
        Cmd::About => {
            about();
            Ok(0)
        }
    }
}

fn about() {
    println!(
        "pulso {} — monitor de APIs en tu terminal\n\n\
         Es gratis y de código abierto. Si te ahorró un dolor de cabeza\n\
         y querés aportar tu granito de arena (no es para nada obligatorio):\n\n\
         \x20 ☕ Alias: Ncho2006 (a nombre de Ignacio Pisera)\n\
         \x20 ⭐ o dejale una estrella al repo: https://github.com/ipiseradev/Pulso\n\n\
         ¡Gracias! 🧉",
        env!("CARGO_PKG_VERSION")
    );
}

/// Lanza un chequeo periódico por endpoint y manda cada muestra por el canal.
fn spawn_workers(cfg: &Config, tx: mpsc::UnboundedSender<(usize, Sample)>) -> Result<()> {
    let client = checker::build_client(cfg.timeout_secs)?;
    for (i, ep) in cfg.endpoints.iter().cloned().enumerate() {
        let (client, tx) = (client.clone(), tx.clone());
        let every = Duration::from_secs(cfg.interval_secs);
        tokio::spawn(async move {
            let mut tick = tokio::time::interval(every);
            tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
            loop {
                tick.tick().await;
                let sample = checker::probe(&client, &ep).await;
                if tx.send((i, sample)).is_err() {
                    break;
                }
            }
        });
    }
    Ok(())
}

async fn watch(cfg: Config) -> Result<()> {
    let (tx, mut rx) = mpsc::unbounded_channel();
    spawn_workers(&cfg, tx)?;
    let mut app = ui::App::new(cfg.endpoints.iter().map(|e| Stats::new(&e.name, &e.url)).collect());
    let mut table_state = TableState::default();
    let started = Instant::now();

    let mut terminal = ratatui::init();
    let result = (|| -> Result<()> {
        loop {
            while let Ok((i, s)) = rx.try_recv() {
                app.stats[i].push(s);
            }
            app.elapsed = started.elapsed();
            terminal.draw(|f| ui::draw(f, &app, &mut table_state))?;

            if event::poll(Duration::from_millis(100))?
                && let Event::Key(k) = event::read()?
                // En Windows llegan eventos de "press" y "release": solo nos importa el press.
                && k.kind == KeyEventKind::Press
            {
                match k.code {
                    KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                    KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return Ok(()),
                    KeyCode::Down | KeyCode::Char('j') => app.next(),
                    KeyCode::Up | KeyCode::Char('k') => app.prev(),
                    KeyCode::Char('r') => app.stats.iter_mut().for_each(Stats::reset),
                    _ => {}
                }
            }
        }
    })();
    ratatui::restore();
    result
}

async fn check(cfg: Config, max_latency: Option<u64>) -> Result<i32> {
    let client = checker::build_client(cfg.timeout_secs)?;
    let handles: Vec<_> = cfg
        .endpoints
        .iter()
        .cloned()
        .map(|ep| {
            let c = client.clone();
            tokio::spawn(async move { (checker::probe(&c, &ep).await, ep) })
        })
        .collect();

    let mut bad = 0;
    for h in handles {
        let (s, ep) = h.await?;
        let slow = max_latency.is_some_and(|m| s.ok && s.ms > m);
        let good = s.ok && !slow;
        if !good {
            bad += 1;
        }
        let detail = match (&s.error, slow) {
            (Some(e), _) => e.clone(),
            (None, true) => format!("lento (máx {} ms)", max_latency.unwrap_or(0)),
            _ => format!("HTTP {}", s.status.unwrap_or(0)),
        };
        println!(
            "{} {:<28} {:>8}  {}",
            if good { "✔" } else { "✖" },
            ep.name,
            fmt_ms(s.ms),
            detail
        );
    }
    if bad > 0 {
        eprintln!("\n{bad} de {} endpoints con problemas", cfg.endpoints.len());
        return Ok(1);
    }
    Ok(0)
}
