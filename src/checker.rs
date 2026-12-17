use crate::{config::Endpoint, stats::Sample};
use reqwest::{Client, Method};
use std::time::{Duration, Instant};

pub fn build_client(timeout_secs: u64) -> reqwest::Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent(concat!("pulso/", env!("CARGO_PKG_VERSION")))
        .build()
}

/// Hace un chequeo. La latencia es el tiempo hasta recibir los headers de la respuesta.
pub async fn probe(client: &Client, ep: &Endpoint) -> Sample {
    let method = Method::from_bytes(ep.method.to_uppercase().as_bytes()).unwrap_or(Method::GET);
    let mut req = client.request(method, &ep.url);
    for (k, v) in &ep.headers {
        req = req.header(k, v);
    }
    let start = Instant::now();
    match req.send().await {
        Ok(resp) => {
            let ms = start.elapsed().as_millis() as u64;
            let code = resp.status().as_u16();
            let ok = match ep.expected_status {
                Some(e) => code == e,
                None => resp.status().is_success(),
            };
            Sample {
                ok,
                status: Some(code),
                ms,
                error: (!ok).then(|| format!("HTTP {code}")),
            }
        }
        Err(e) => Sample {
            ok: false,
            status: None,
            ms: start.elapsed().as_millis() as u64,
            error: Some(describe_error(e)),
        },
    }
}

fn describe_error(e: reqwest::Error) -> String {
    if e.is_timeout() {
        "timeout".into()
    } else if e.is_connect() {
        "no se pudo conectar (DNS o puerto cerrado)".into()
    } else if e.is_builder() {
        "URL inválida".into()
    } else {
        // Primer nivel del mensaje, sin la URL completa.
        e.without_url().to_string()
    }
}
