//! Finds Android TVs on the local network and identifies the Sony BRAVIA ones.
//!
//! 1. mDNS: Android TVs announce `_androidtvremote2._tcp` (remote control) and
//!    `_googlecast._tcp` (Chromecast built-in). Together they give the IP and a friendly name.
//! 2. Each IP is then probed:
//!    - Sony's local REST API (`POST /sony/system`, `getInterfaceInformation`), which needs no
//!      authentication and confirms the exact model.
//!    - TCP port 5555, which is open when "USB debugging" (network ADB) is enabled.
//!
//! A TV with several addresses (cable and Wi-Fi) is listed once: Chromecast built-in announces
//! the same device id (`id` in its TXT record) on all of them.
//!
//! mDNS answers can come from any device on the LAN, so everything they contain is untrusted:
//! only private/link-local IPv4 addresses are probed, at most `MAX_HOSTS` of them, HTTP redirects
//! are not followed, and all text is passed through [`clean`].

use std::collections::BTreeMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use mdns_sd::{ServiceDaemon, ServiceEvent, instance_name_unescaped};
use serde::Serialize;
use serde_json::{Value, json};

use crate::known;

const SERVICES: [&str; 2] = ["_androidtvremote2._tcp.local.", "_googlecast._tcp.local."];
const ADB_PORT: u16 = crate::adb::PORT;
/// Upper bound on hosts probed per scan, so a hostile mDNS responder cannot make us spawn
/// thousands of threads or connections.
const MAX_HOSTS: usize = 64;
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);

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
    /// Port 5555 accepts TCP connections. The TV still has to authorize this computer
    /// the first time ADB connects.
    pub adb_open: bool,
    /// Other addresses of the same TV.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub other_ips: Vec<IpAddr>,
    /// Chromecast device id, only used to merge the addresses of one TV.
    #[serde(skip)]
    cast_id: Option<String>,
}

#[derive(Default, Clone)]
struct Sighting {
    name: Option<String>,
    cast_model: Option<String>,
    cast_id: Option<String>,
}

/// Browses mDNS for `wait`, then probes every TV found.
pub fn scan(wait: Duration) -> Result<Vec<Tv>> {
    let sightings = browse(wait)?;

    let probes: Vec<_> = sightings
        .into_iter()
        .map(|(ip, s)| {
            let fallback = unprobed(ip, s.clone());
            (thread::spawn(move || probe(ip, s)), fallback)
        })
        .collect();

    // If a probe thread panics, keep the TV in the list with what mDNS told us.
    let results = probes
        .into_iter()
        .map(|(handle, fallback)| handle.join().unwrap_or(fallback))
        .collect();
    let mut tvs = merge_same_tv(results, |tv| known::is_known(tv.ip, tv.name.as_deref()));
    tvs.sort_by_key(|tv| (!tv.is_bravia, tv.ip));
    Ok(tvs)
}

/// Checks a TV the user named by IP, without mDNS.
pub fn probe_ip(ip: IpAddr) -> Tv {
    probe(ip, Sighting::default())
}

/// One entry per TV: addresses with the same Chromecast id are merged when they also announce
/// the same name and model and have the same trust (both already known to this computer, or
/// both new). Everything compared is broadcast in clear and can be copied, so a new address
/// never absorbs a known one: a device imitating a known TV shows up as a second TV, and the
/// user has to choose. Within a group, the main address is one where ADB answers.
fn merge_same_tv(tvs: Vec<Tv>, is_known: impl Fn(&Tv) -> bool) -> Vec<Tv> {
    let mut out: Vec<(Tv, bool)> = Vec::new();
    for tv in tvs {
        let known = is_known(&tv);
        let same = tv.cast_id.as_ref().and_then(|id| {
            out.iter_mut().find(|(o, o_known)| {
                *o_known == known
                    && o.cast_id.as_ref() == Some(id)
                    && o.name == tv.name
                    && o.model == tv.model
                    && o.cast_model == tv.cast_model
                    && o.is_bravia == tv.is_bravia
            })
        });
        match same {
            Some((existing, _)) => existing.absorb(tv),
            None => out.push((tv, known)),
        }
    }
    out.into_iter()
        .map(|(mut tv, _)| {
            tv.other_ips.sort();
            tv
        })
        .collect()
}

impl Tv {
    #[cfg(test)]
    pub fn sample(ip: IpAddr) -> Tv {
        Tv {
            ip,
            name: None,
            cast_model: None,
            model: None,
            is_bravia: true,
            adb_open: true,
            other_ips: Vec::new(),
            cast_id: None,
        }
    }

    /// Adds the address of `other`, an entry with the same details and trust.
    fn absorb(&mut self, mut other: Tv) {
        if other.adb_open && !self.adb_open {
            std::mem::swap(&mut self.ip, &mut other.ip);
            self.adb_open = true;
        }
        self.other_ips.push(other.ip);
        self.other_ips.append(&mut other.other_ips);
    }
}

fn browse(wait: Duration) -> Result<BTreeMap<IpAddr, Sighting>> {
    let mdns = ServiceDaemon::new().context("could not start mDNS")?;
    let receivers = SERVICES
        .iter()
        .map(|s| {
            mdns.browse(s)
                .with_context(|| format!("could not browse {s}"))
        })
        .collect::<Result<Vec<_>>>()?;

    let mut found: BTreeMap<IpAddr, Sighting> = BTreeMap::new();
    let deadline = Instant::now() + wait;

    while Instant::now() < deadline {
        for rx in &receivers {
            while let Ok(event) = rx.try_recv() {
                let ServiceEvent::ServiceResolved(info) = event else {
                    continue;
                };
                let is_cast = info.get_fullname().contains("._googlecast.");

                for ip in info.get_addresses_v4() {
                    if !is_local(ip) {
                        continue;
                    }
                    let ip = IpAddr::V4(ip);
                    if !found.contains_key(&ip) && found.len() >= MAX_HOSTS {
                        continue;
                    }
                    let entry = found.entry(ip).or_default();
                    if is_cast {
                        // The cast TXT record carries the friendly name (fn) and model (md).
                        if let Some(v) = info.get_property_val_str("fn") {
                            entry.name = Some(clean(v));
                        }
                        if let Some(v) = info.get_property_val_str("md") {
                            entry.cast_model = Some(clean(v));
                        }
                        if let Some(v) = info.get_property_val_str("id").filter(|v| !v.is_empty()) {
                            entry.cast_id = Some(clean(v));
                        }
                    } else if entry.name.is_none() {
                        entry.name = Some(clean(&instance_name(info.get_fullname())));
                    }
                }
            }
        }
        thread::sleep(Duration::from_millis(50));
    }

    let _ = mdns.shutdown();
    Ok(found)
}

/// Instance part of an mDNS full name ("Living Rm\. TV._service._tcp.local." → "Living Rm. TV").
fn instance_name(fullname: &str) -> String {
    let unescaped = instance_name_unescaped(fullname);
    if unescaped.is_empty() {
        fullname.split("._").next().unwrap_or_default().to_string()
    } else {
        unescaped
    }
}

/// Only addresses that can belong to a device on this network.
pub fn is_local(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_link_local()
}

fn probe(ip: IpAddr, s: Sighting) -> Tv {
    let model = sony_model(ip);
    let is_bravia = is_bravia(model.as_deref(), s.cast_model.as_deref());
    Tv {
        ip,
        name: s.name,
        cast_model: s.cast_model,
        model,
        is_bravia,
        adb_open: port_open(ip, ADB_PORT),
        other_ips: Vec::new(),
        cast_id: s.cast_id,
    }
}

fn unprobed(ip: IpAddr, s: Sighting) -> Tv {
    Tv {
        ip,
        is_bravia: is_bravia(None, s.cast_model.as_deref()),
        name: s.name,
        cast_model: s.cast_model,
        model: None,
        adb_open: false,
        other_ips: Vec::new(),
        cast_id: s.cast_id,
    }
}

fn is_bravia(sony_model: Option<&str>, cast_model: Option<&str>) -> bool {
    sony_model.is_some() || cast_model.is_some_and(|m| m.to_uppercase().contains("BRAVIA"))
}

/// Asks Sony's REST API for the model name. Returns `None` for non-Sony devices.
pub fn sony_model(ip: IpAddr) -> Option<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(PROBE_TIMEOUT))
        .max_redirects(0)
        .build()
        .into();
    let body =
        json!({"method": "getInterfaceInformation", "id": 1, "params": [], "version": "1.0"});
    let mut resp = agent
        .post(format!("http://{ip}/sony/system"))
        .send_json(&body)
        .ok()?;
    let v: Value = resp.body_mut().read_json().ok()?;
    parse_sony_model(&v)
}

/// Model name from a `getInterfaceInformation` response, if the device is a TV.
fn parse_sony_model(v: &Value) -> Option<String> {
    let info = v.get("result")?.get(0)?;
    if info.get("productCategory")?.as_str()? != "tv" {
        return None;
    }
    info.get("modelName")?.as_str().map(clean)
}

/// Text from the network (mDNS TXT records, HTTP responses) can come from any device on the LAN.
/// Replace control characters (ESC, C1, newlines...) and Unicode bidi/format characters so it
/// cannot inject terminal escape sequences or reorder the output, and cap its length.
pub fn clean(s: &str) -> String {
    const MAX_CHARS: usize = 64;
    s.chars()
        .take(MAX_CHARS)
        .map(|c| {
            if c.is_control() || is_format_char(c) {
                '?'
            } else {
                c
            }
        })
        .collect()
}

fn is_format_char(c: char) -> bool {
    matches!(c,
        '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{FEFF}')
}

pub fn port_open(ip: IpAddr, port: u16) -> bool {
    TcpStream::connect_timeout(&SocketAddr::new(ip, port), PROBE_TIMEOUT).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_strips_control_chars_and_caps_length() {
        assert_eq!(clean("KD-65AG8"), "KD-65AG8");
        assert_eq!(
            clean("evil\x1b]0;pwned\x07\u{9b}31m\n"),
            "evil?]0;pwned??31m?"
        );
        assert_eq!(clean(&"a".repeat(200)).chars().count(), 64);
    }

    #[test]
    fn clean_strips_bidi_and_format_chars() {
        assert_eq!(clean("TV\u{202E}gnp.exe"), "TV?gnp.exe");
        assert_eq!(clean("a\u{2028}b\u{FEFF}c\u{200B}d"), "a?b?c?d");
    }

    #[test]
    fn instance_name_is_unescaped() {
        assert_eq!(
            instance_name("Living Rm\\. TV._androidtvremote2._tcp.local."),
            "Living Rm. TV"
        );
        assert_eq!(
            instance_name("KD-65AG8._androidtvremote2._tcp.local."),
            "KD-65AG8"
        );
    }

    #[test]
    fn only_local_addresses() {
        assert!(is_local(Ipv4Addr::new(192, 168, 1, 30)));
        assert!(is_local(Ipv4Addr::new(10, 0, 0, 5)));
        assert!(is_local(Ipv4Addr::new(169, 254, 3, 4)));
        assert!(!is_local(Ipv4Addr::new(8, 8, 8, 8)));
        assert!(!is_local(Ipv4Addr::LOCALHOST));
        assert!(!is_local(Ipv4Addr::BROADCAST));
    }

    #[test]
    fn parses_real_bravia_response() {
        // Captured from a KD-65AG8.
        let v = json!({"result":[{"productCategory":"tv","productName":"BRAVIA",
            "modelName":"KD-65AG8","serverName":"","interfaceVersion":"5.4.0"}],"id":1});
        assert_eq!(parse_sony_model(&v).as_deref(), Some("KD-65AG8"));
    }

    #[test]
    fn rejects_non_tv_and_errors() {
        let soundbar = json!({"result":[{"productCategory":"audio","modelName":"HT-ZF9"}],"id":1});
        let error = json!({"error":[12,"getInterfaceInformation"],"id":1});
        assert_eq!(parse_sony_model(&soundbar), None);
        assert_eq!(parse_sony_model(&error), None);
        assert_eq!(parse_sony_model(&json!("nonsense")), None);
    }

    fn tv(ip: [u8; 4], id: Option<&str>, adb_open: bool) -> Tv {
        let mut tv = Tv::sample(IpAddr::V4(Ipv4Addr::from(ip)));
        tv.cast_id = id.map(String::from);
        tv.adb_open = adb_open;
        tv
    }

    #[test]
    fn merges_addresses_of_the_same_tv() {
        let named = |mut t: Tv| {
            t.name = Some("KD-65AG8".into());
            t
        };
        let wired = named(tv([192, 168, 1, 30], Some("abc"), false));
        let wifi = named(tv([192, 168, 1, 31], Some("abc"), true));
        let other = tv([192, 168, 1, 40], Some("xyz"), true);
        let unknown = tv([192, 168, 1, 50], None, false);
        let unknown2 = tv([192, 168, 1, 51], None, false);

        let merged = merge_same_tv(vec![wired, other, wifi, unknown, unknown2], |_| false);
        assert_eq!(merged.len(), 4, "TVs without an id are never merged");
        let first = &merged[0];
        // The address where ADB answers becomes the main one.
        assert_eq!(first.ip.to_string(), "192.168.1.31");
        assert_eq!(
            first.other_ips,
            vec![IpAddr::V4(Ipv4Addr::new(192, 168, 1, 30))]
        );
        assert!(first.adb_open);
        // The id never appears in --json.
        assert!(!serde_json::to_string(first).unwrap().contains("abc"));
        assert!(
            !serde_json::to_string(&merged[1])
                .unwrap()
                .contains("other_ips")
        );
    }

    #[test]
    fn spoofed_id_with_other_details_is_not_merged() {
        let mut real = tv([192, 168, 1, 30], Some("abc"), true);
        real.name = Some("KD-65AG8".into());
        let mut fake = tv([192, 168, 1, 20], Some("abc"), true);
        fake.name = Some("Evil".into());
        let mut not_bravia = tv([192, 168, 1, 21], Some("abc"), true);
        not_bravia.name = Some("KD-65AG8".into());
        not_bravia.is_bravia = false;
        assert_eq!(
            merge_same_tv(vec![real, fake, not_bravia], |_| false).len(),
            3
        );
    }

    #[test]
    fn new_address_never_absorbs_a_known_tv() {
        // The real TV is known; a device copies everything it announces, from a lower IP.
        let mut real = tv([192, 168, 1, 30], Some("abc"), true);
        real.name = Some("KD-65AG8".into());
        let mut copy = real.clone();
        copy.ip = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20));
        let known_ip = real.ip;
        let merged = merge_same_tv(vec![copy, real], |tv| tv.ip == known_ip);
        assert_eq!(
            merged.len(),
            2,
            "shown as two TVs, so the user has to choose"
        );
        assert!(merged.iter().all(|tv| tv.other_ips.is_empty()));
    }

    #[test]
    fn bravia_detection() {
        assert!(is_bravia(Some("KD-65AG8"), None));
        assert!(is_bravia(None, Some("BRAVIA 4K GB ATV3")));
        assert!(!is_bravia(None, Some("Chromecast")));
        assert!(!is_bravia(None, None));
    }
}
