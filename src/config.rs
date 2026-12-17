use anyhow::{Context, Result, bail};
use serde::Deserialize;
use std::{collections::HashMap, path::Path};

#[derive(Debug, Clone, Deserialize)]
pub struct Endpoint {
    #[serde(default)]
    pub name: String,
    pub url: String,
    #[serde(default = "default_method")]
    pub method: String,
    /// Si no se define, cualquier 2xx cuenta como "arriba".
    pub expected_status: Option<u16>,
    #[serde(default)]
    pub headers: HashMap<String, String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    #[serde(default = "default_interval")]
    pub interval_secs: u64,
    #[serde(default = "default_timeout")]
    pub timeout_secs: u64,
    #[serde(default, rename = "endpoint")]
    pub endpoints: Vec<Endpoint>,
}

fn default_method() -> String {
    "GET".into()
}
fn default_interval() -> u64 {
    5
}
fn default_timeout() -> u64 {
    10
}

impl Config {
    pub fn from_file(path: &Path) -> Result<Self> {
        let txt = std::fs::read_to_string(path)
            .with_context(|| format!("no pude leer {}", path.display()))?;
        let mut cfg: Config = toml::from_str(&txt)
            .with_context(|| format!("{} no es un TOML válido", path.display()))?;
        for ep in &mut cfg.endpoints {
            ep.url = normalize_url(&ep.url);
            if ep.name.trim().is_empty() {
                ep.name = host_of(&ep.url);
            }
        }
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn from_urls(urls: &[String], interval: u64, timeout: u64) -> Result<Self> {
        let cfg = Config {
            interval_secs: interval,
            timeout_secs: timeout,
            endpoints: urls
                .iter()
                .map(|u| {
                    let url = normalize_url(u);
                    Endpoint {
                        name: host_of(&url),
                        url,
                        method: default_method(),
                        expected_status: None,
                        headers: HashMap::new(),
                    }
                })
                .collect(),
        };
        cfg.validate()?;
        Ok(cfg)
    }

    fn validate(&self) -> Result<()> {
        if self.endpoints.is_empty() {
            bail!("no hay endpoints para monitorear");
        }
        if self.interval_secs == 0 || self.timeout_secs == 0 {
            bail!("interval_secs y timeout_secs tienen que ser mayores a 0");
        }
        Ok(())
    }
}

/// Agrega https:// si el usuario escribió solo el dominio.
/// Para hosts locales (localhost, 127.x, redes privadas) usa http://.
pub fn normalize_url(raw: &str) -> String {
    let t = raw.trim();
    if t.contains("://") {
        return t.to_string();
    }
    let host = t.split(['/', ':', '?']).next().unwrap_or(t);
    let local = host == "localhost"
        || host.starts_with("127.")
        || host.starts_with("192.168.")
        || host.starts_with("10.");
    format!("{}://{t}", if local { "http" } else { "https" })
}

/// Nombre por defecto: host + path (sin query ni "/" final).
pub fn host_of(url: &str) -> String {
    let rest = url.split("://").nth(1).unwrap_or(url);
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    rest.trim_end_matches('/').to_string()
}

pub const SAMPLE_CONFIG: &str = r#"# pulso.toml — configuración de pulso
# Cada cuántos segundos se chequea cada endpoint, y cuánto se espera antes de dar timeout.
interval_secs = 5
timeout_secs = 10

[[endpoint]]
name = "Mi API"
url = "https://api.ejemplo.com/health"
# expected_status = 200      # opcional: si no, cualquier 2xx es "OK"
# method = "GET"             # opcional

[[endpoint]]
name = "Landing"
url = "https://ejemplo.com"

# Con headers (por ejemplo, un token):
# [[endpoint]]
# name = "API privada"
# url = "https://api.ejemplo.com/v1/me"
# headers = { Authorization = "Bearer TU_TOKEN" }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normaliza_urls() {
        assert_eq!(normalize_url("ejemplo.com"), "https://ejemplo.com");
        assert_eq!(normalize_url("http://localhost:3000/x"), "http://localhost:3000/x");
        assert_eq!(host_of("https://api.ejemplo.com/v1/x?y=1"), "api.ejemplo.com/v1/x");
        assert_eq!(host_of("https://ejemplo.com/"), "ejemplo.com");
        assert_eq!(normalize_url("localhost:3000/health"), "http://localhost:3000/health");
        assert_eq!(normalize_url("127.0.0.1:8765"), "http://127.0.0.1:8765");
    }

    #[test]
    fn el_sample_es_valido() {
        let cfg: Config = toml::from_str(SAMPLE_CONFIG).unwrap();
        assert_eq!(cfg.endpoints.len(), 2);
        assert_eq!(cfg.interval_secs, 5);
        assert_eq!(cfg.endpoints[0].method, "GET");
    }

    #[test]
    fn sin_endpoints_falla() {
        assert!(Config::from_urls(&[], 5, 10).is_err());
    }
}
