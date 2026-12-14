//! What a TV reports about itself over ADB. Everything here only reads; nothing is changed.
//!
//! The TV's output is untrusted text: every value shown to the user goes through
//! [`discovery::clean`], and parsing never fails hard on unexpected output (the field is
//! just left empty).

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::adb::Shell;
use crate::changes::{Scale, Setting};
use crate::discovery::clean;

const CMD_GETPROP: &str = "getprop";
const CMD_MEMINFO: &str = "cat /proc/meminfo";
const CMD_DF: &str = "df -k /data";
const CMD_HOME: &str = "cmd package resolve-activity --brief -a android.intent.action.MAIN -c android.intent.category.HOME";
const CMD_ANIMATIONS: &str = "settings get global window_animation_scale; \
     settings get global transition_animation_scale; \
     settings get global animator_duration_scale";
const CMD_ALL: &str = "pm list packages";
const CMD_DISABLED: &str = "pm list packages -d";
const CMD_THIRD_PARTY: &str = "pm list packages -3";

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DeviceInfo {
    pub manufacturer: Option<String>,
    /// `ro.product.name`, e.g. `BRAVIA_ATV3_4K_EU`; profiles are matched on it.
    pub product: Option<String>,
    pub android: Option<String>,
    pub sdk: Option<u32>,
    pub build: Option<String>,
    pub security_patch: Option<String>,
    pub memory_total_kb: Option<u64>,
    pub memory_available_kb: Option<u64>,
    pub storage_total_kb: Option<u64>,
    pub storage_free_kb: Option<u64>,
    /// Package of the app that opens with the Home button.
    pub home_package: Option<String>,
    /// Window, transition and animator scales; each `None` means not set (the default, 1x).
    /// `None` as a whole when they could not be read: never guessed, because a backup made
    /// from a guess would put back a state the TV was never in.
    pub animation_scales: Option<[Option<f32>; 3]>,
    pub packages_enabled: Option<usize>,
    pub packages_disabled: Option<usize>,
    pub packages_third_party: Option<usize>,
    /// The package lists behind the counts; `None` if they could not be read.
    #[serde(skip)]
    pub packages: Option<Packages>,
    /// `ro.serialno`: only used to keep each TV's backups apart, never shown or printed.
    #[serde(skip)]
    pub serial: Option<String>,
}

impl DeviceInfo {
    /// An empty report, for tests.
    #[cfg(test)]
    pub fn sample() -> DeviceInfo {
        DeviceInfo {
            manufacturer: None,
            product: None,
            android: None,
            sdk: None,
            build: None,
            security_patch: None,
            memory_total_kb: None,
            memory_available_kb: None,
            storage_total_kb: None,
            storage_free_kb: None,
            home_package: None,
            animation_scales: Some([None; 3]),
            packages_enabled: None,
            packages_disabled: None,
            packages_third_party: None,
            packages: None,
            serial: None,
        }
    }

    /// Current value of a setting bravia-maxx can change: `None` when it is not set (Android's
    /// default), an error when the TV did not say.
    pub fn setting(&self, setting: Setting) -> Result<Option<Scale>> {
        let index = match setting {
            Setting::WindowAnimationScale => 0,
            Setting::TransitionAnimationScale => 1,
            Setting::AnimatorDurationScale => 2,
        };
        let scales = self
            .animation_scales
            .context("the animation settings could not be read")?;
        scales[index].map(Scale::new).transpose()
    }
}

/// Installed packages (for the TV's user 0).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Packages {
    pub all: BTreeSet<String>,
    pub disabled: BTreeSet<String>,
    pub third_party: BTreeSet<String>,
}

impl Packages {
    pub fn is_installed(&self, package: &str) -> bool {
        self.all.contains(package)
    }

    pub fn is_enabled(&self, package: &str) -> bool {
        self.is_installed(package) && !self.disabled.contains(package)
    }
}

/// Reads everything `doctor` shows. Only `getprop` is required; any other command that fails
/// leaves its fields empty.
pub fn collect(sh: &dyn Shell) -> Result<DeviceInfo> {
    let props = parse_getprop(
        &sh.run(CMD_GETPROP)
            .context("could not read the TV's properties")?,
    );
    let prop = |k: &str| props.get(k).filter(|v| !v.is_empty()).map(|v| clean(v));
    let meminfo = sh.run(CMD_MEMINFO).unwrap_or_default();
    let storage = sh.run(CMD_DF).ok().and_then(|t| parse_df(&t));
    let animation_scales = sh.run(CMD_ANIMATIONS).ok().and_then(|t| parse_scales(&t));
    let packages = read_packages(sh).ok();

    Ok(DeviceInfo {
        manufacturer: prop("ro.product.manufacturer"),
        product: prop("ro.product.name"),
        android: prop("ro.build.version.release"),
        sdk: props
            .get("ro.build.version.sdk")
            .and_then(|v| v.parse().ok()),
        build: prop("ro.build.id"),
        security_patch: prop("ro.build.version.security_patch"),
        memory_total_kb: parse_meminfo(&meminfo, "MemTotal"),
        memory_available_kb: parse_meminfo(&meminfo, "MemAvailable"),
        storage_total_kb: storage.map(|(total, _)| total),
        storage_free_kb: storage.map(|(_, free)| free),
        home_package: sh.run(CMD_HOME).ok().and_then(|t| parse_home(&t)),
        animation_scales,
        packages_enabled: packages
            .as_ref()
            .map(|p| p.all.iter().filter(|x| !p.disabled.contains(*x)).count()),
        packages_disabled: packages.as_ref().map(|p| p.disabled.len()),
        packages_third_party: packages.as_ref().map(|p| p.third_party.len()),
        packages,
        serial: prop("ro.serialno"),
    })
}

fn read_packages(sh: &dyn Shell) -> Result<Packages> {
    Ok(Packages {
        all: parse_packages(&sh.run(CMD_ALL)?),
        disabled: parse_packages(&sh.run(CMD_DISABLED)?),
        third_party: parse_packages(&sh.run(CMD_THIRD_PARTY)?),
    })
}

/// `[ro.build.version.release]: [9]` lines.
fn parse_getprop(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let (key, value) = line.split_once("]: [")?;
            let key = key.strip_prefix('[')?;
            let value = value.strip_suffix(']')?;
            Some((key.to_string(), value.to_string()))
        })
        .collect()
}

/// `MemTotal:        1993356 kB` → 1993356.
fn parse_meminfo(text: &str, key: &str) -> Option<u64> {
    text.lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// Total and available KiB from `df -k` (last line: filesystem, size, used, available, ...).
fn parse_df(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().rev().find(|l| !l.trim().is_empty())?;
    let cols: Vec<&str> = line.split_whitespace().collect();
    Some((cols.get(1)?.parse().ok()?, cols.get(3)?.parse().ok()?))
}

/// Package of the Home activity from `resolve-activity --brief` (its last line is
/// `package/.Activity`). Anything that does not look like a package name is ignored.
fn parse_home(text: &str) -> Option<String> {
    let line = text.lines().rev().map(str::trim).find(|l| !l.is_empty())?;
    let (package, _) = line.split_once('/')?;
    is_package_name(package).then(|| package.to_string())
}

/// Android package names: letters, digits, `_` and `.`, starting with a letter.
pub fn is_package_name(s: &str) -> bool {
    s.len() <= 255
        && s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
        && s.contains('.')
}

/// `0.5` → Some(0.5); `null` (never changed) → None.
/// The three lines of `CMD_ANIMATIONS`: each `null` (not set) or a scale from 0 to 10. Anything
/// else, or a line too many or too few, makes the whole answer unknown: the values are matched
/// by position, so one missing line would shift the others.
fn parse_scales(text: &str) -> Option<[Option<f32>; 3]> {
    let values = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|l| match l {
            "null" => Some(None),
            _ => l
                .parse::<f32>()
                .ok()
                .and_then(|v| Scale::new(v).ok())
                .map(|s| Some(s.get())),
        })
        .collect::<Option<Vec<_>>>()?;
    values.try_into().ok()
}

/// `package:com.example.app` lines; anything that is not a valid package name is ignored.
fn parse_packages(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("package:"))
        .filter(|p| is_package_name(p))
        .map(String::from)
        .collect()
}

/// Friendly name for well-known home screens.
pub fn launcher_name(package: &str) -> Option<&'static str> {
    Some(match package {
        "com.google.android.tvlauncher" => "Android TV Home",
        "com.google.android.apps.tv.launcherx" => "Google TV Home",
        "com.spocky.projengmenu" => "Projectivy Launcher",
        "dev.tvmaxxing.launcher" => "Maxx Launcher",
        "com.sony.dtv.tvlauncher" => "Sony TV Launcher",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    // Output captured from a KD-65AG8 (Android TV 9).
    const GETPROP: &str = "[ro.build.id]: [PTT1.190515.001.S54]\n\
        [ro.build.product]: [BRAVIA_ATV2]\n\
        [ro.build.version.release]: [9]\n\
        [ro.build.version.sdk]: [28]\n\
        [ro.build.version.security_patch]: [2022-01-05]\n\
        [ro.product.manufacturer]: [Sony]\n\
        [ro.product.model]: [BRAVIA 4K GB ATV3]\n\
        [ro.product.name]: [BRAVIA_ATV3_4K_EU]\n\
        [ro.empty]: []\n\
        not a property line\n";
    const MEMINFO: &str = "MemTotal:        1993356 kB\nMemFree:          100000 kB\n\
        MemAvailable:     239504 kB\n";
    const DF: &str = "Filesystem            1K-blocks    Used Available Use% Mounted on\n\
        /dev/block/mmcblk0p45   8559064 4875408   3225828  61% /data\n";
    const HOME: &str = "priority=0 preferredOrder=0 match=0x108000 specificIndex=-1 isDefault=true\n\
        com.spocky.projengmenu/.ui.home.MainActivity\n";

    #[test]
    fn parses_getprop() {
        let p = parse_getprop(GETPROP);
        assert_eq!(p["ro.product.name"], "BRAVIA_ATV3_4K_EU");
        assert_eq!(p["ro.build.version.sdk"], "28");
        assert_eq!(p["ro.empty"], "");
        assert_eq!(p.len(), 9);
    }

    #[test]
    fn parses_meminfo_df_and_home() {
        assert_eq!(parse_meminfo(MEMINFO, "MemTotal"), Some(1_993_356));
        assert_eq!(parse_meminfo(MEMINFO, "MemAvailable"), Some(239_504));
        assert_eq!(parse_meminfo(MEMINFO, "Missing"), None);
        assert_eq!(parse_df(DF), Some((8_559_064, 3_225_828)));
        assert_eq!(parse_df("garbage"), None);
        assert_eq!(parse_home(HOME).as_deref(), Some("com.spocky.projengmenu"));
        assert_eq!(parse_home("No activity found\n"), None);
        assert_eq!(parse_home("evil; rm -rf /x/.A\n"), None);
    }

    #[test]
    fn parses_scales_and_packages() {
        assert_eq!(
            parse_scales("0.5\nnull\n1\n"),
            Some([Some(0.5), None, Some(1.0)])
        );
        for bad in [
            "0.5\nnull\n",
            "0.5\n0.5\n0.5\n0.5\n",
            "NaN\n1\n1",
            "-1\n1\n1",
            "20\n1\n1",
            "",
        ] {
            assert_eq!(parse_scales(bad), None, "{bad:?}");
        }
        let p = parse_packages("package:a.b\npackage:c.d\n\nnoise\npackage:bad;rm\n");
        assert_eq!(p.into_iter().collect::<Vec<_>>(), ["a.b", "c.d"]);
    }

    #[test]
    fn package_names() {
        assert!(is_package_name("com.spocky.projengmenu"));
        assert!(is_package_name("tv.samba.ssm"));
        assert!(!is_package_name("nodots"));
        assert!(!is_package_name("com.evil;reboot"));
        assert!(!is_package_name(".com.x"));
        assert!(!is_package_name(""));
    }

    /// A fake TV that answers from a table and records what was asked.
    struct FakeTv {
        answers: HashMap<&'static str, &'static str>,
        asked: RefCell<Vec<String>>,
    }

    impl Shell for FakeTv {
        fn run(&self, cmd: &str) -> Result<String> {
            self.asked.borrow_mut().push(cmd.to_string());
            self.answers
                .get(cmd)
                .map(|s| (*s).to_string())
                .ok_or_else(|| anyhow::anyhow!("unknown command"))
        }
    }

    #[test]
    fn collects_from_a_tv_and_tolerates_failures() {
        let tv = FakeTv {
            answers: HashMap::from([
                (CMD_GETPROP, GETPROP),
                (CMD_MEMINFO, MEMINFO),
                (CMD_HOME, HOME),
                (CMD_ANIMATIONS, "0.5\n0.5\nnull\n"),
                (
                    CMD_ALL,
                    "package:tv.samba.ssm\npackage:com.sony.dtv.promos\npackage:a.b\n",
                ),
                (
                    CMD_DISABLED,
                    "package:tv.samba.ssm\npackage:com.sony.dtv.promos\n",
                ),
                (CMD_THIRD_PARTY, "package:a.b\n"),
            ]),
            asked: RefCell::default(),
        };
        let info = collect(&tv).unwrap();
        assert_eq!(info.product.as_deref(), Some("BRAVIA_ATV3_4K_EU"));
        assert_eq!(info.sdk, Some(28));
        assert_eq!(info.memory_available_kb, Some(239_504));
        assert_eq!(info.storage_total_kb, None); // df failed
        assert_eq!(info.home_package.as_deref(), Some("com.spocky.projengmenu"));
        assert_eq!(info.animation_scales, Some([Some(0.5), Some(0.5), None]));
        assert_eq!(info.packages_disabled, Some(2));
        assert_eq!(info.packages_enabled, Some(1));
        assert_eq!(info.packages_third_party, Some(1));
        let pk = info.packages.as_ref().unwrap();
        assert!(pk.is_installed("tv.samba.ssm") && !pk.is_enabled("tv.samba.ssm"));
        assert!(pk.is_enabled("a.b") && !pk.is_installed("x.y"));
        // Only read-only commands are ever sent.
        for cmd in tv.asked.borrow().iter() {
            let first = cmd.split_whitespace().next().unwrap();
            assert!(
                ["getprop", "cat", "df", "cmd", "settings", "pm"].contains(&first),
                "{cmd}"
            );
            assert!(
                !cmd.contains(" put ") && !cmd.contains("disable") && !cmd.contains("uninstall")
            );
        }
    }

    #[test]
    fn getprop_is_required() {
        let tv = FakeTv {
            answers: HashMap::new(),
            asked: RefCell::default(),
        };
        assert!(collect(&tv).is_err());
    }
}
