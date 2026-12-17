use std::collections::VecDeque;

/// Cuántas muestras recientes se guardan por endpoint.
const WINDOW: usize = 240;

#[derive(Clone, Debug)]
pub struct Sample {
    pub ok: bool,
    pub status: Option<u16>,
    pub ms: u64,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Stats {
    pub name: String,
    pub url: String,
    pub samples: VecDeque<Sample>,
    pub total: u64,
    pub oks: u64,
    pub last_error: Option<String>,
}

impl Stats {
    pub fn new(name: impl Into<String>, url: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            url: url.into(),
            samples: VecDeque::with_capacity(WINDOW),
            total: 0,
            oks: 0,
            last_error: None,
        }
    }

    pub fn push(&mut self, s: Sample) {
        self.total += 1;
        if s.ok {
            self.oks += 1;
        } else {
            self.last_error = s.error.clone();
        }
        if self.samples.len() == WINDOW {
            self.samples.pop_front();
        }
        self.samples.push_back(s);
    }

    pub fn reset(&mut self) {
        *self = Stats::new(self.name.clone(), self.url.clone());
    }

    pub fn last(&self) -> Option<&Sample> {
        self.samples.back()
    }

    pub fn failures(&self) -> u64 {
        self.total - self.oks
    }

    /// Porcentaje de checks exitosos desde que arrancó (o se reinició).
    pub fn uptime(&self) -> Option<f64> {
        (self.total > 0).then(|| self.oks as f64 * 100.0 / self.total as f64)
    }

    fn ok_latencies(&self) -> Vec<u64> {
        self.samples.iter().filter(|s| s.ok).map(|s| s.ms).collect()
    }

    pub fn avg_ms(&self) -> Option<u64> {
        let v = self.ok_latencies();
        (!v.is_empty()).then(|| v.iter().sum::<u64>() / v.len() as u64)
    }

    pub fn p95_ms(&self) -> Option<u64> {
        percentile(&self.ok_latencies(), 95.0)
    }

    /// Últimas `n` muestras: `Some(ms)` si anduvo, `None` si falló.
    pub fn recent(&self, n: usize) -> Vec<Option<u64>> {
        let skip = self.samples.len().saturating_sub(n);
        self.samples
            .iter()
            .skip(skip)
            .map(|s| s.ok.then_some(s.ms))
            .collect()
    }
}

/// Percentil por rango más cercano. Devuelve `None` si no hay datos.
pub fn percentile(values: &[u64], p: f64) -> Option<u64> {
    if values.is_empty() {
        return None;
    }
    let mut v = values.to_vec();
    v.sort_unstable();
    let rank = ((p / 100.0) * v.len() as f64).ceil() as usize;
    Some(v[rank.clamp(1, v.len()) - 1])
}

/// "123ms" o "1.50s"
pub fn fmt_ms(ms: u64) -> String {
    if ms >= 1000 {
        format!("{:.2}s", ms as f64 / 1000.0)
    } else {
        format!("{ms}ms")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(ms: u64) -> Sample {
        Sample { ok: true, status: Some(200), ms, error: None }
    }
    fn fail() -> Sample {
        Sample { ok: false, status: None, ms: 0, error: Some("timeout".into()) }
    }

    #[test]
    fn percentil_basico() {
        let v: Vec<u64> = (1..=100).collect();
        assert_eq!(percentile(&v, 95.0), Some(95));
        assert_eq!(percentile(&v, 50.0), Some(50));
        assert_eq!(percentile(&[], 95.0), None);
        assert_eq!(percentile(&[7], 95.0), Some(7));
    }

    #[test]
    fn uptime_y_fallas() {
        let mut s = Stats::new("x", "http://x");
        assert_eq!(s.uptime(), None);
        for _ in 0..3 {
            s.push(ok(100));
        }
        s.push(fail());
        assert_eq!(s.uptime(), Some(75.0));
        assert_eq!(s.failures(), 1);
        assert_eq!(s.last_error.as_deref(), Some("timeout"));
        assert_eq!(s.avg_ms(), Some(100));
    }

    #[test]
    fn ventana_acotada() {
        let mut s = Stats::new("x", "http://x");
        for i in 0..(WINDOW as u64 + 50) {
            s.push(ok(i));
        }
        assert_eq!(s.samples.len(), WINDOW);
        assert_eq!(s.total, WINDOW as u64 + 50);
    }

    #[test]
    fn formato() {
        assert_eq!(fmt_ms(85), "85ms");
        assert_eq!(fmt_ms(1500), "1.50s");
    }
}
