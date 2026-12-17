use crate::stats::{Stats, fmt_ms};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, Paragraph, Row, Sparkline, Table, TableState},
};
use std::time::Duration;

pub struct App {
    pub stats: Vec<Stats>,
    pub selected: usize,
    pub elapsed: Duration,
}

impl App {
    pub fn new(stats: Vec<Stats>) -> Self {
        Self { stats, selected: 0, elapsed: Duration::ZERO }
    }
    pub fn next(&mut self) {
        self.selected = (self.selected + 1) % self.stats.len();
    }
    pub fn prev(&mut self) {
        self.selected = (self.selected + self.stats.len() - 1) % self.stats.len();
    }
}

const BLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
const GREEN: Color = Color::Rgb(80, 220, 140);
const YELLOW: Color = Color::Rgb(250, 200, 70);
const RED: Color = Color::Rgb(255, 95, 95);
const DIM: Color = Color::Rgb(120, 130, 145);
const ACCENT: Color = Color::Rgb(120, 180, 255);

fn latency_color(ms: u64) -> Color {
    match ms {
        0..=299 => GREEN,
        300..=999 => YELLOW,
        _ => RED,
    }
}

fn uptime_color(pct: f64) -> Color {
    if pct >= 99.0 { GREEN } else if pct >= 95.0 { YELLOW } else { RED }
}

/// Tendencia en bloques unicode. Las fallas se marcan con una × roja.
fn trend(recent: &[Option<u64>], width: usize) -> Line<'static> {
    let max = recent.iter().flatten().copied().max().unwrap_or(1).max(1);
    let spans: Vec<Span> = recent
        .iter()
        .rev()
        .take(width)
        .rev()
        .map(|s| match s {
            Some(ms) => {
                let idx = ((*ms as f64 / max as f64) * 7.0).round() as usize;
                Span::styled(BLOCKS[idx.min(7)].to_string(), Style::new().fg(latency_color(*ms)))
            }
            None => Span::styled("×", Style::new().fg(RED).bold()),
        })
        .collect();
    Line::from(spans)
}

pub fn draw(f: &mut Frame, app: &App, table_state: &mut TableState) {
    let area = f.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(5),
            Constraint::Length(9),
            Constraint::Length(1),
        ])
        .split(area);

    draw_header(f, app, chunks[0]);
    draw_table(f, app, chunks[1], table_state);
    draw_detail(f, app, chunks[2]);
    draw_footer(f, chunks[3]);
}

fn is_down(s: &Stats) -> bool {
    s.last().is_some_and(|x| !x.ok)
}

fn draw_header(f: &mut Frame, app: &App, area: Rect) {
    let down = app.stats.iter().filter(|s| is_down(s)).count();
    let up = app.stats.iter().filter(|s| s.last().is_some_and(|x| x.ok)).count();
    let secs = app.elapsed.as_secs();
    let (h, m, s) = (secs / 3600, (secs / 60) % 60, secs % 60);

    let status = if down == 0 {
        Span::styled("● todo en orden", Style::new().fg(GREEN).bold())
    } else {
        Span::styled(format!("● {down} caído(s)"), Style::new().fg(RED).bold())
    };
    let line = Line::from(vec![
        Span::styled(" PULSO ", Style::new().bg(ACCENT).fg(Color::Black).bold()),
        Span::raw("  "),
        status,
        Span::styled(
            format!("   {up}/{} arriba   ·   corriendo {h:02}:{m:02}:{s:02}", app.stats.len()),
            Style::new().fg(DIM),
        ),
    ]);
    let block = Block::default().borders(Borders::ALL).border_style(Style::new().fg(DIM));
    f.render_widget(Paragraph::new(line).block(block), area);
}

fn draw_table(f: &mut Frame, app: &App, area: Rect, state: &mut TableState) {
    let header = Row::new(["", "ENDPOINT", "CÓDIGO", "ÚLTIMA", "PROM", "P95", "UPTIME", "FALLAS", "TENDENCIA"])
        .style(Style::new().fg(DIM).add_modifier(Modifier::BOLD));

    let trend_w = 24usize;
    let rows: Vec<Row> = app
        .stats
        .iter()
        .map(|s| {
            let (dot, dot_color) = match s.last() {
                None => ("…", DIM),
                Some(x) if !x.ok => ("●", RED),
                Some(x) if x.ms >= 1000 => ("●", YELLOW),
                Some(_) => ("●", GREEN),
            };
            let code = match s.last() {
                Some(x) => match x.status {
                    Some(c) => Cell::from(c.to_string())
                        .style(Style::new().fg(if x.ok { GREEN } else { RED })),
                    None => Cell::from("ERR").style(Style::new().fg(RED).bold()),
                },
                None => Cell::from("-").style(Style::new().fg(DIM)),
            };
            let ms_cell = |v: Option<u64>| match v {
                Some(ms) => Cell::from(fmt_ms(ms)).style(Style::new().fg(latency_color(ms))),
                None => Cell::from("-").style(Style::new().fg(DIM)),
            };
            let last_ms = s.last().filter(|x| x.ok).map(|x| x.ms);
            let uptime = match s.uptime() {
                Some(p) => Cell::from(format!("{p:.1}%")).style(Style::new().fg(uptime_color(p))),
                None => Cell::from("-").style(Style::new().fg(DIM)),
            };
            let fails = s.failures();
            Row::new(vec![
                Cell::from(dot).style(Style::new().fg(dot_color)),
                Cell::from(s.name.clone()).style(Style::new().bold()),
                code,
                ms_cell(last_ms),
                ms_cell(s.avg_ms()),
                ms_cell(s.p95_ms()),
                uptime,
                Cell::from(fails.to_string())
                    .style(Style::new().fg(if fails == 0 { DIM } else { RED })),
                Cell::from(trend(&s.recent(trend_w), trend_w)),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(2),
        Constraint::Min(16),
        Constraint::Length(7),
        Constraint::Length(8),
        Constraint::Length(8),
        Constraint::Length(8),
        Constraint::Length(8),
        Constraint::Length(7),
        Constraint::Length(trend_w as u16),
    ];
    let table = Table::new(rows, widths)
        .header(header)
        .column_spacing(1)
        .row_highlight_style(Style::new().bg(Color::Rgb(35, 42, 56)))
        .block(Block::default().borders(Borders::ALL).border_style(Style::new().fg(DIM)));
    state.select(Some(app.selected));
    f.render_stateful_widget(table, area, state);
}

fn draw_detail(f: &mut Frame, app: &App, area: Rect) {
    let s = &app.stats[app.selected];
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::new().fg(DIM))
        .title(Line::from(vec![
            Span::raw(" "),
            Span::styled(s.name.clone(), Style::new().fg(ACCENT).bold()),
            Span::styled(format!("  {} ", s.url), Style::new().fg(DIM)),
        ]));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
        .split(inner);

    // Latencia de las últimas N muestras (las fallas dibujan 0).
    let data: Vec<u64> = s
        .recent(cols[0].width as usize)
        .into_iter()
        .map(|x| x.unwrap_or(0))
        .collect();
    let spark_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(1), Constraint::Min(1)])
        .split(cols[0]);
    f.render_widget(
        Paragraph::new("latencia (últimos chequeos)").style(Style::new().fg(DIM)),
        spark_rows[0],
    );
    f.render_widget(Sparkline::default().data(&data).style(Style::new().fg(ACCENT)), spark_rows[1]);

    let err = s.last_error.clone().unwrap_or_else(|| "ninguno 🎉".into());
    let lines = vec![
        Line::from(vec![Span::styled("chequeos  ", Style::new().fg(DIM)), Span::raw(s.total.to_string())]),
        Line::from(vec![Span::styled("exitosos  ", Style::new().fg(DIM)), Span::raw(s.oks.to_string())]),
        Line::from(vec![Span::styled("fallidos  ", Style::new().fg(DIM)), Span::raw(s.failures().to_string())]),
        Line::from(""),
        Line::from(Span::styled("último error", Style::new().fg(DIM))),
        Line::from(Span::styled(err, Style::new().fg(if s.failures() == 0 { GREEN } else { RED }))),
    ];
    f.render_widget(Paragraph::new(lines), cols[1]);
}

fn draw_footer(f: &mut Frame, area: Rect) {
    let k = |t: &'static str| Span::styled(t, Style::new().fg(ACCENT).bold());
    let line = Line::from(vec![
        Span::raw(" "),
        k("↑↓"),
        Span::styled(" elegir  ", Style::new().fg(DIM)),
        k("r"),
        Span::styled(" reiniciar  ", Style::new().fg(DIM)),
        k("q"),
        Span::styled(" salir  ", Style::new().fg(DIM)),
        Span::styled("· ¿te sirvió? corré ", Style::new().fg(DIM)),
        k("pulso about"),
    ]);
    f.render_widget(Paragraph::new(line), area);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::Sample;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn renderiza_sin_romperse() {
        let mut a = Stats::new("Mi API", "https://api.ejemplo.com");
        let mut b = Stats::new("Caída", "https://caida.ejemplo.com");
        for ms in [80, 120, 95, 300, 1500] {
            a.push(Sample { ok: true, status: Some(200), ms, error: None });
        }
        b.push(Sample { ok: false, status: None, ms: 0, error: Some("timeout".into()) });
        let mut app = App::new(vec![a, b]);
        app.selected = 1; // el detalle muestra el error del endpoint seleccionado
        let mut term = Terminal::new(TestBackend::new(110, 28)).unwrap();
        let mut st = TableState::default();
        term.draw(|f| draw(f, &app, &mut st)).unwrap();
        let text: String = term
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("PULSO"));
        assert!(text.contains("Mi API"));
        assert!(text.contains("1 caído(s)"));
        assert!(text.contains("timeout"));
    }

    #[test]
    fn tendencia_marca_fallas() {
        let line = trend(&[Some(100), None, Some(200)], 10);
        let s: String = line.spans.iter().map(|x| x.content.as_ref()).collect();
        assert_eq!(s.chars().count(), 3);
        assert!(s.contains('×'));
    }
}
