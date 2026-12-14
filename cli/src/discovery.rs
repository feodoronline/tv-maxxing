//! Finds Android TVs on the local network and identifies the Sony BRAVIA ones.
//!
//! 1. mDNS: Android TVs announce `_androidtvremote2._tcp` (remote control) and
//!    `_googlecast._tcp` (Chromecast built-in). Together they give the IP and a friendly name.
//! 2. Each IP is then probed:
//!    - Sony's local REST API (`POST /sony/system`, `getInterfaceInformation`), which needs no
//!      authentication and confirms the exact model.
//!    - TCP port 5555, which is open when "USB debugging" (network ADB) is enabled.

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use mdns_sd::{ServiceDaemon, ServiceEvent};
use serde::Serialize;
use serde_json::{Value, json};

const SERVICES: [&str; 2] = ["_androidtvremote2._tcp.local.", "_googlecast._tcp.local."];
const ADB_PORT: u16 = 5555;

#[derive(Debug, Clone, Serialize)]
pub struct Tv {
    pub ip: IpAddr,
    /// Name the user gave the TV (e.g. "KD-65AG8" or "Living room").
    pub name: Option<String>,
    /// Model reported by Chromecast built-in (e.g. "BRAVIA 4K GB ATV3").
    pub cast_model: Option<String>,
    /// Model reported by Sony's REST API (e.g. "KD-65AG8"). `None` if it is not a Sony.
    pub model: Option<String>,
    pub is_bravia: bool,
    /// Network ADB (port 5555) accepts connections.
    pub adb_open: bool,
}

#[derive(Default)]
struct Sighting {
    name: Option<String>,
    cast_model: Option<String>,
}

/// Browses mDNS for `wait`, then probes every TV found.
pub fn scan(wait: Duration) -> Result<Vec<Tv>> {
    let sightings = browse(wait)?;

    let probes: Vec<_> = sightings
        .into_iter()
        .map(|(ip, s)| thread::spawn(move || probe(ip, s)))
        .collect();

    let mut tvs: Vec<Tv> = probes.into_iter().filter_map(|h| h.join().ok()).collect();
    tvs.sort_by_key(|tv| (!tv.is_bravia, tv.ip));
    Ok(tvs)
}

fn browse(wait: Duration) -> Result<BTreeMap<IpAddr, Sighting>> {
    let mdns = ServiceDaemon::new().context("could not start mDNS")?;
    let receivers = SERVICES
        .iter()
        .map(|s| mdns.browse(s).with_context(|| format!("could not browse {s}")))
        .collect::<Result<Vec<_>>>()?;

    let mut found: BTreeMap<IpAddr, Sighting> = BTreeMap::new();
    let deadline = Instant::now() + wait;

    while Instant::now() < deadline {
        for rx in &receivers {
            while let Ok(event) = rx.try_recv() {
                let ServiceEvent::ServiceResolved(info) = event else { continue };
                let is_cast = info.get_fullname().contains("_googlecast.");
                let instance = info
                    .get_fullname()
                    .split("._")
                    .next()
                    .unwrap_or_default()
                    .to_string();

                for ip in info.get_addresses_v4() {
                    let entry = found.entry(IpAddr::V4(ip)).or_default();
                    if is_cast {
                        // The cast TXT record carries the friendly name (fn) and model (md).
                        if let Some(v) = info.get_property_val_str("fn") {
                            entry.name = Some(v.to_string());
                        }
                        if let Some(v) = info.get_property_val_str("md") {
                            entry.cast_model = Some(v.to_string());
                        }
                    } else if entry.name.is_none() {
                        entry.name = Some(instance.clone());
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(50));
    }

    let _ = mdns.shutdown();
    Ok(found)
}

fn probe(ip: IpAddr, s: Sighting) -> Tv {
    let model = sony_model(ip);
    let is_bravia = model.is_some()
        || s.cast_model.as_deref().is_some_and(|m| m.to_uppercase().contains("BRAVIA"));
    Tv {
        ip,
        name: s.name,
        cast_model: s.cast_model,
        model,
        is_bravia,
        adb_open: port_open(ip, ADB_PORT),
    }
}

/// Asks Sony's REST API for the model name. Returns `None` for non-Sony devices.
fn sony_model(ip: IpAddr) -> Option<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(2)))
        .build()
        .into();
    let body = json!({"method": "getInterfaceInformation", "id": 1, "params": [], "version": "1.0"});
    let mut resp = agent.post(format!("http://{ip}/sony/system")).send_json(&body).ok()?;
    let v: Value = resp.body_mut().read_json().ok()?;
    let info = v.get("result")?.get(0)?;
    if info.get("productCategory")?.as_str()? != "tv" {
        return None;
    }
    info.get("modelName")?.as_str().map(str::to_string)
}

fn port_open(ip: IpAddr, port: u16) -> bool {
    TcpStream::connect_timeout(&SocketAddr::new(ip, port), Duration::from_secs(2)).is_ok()
}
