//! Backups: the state of everything a command is about to change, saved before changing it.
//!
//! `~/.config/bravia-maxx/backups/<tv>/<unix time>-<action>.json`, one folder per TV (from its
//! serial number). `restore` puts back the state of a backup. A backup file is local but it is
//! still checked when read: package names, setting names and values must be valid (see
//! `changes`), no protected package may appear, it must come from the same TV (serial number,
//! or product when the TV has none), and the folder name is built only from `[A-Za-z0-9-]`.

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
use crate::profile;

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
    /// Package → it was enabled. Only installed packages the action was going to change.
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
    /// `ro.serialno`, to tell two TVs of the same model apart. The folder is already named
    /// after it, so storing it here reveals nothing more.
    pub serial: Option<String>,
}

/// What `restore` would do to go back to a backup.
#[derive(Debug, PartialEq)]
pub struct RestorePlan {
    pub changes: Vec<Change>,
    /// Apps the backup says were disabled, left enabled so the TV keeps a home screen.
    pub kept_home: Vec<String>,
}

impl Backup {
    /// The current state of `packages` and `settings` on the TV. Packages that are not
    /// installed are left out: there is no state of theirs to put back. Fails if a setting
    /// could not be read.
    pub fn capture(
        action: &str,
        tv: &Tv,
        info: &DeviceInfo,
        installed: &Packages,
        packages: &[&str],
        settings: &[Setting],
    ) -> Result<Backup> {
        Ok(Backup {
            format: FORMAT,
            created: now(),
            action: action.to_string(),
            tv: BackupTv {
                name: tv.name.clone(),
                model: tv.model.clone().or_else(|| tv.cast_model.clone()),
                product: info.product.clone(),
                ip: tv.ip.to_string(),
                serial: info.serial.clone(),
            },
            packages: packages
                .iter()
                .filter(|p| installed.is_installed(p))
                .map(|p| ((*p).to_string(), installed.is_enabled(p)))
                .collect(),
            settings: settings
                .iter()
                .map(|s| Ok((*s, info.setting(*s)?)))
                .collect::<Result<_>>()?,
        })
    }

    /// Whether this backup was made on the TV described by `info`: same serial number, or,
    /// when neither has one, the same product.
    pub fn is_from(&self, info: &DeviceInfo) -> bool {
        match (&self.tv.serial, &info.serial) {
            (Some(a), Some(b)) => a == b,
            (None, None) => self.tv.product == info.product,
            _ => false,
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
            ensure!(
                !profile::is_protected(package),
                "{package} must never be disabled"
            );
        }
        // Settings and scales are checked by their types when the file is read.
        Ok(())
    }

    /// The changes that bring the TV from its current state back to this backup. The safety
    /// rules of `debloat` apply here too: a protected package is never disabled (`validate`
    /// rejects it), nor the current home screen, nor a launcher while no other one works.
    pub fn restore_plan(&self, info: &DeviceInfo, installed: &Packages) -> Result<RestorePlan> {
        let mut plan = RestorePlan {
            changes: Vec::new(),
            kept_home: Vec::new(),
        };
        for (package, was_enabled) in &self.packages {
            // An app that is gone now cannot be put back; it is reported, not touched.
            if !installed.is_installed(package) {
                continue;
            }
            let p = Package::new(package)?;
            match (*was_enabled, installed.is_enabled(package)) {
                (true, false) => plan.changes.push(Change::Enable(p)),
                (false, true)
                    if profile::needed_for_home(
                        package,
                        info.home_package.as_deref(),
                        installed,
                    ) =>
                {
                    plan.kept_home.push(package.clone());
                }
                (false, true) => plan.changes.push(Change::Disable(p)),
                _ => {}
            }
        }
        for (setting, value) in &self.settings {
            if info.setting(*setting)?.map(Scale::get) != value.map(Scale::get) {
                plan.changes.push(Change::Set(*setting, *value));
            }
        }
        Ok(plan)
    }

    /// Packages of the backup that are no longer installed.
    pub fn missing<'a>(&'a self, installed: &Packages) -> Vec<&'a str> {
        self.packages
            .keys()
            .filter(|p| !installed.is_installed(p))
            .map(String::as_str)
            .collect()
    }

    /// Saves it in the TV's folder and returns the path. Fails rather than overwrite. The file
    /// is written under a temporary name first, so a full disk never leaves a broken backup
    /// that would block `restore`.
    pub fn save(&self) -> Result<PathBuf> {
        let dir = tv_dir(self.tv.serial.as_deref(), &self.tv.ip)?;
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
        let temp = path.with_extension("json.tmp");
        let written = write_new(&temp, self)
            // A hard link fails if the name exists: never overwrite another backup.
            .and_then(|()| fs::hard_link(&temp, &path).with_context(|| path.display().to_string()));
        let _ = fs::remove_file(&temp);
        written?;
        Ok(path)
    }
}

fn write_new(path: &Path, backup: &Backup) -> Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .with_context(|| path.display().to_string())?;
    serde_json::to_writer_pretty(&mut file, backup)?;
    file.sync_all()?;
    Ok(())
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
    Ok(json_files(&tv_dir(serial, ip)?))
}

/// Backups of every TV, by folder and then oldest first. Reads only this computer.
pub fn list_all() -> Result<Vec<PathBuf>> {
    let Ok(entries) = fs::read_dir(config_dir()?.join("backups")) else {
        return Ok(Vec::new());
    };
    let mut dirs: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    Ok(dirs.iter().flat_map(|d| json_files(d)).collect())
}

fn json_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    files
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
        d.animation_scales = Some([Some(1.0), None, Some(0.5)]);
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
            &["a.a", "b.b", "c.c", "gone.x"],
            &Setting::ANIMATIONS,
        )
        .unwrap();
        assert!(b.packages["a.a"]);
        assert!(!b.packages["b.b"]);
        assert!(!b.packages.contains_key("gone.x"), "nothing to put back");
        assert_eq!(b.settings[&Setting::TransitionAnimationScale], None);
        assert_eq!(b.tv.serial.as_deref(), Some("ABC123"));

        // Later: a.a was disabled, b.b enabled, c.c uninstalled, the window scale changed.
        let after = Packages {
            all: set(&["a.a", "b.b"]),
            disabled: set(&["a.a"]),
            third_party: set(&[]),
        };
        let mut info_after = sample_info();
        info_after.animation_scales = Some([Some(0.5), Some(0.5), Some(0.5)]);
        let plan = b.restore_plan(&info_after, &after).unwrap();
        assert_eq!(
            plan.changes,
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
        assert_eq!(b.missing(&after), ["c.c"]);
        // Nothing to do when the TV is already in that state.
        assert_eq!(b.restore_plan(&info, &before).unwrap().changes, vec![]);
        // Settings that could not be read are never guessed.
        info_after.animation_scales = None;
        assert!(b.restore_plan(&info_after, &after).is_err());
        assert!(
            Backup::capture("perf", &tv, &info_after, &after, &[], &Setting::ANIMATIONS).is_err()
        );
    }

    #[test]
    fn restore_never_disables_the_home_screen() {
        let tv = Tv::sample(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 30)));
        let tvl = "com.google.android.tvlauncher";
        let mut info = sample_info();
        // Saved while Projectivy was home and the stock launcher was disabled.
        let old = Packages {
            all: set(&[tvl, "a.a"]),
            disabled: set(&[tvl, "a.a"]),
            third_party: set(&[]),
        };
        let b = Backup::capture("restore", &tv, &info, &old, &[tvl, "a.a"], &[]).unwrap();
        // Now Projectivy is gone and the stock launcher is the home screen again.
        info.home_package = Some(tvl.into());
        let now = Packages {
            all: set(&[tvl, "a.a"]),
            disabled: set(&[]),
            third_party: set(&[]),
        };
        let plan = b.restore_plan(&info, &now).unwrap();
        assert_eq!(
            plan.changes,
            vec![Change::Disable(Package::new("a.a").unwrap())]
        );
        assert_eq!(plan.kept_home, [tvl]);
    }

    #[test]
    fn backups_belong_to_one_tv() {
        let tv = Tv::sample(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 30)));
        let info = sample_info();
        let b = Backup::capture("debloat", &tv, &info, &Packages::default(), &[], &[]).unwrap();
        assert!(b.is_from(&info));
        // Same model, another TV.
        let mut other = sample_info();
        other.serial = Some("XYZ".into());
        assert!(!b.is_from(&other));
        // No serial on either side: the product decides.
        let mut no_serial = sample_info();
        no_serial.serial = None;
        let nb =
            Backup::capture("debloat", &tv, &no_serial, &Packages::default(), &[], &[]).unwrap();
        assert!(nb.is_from(&no_serial));
        assert!(!nb.is_from(&info));
        no_serial.product = Some("BRAVIA_2015".into());
        assert!(!nb.is_from(&no_serial));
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
        let first = Backup::capture("debloat", &tv, &info, &pk(&[]), &["a.a"], &[]).unwrap();
        let second =
            Backup::capture("debloat", &tv, &info, &pk(&["a.a"]), &["a.a", "b.b"], &[]).unwrap();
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
            good.replace("\"a.b\"", "\"com.android.shell\""),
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
