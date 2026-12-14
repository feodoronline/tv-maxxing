//! TVs this computer has already connected to, like SSH's `known_hosts`.
//!
//! Plain ADB over TCP does not prove who is on the other side, and mDNS answers can come from
//! any device on the LAN. So the first time a command would connect to a TV it found on the
//! network (rather than one the user named by IP), the user confirms it; afterwards it is
//! remembered here, with the name it announced: if a known address later announces another
//! name, the user is asked again. The file lives only on this computer (`known_tvs.json` in the
//! config dir).

use std::fs;
use std::net::IpAddr;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::adb::config_dir;

#[derive(Serialize, Deserialize, Default)]
struct KnownTvs {
    tvs: Vec<KnownTv>,
}

#[derive(Serialize, Deserialize)]
struct KnownTv {
    ip: IpAddr,
    name: Option<String>,
}

fn path() -> Result<PathBuf> {
    Ok(config_dir()?.join("known_tvs.json"))
}

/// An unreadable or missing file just means "nothing known yet".
fn load(path: &Path) -> KnownTvs {
    fs::read_to_string(path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// `name` is what the TV announces now (`None` when the user gave only its IP).
pub fn is_known(ip: IpAddr, name: Option<&str>) -> bool {
    path().is_ok_and(|p| is_known_in(&p, ip, name))
}

fn is_known_in(path: &Path, ip: IpAddr, name: Option<&str>) -> bool {
    load(path)
        .tvs
        .iter()
        .any(|tv| tv.ip == ip && (name.is_none() || tv.name.as_deref() == name))
}

pub fn remember(ip: IpAddr, name: Option<&str>) -> Result<()> {
    remember_in(&path()?, ip, name)
}

fn remember_in(path: &Path, ip: IpAddr, name: Option<&str>) -> Result<()> {
    let mut known = load(path);
    // Connecting by IP gives no name: keep the one announced before.
    let previous = known
        .tvs
        .iter()
        .find(|tv| tv.ip == ip)
        .and_then(|tv| tv.name.clone());
    known.tvs.retain(|tv| tv.ip != ip);
    known.tvs.push(KnownTv {
        ip,
        name: name.map(String::from).or(previous),
    });

    let dir = path.parent().context("no config dir")?;
    fs::create_dir_all(dir)?;
    // Write a temporary file and rename it, so a crash never leaves a half-written file.
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(&known)?)?;
    fs::rename(&tmp, path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    #[test]
    fn remembers_tvs() {
        let dir = std::env::temp_dir().join(format!("bravia-maxx-known-{}", std::process::id()));
        let file = dir.join("known_tvs.json");
        let _ = fs::remove_dir_all(&dir);
        let a = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 30));
        let b = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 31));

        assert!(!is_known_in(&file, a, None));
        remember_in(&file, a, Some("KD-65AG8")).unwrap();
        remember_in(&file, a, Some("Salón")).unwrap();
        remember_in(&file, b, None).unwrap();
        assert!(is_known_in(&file, a, Some("Salón")) && is_known_in(&file, b, None));
        assert_eq!(load(&file).tvs.len(), 2, "no duplicates");
        // Another device on a known address, announcing another name, is not known.
        assert!(!is_known_in(&file, a, Some("Evil")));
        // Connecting by IP (no name) keeps the stored name.
        remember_in(&file, a, None).unwrap();
        assert!(is_known_in(&file, a, Some("Salón")));

        fs::write(&file, "not json").unwrap();
        assert!(
            !is_known_in(&file, a, None),
            "a broken file is treated as empty"
        );
        fs::remove_dir_all(&dir).unwrap();
    }
}
