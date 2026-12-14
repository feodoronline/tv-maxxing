//! Backups: the state of everything a command is about to change, saved before changing it.
//!
//! `~/.config/bravia-maxx/backups/<tv>/<unix time>-<action>.json`, one folder per TV (from its
//! serial number). `restore` puts back the state of a backup. A backup file is local but it is
//! still checked when read: package names, setting names and values must be valid (see
//! `changes`), and the folder name is built only from `[A-Za-z0-9-]`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::adb::config_dir;
use crate::changes::{Change, Package, Scale, Setting};
use crate::device::{DeviceInfo, Packages};
use crate::discovery::Tv;

const FORMAT: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Backup {
    pub format: u32,
    /// Seconds since 1970 (UTC).
    pub created: u64,
    /// What was about to run: `debloat`, `perf` or `restore`.
    pub action: String,
    pub tv: BackupTv,
    /// Package → it was enabled. Only packages the action was going to change.
    pub packages: BTreeMap<String, bool>,
    /// Setting → its value; `None` means it was not set (Android's default).
    pub settings: BTreeMap<Setting, Option<Scale>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct BackupTv {
    pub name: Option<String>,
    pub model: Option<String>,
    pub product: Option<String>,
    pub ip: String,
}

impl Backup {
    /// The current state of `packages` and `settings` on the TV.
    pub fn capture(
        action: &str,
        tv: &Tv,
        info: &DeviceInfo,
        installed: &Packages,
        packages: &[&str],
        settings: &[Setting],
    ) -> Backup {
        Backup {
            format: FORMAT,
            created: now(),
            action: action.to_string(),
            tv: BackupTv {
                name: tv.name.clone(),
                model: tv.model.clone().or_else(|| tv.cast_model.clone()),
                product: info.product.clone(),
                ip: tv.ip.to_string(),
            },
            packages: packages
                .iter()
                .map(|p| ((*p).to_string(), installed.is_enabled(p)))
                .collect(),
            settings: settings.iter().map(|s| (*s, info.setting(*s))).collect(),
        }
    }

    /// Checks a backup read from disk.
    fn validate(&self) -> Result<()> {
        ensure!(
            self.format == FORMAT,
            "unknown backup format {}",
            self.format
        );
        for package in self.packages.keys() {
            Package::new(package)?;
        }
        // Settings and scales are checked by their types when the file is read.
        Ok(())
    }

    /// The changes that bring the TV from its current state back to this backup.
    pub fn changes_to_restore(
        &self,
        info: &DeviceInfo,
        installed: &Packages,
    ) -> Result<Vec<Change>> {
        let mut changes = Vec::new();
        for (package, was_enabled) in &self.packages {
            // An app that is gone now cannot be put back; it is reported, not touched.
            if !installed.is_installed(package) {
                continue;
            }
            let p = Package::new(package)?;
            match (*was_enabled, installed.is_enabled(package)) {
                (true, false) => changes.push(Change::Enable(p)),
                (false, true) => changes.push(Change::Disable(p)),
                _ => {}
            }
        }
        for (setting, value) in &self.settings {
            if info.setting(*setting).map(Scale::get) != value.map(Scale::get) {
                changes.push(Change::Set(*setting, *value));
            }
        }
        Ok(changes)
    }

    /// Packages of the backup that are no longer installed.
    pub fn missing<'a>(&'a self, installed: &Packages) -> Vec<&'a str> {
        self.packages
            .keys()
            .filter(|p| !installed.is_installed(p))
            .map(String::as_str)
            .collect()
    }

    /// Saves it in the TV's folder and returns the path. Fails rather than overwrite.
    pub fn save(&self, serial: Option<&str>) -> Result<PathBuf> {
        let dir = tv_dir(serial, &self.tv.ip)?;
        fs::create_dir_all(&dir).with_context(|| dir.display().to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        }
        let path = dir.join(format!(
            "{:010}-{}.json",
            self.created,
            safe_name(&self.action)
        ));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .with_context(|| path.display().to_string())?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.sync_all()?;
        Ok(path)
    }
}

/// One backup with the oldest saved state of everything in `backups` (oldest first): the TV
/// as it was before bravia-maxx first changed each thing.
pub fn merge(backups: Vec<Backup>) -> Option<Backup> {
    let mut iter = backups.into_iter();
    let mut merged = iter.next()?;
    merged.action = "all".into();
    for b in iter {
        for (package, enabled) in b.packages {
            merged.packages.entry(package).or_insert(enabled);
        }
        for (setting, value) in b.settings {
            merged.settings.entry(setting).or_insert(value);
        }
    }
    Some(merged)
}

pub fn load(path: &Path) -> Result<Backup> {
    let text = fs::read_to_string(path).with_context(|| path.display().to_string())?;
    let backup: Backup = serde_json::from_str(&text).with_context(|| path.display().to_string())?;
    backup
        .validate()
        .with_context(|| path.display().to_string())?;
    Ok(backup)
}

/// Backups of one TV, oldest first.
pub fn list(serial: Option<&str>, ip: &str) -> Result<Vec<PathBuf>> {
    let dir = tv_dir(serial, ip)?;
    let Ok(entries) = fs::read_dir(&dir) else {
        return Ok(Vec::new());
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    Ok(files)
}

/// `backups/<serial>`, or `backups/ip-<address>` when the TV gave no serial number.
fn tv_dir(serial: Option<&str>, ip: &str) -> Result<PathBuf> {
    let id = match serial.map(safe_name).filter(|s| !s.is_empty()) {
        Some(serial) => serial,
        None => format!("ip-{}", safe_name(ip)),
    };
    if id.is_empty() || id == "ip-" {
        bail!("no name for the backup folder");
    }
    Ok(config_dir()?.join("backups").join(id))
}

/// Keeps `[A-Za-z0-9-]`, turning anything else into `-`, at most 40 characters: no `..`, no
/// `/`, nothing that can leave the backups folder.
fn safe_name(s: &str) -> String {
    s.chars()
        .take(40)
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// "2026-12-14 19:05 UTC", without a date library.
pub fn format_time(secs: u64) -> String {
    // Days to civil date (Howard Hinnant's algorithm).
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02} UTC",
        rem / 3600,
        rem % 3600 / 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    fn set(v: &[&str]) -> std::collections::BTreeSet<String> {
        v.iter().map(|s| (*s).to_string()).collect()
    }

    fn sample_info() -> DeviceInfo {
        let mut d = DeviceInfo::sample();
        d.product = Some("BRAVIA_ATV3_4K_EU".into());
        d.animation_scales = [Some(1.0), None, Some(0.5)];
        d.serial = Some("ABC123".into());
        d
    }

    #[test]
    fn capture_and_restore_round_trip() {
        let tv = Tv::sample(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 30)));
        let info = sample_info();
        let before = Packages {
            all: set(&["a.a", "b.b", "c.c"]),
            disabled: set(&["b.b"]),
            third_party: set(&[]),
        };
        let b = Backup::capture(
            "debloat",
            &tv,
            &info,
            &before,
            &["a.a", "b.b", "gone.x"],
            &Setting::ANIMATIONS,
        );
        assert!(b.packages["a.a"]);
        assert!(!b.packages["b.b"]);
        assert_eq!(b.settings[&Setting::TransitionAnimationScale], None);

        // Later: a.a was disabled, b.b enabled, the window scale changed, gone.x uninstalled.
        let after = Packages {
            all: set(&["a.a", "b.b", "c.c"]),
            disabled: set(&["a.a"]),
            third_party: set(&[]),
        };
        let mut info_after = sample_info();
        info_after.animation_scales = [Some(0.5), Some(0.5), Some(0.5)];
        let changes = b.changes_to_restore(&info_after, &after).unwrap();
        assert_eq!(
            changes,
            vec![
                Change::Enable(Package::new("a.a").unwrap()),
                Change::Disable(Package::new("b.b").unwrap()),
                Change::Set(
                    Setting::WindowAnimationScale,
                    Some(Scale::new(1.0).unwrap())
                ),
                Change::Set(Setting::TransitionAnimationScale, None),
            ]
        );
        assert_eq!(b.missing(&after), ["gone.x"]);
        // Nothing to do when the TV is already in that state.
        assert_eq!(b.changes_to_restore(&info, &before).unwrap(), vec![]);
    }

    #[test]
    fn merge_keeps_the_oldest_state() {
        let tv = Tv::sample(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 30)));
        let info = sample_info();
        let pk = |disabled: &[&str]| Packages {
            all: set(&["a.a", "b.b"]),
            disabled: set(disabled),
            third_party: set(&[]),
        };
        // First run: a.a was enabled. Second run (after a.a was disabled): a.a and b.b.
        let first = Backup::capture("debloat", &tv, &info, &pk(&[]), &["a.a"], &[]);
        let second = Backup::capture("debloat", &tv, &info, &pk(&["a.a"]), &["a.a", "b.b"], &[]);
        let merged = merge(vec![first, second]).unwrap();
        assert!(merged.packages["a.a"], "the state before the first change");
        assert!(merged.packages["b.b"]);
        assert!(merge(Vec::new()).is_none());
    }

    #[test]
    fn tampered_backups_are_rejected() {
        let good = r#"{"format":1,"created":1,"action":"debloat","tv":{"name":null,"model":null,"product":null,"ip":"192.168.1.30"},"packages":{"a.b":true},"settings":{"window_animation_scale":0.5}}"#;
        let dir = std::env::temp_dir().join(format!("bravia-maxx-backup-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("b.json");
        fs::write(&path, good).unwrap();
        assert!(load(&path).is_ok());
        for bad in [
            good.replace("\"a.b\"", "\"a.b; reboot\""),
            good.replace("window_animation_scale", "adb_enabled"),
            good.replace("0.5}", "1e9}"),
            good.replace("\"format\":1", "\"format\":2"),
            good.replace("\"action\"", "\"extra\":1,\"action\""),
        ] {
            fs::write(&path, &bad).unwrap();
            assert!(load(&path).is_err(), "{bad}");
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn folder_names_cannot_escape() {
        assert_eq!(safe_name("../../etc"), "------etc");
        assert_eq!(safe_name("ABC/123"), "ABC-123");
        assert_eq!(safe_name("192.168.1.30"), "192-168-1-30");
        let dir = tv_dir(Some("../x"), "1.2.3.4").unwrap();
        assert!(dir.ends_with("backups/---x"));
        assert!(
            tv_dir(None, "1.2.3.4")
                .unwrap()
                .ends_with("backups/ip-1-2-3-4")
        );
    }

    #[test]
    fn formats_time() {
        assert_eq!(format_time(0), "1970-01-01 00:00 UTC");
        assert_eq!(format_time(1_797_015_900), "2026-12-11 19:05 UTC");
        assert_eq!(format_time(951_782_400), "2000-02-29 00:00 UTC");
    }
}
