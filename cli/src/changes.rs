//! The only changes bravia-maxx ever makes on a TV, and how they are sent.
//!
//! Every change is one of four kinds, built from checked values only: package names that
//! match `[A-Za-z][A-Za-z0-9_.]*` and settings from a fixed list with a number in range. So the
//! shell commands can never carry anything else, even if a backup file was edited by hand.
//! Nothing here can uninstall an app.

use std::fmt;

use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::adb::Shell;
use crate::device;

/// Settings bravia-maxx may change (all in the `global` namespace).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[allow(clippy::enum_variant_names)] // they are Android's own setting names
pub enum Setting {
    WindowAnimationScale,
    TransitionAnimationScale,
    AnimatorDurationScale,
}

impl Setting {
    pub const ANIMATIONS: [Setting; 3] = [
        Setting::WindowAnimationScale,
        Setting::TransitionAnimationScale,
        Setting::AnimatorDurationScale,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Setting::WindowAnimationScale => "window_animation_scale",
            Setting::TransitionAnimationScale => "transition_animation_scale",
            Setting::AnimatorDurationScale => "animator_duration_scale",
        }
    }
}

/// An animation scale between 0 and 10 (Android's own range is 0 to 10).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "f32", into = "f32")]
pub struct Scale(f32);

impl Scale {
    pub fn new(value: f32) -> Result<Scale> {
        ensure!(
            value.is_finite() && (0.0..=10.0).contains(&value),
            "scale out of range: {value}"
        );
        Ok(Scale(value))
    }

    pub fn get(self) -> f32 {
        self.0
    }
}

impl TryFrom<f32> for Scale {
    type Error = anyhow::Error;
    fn try_from(value: f32) -> Result<Scale> {
        Scale::new(value)
    }
}

impl From<Scale> for f32 {
    fn from(s: Scale) -> f32 {
        s.0
    }
}

impl fmt::Display for Scale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A package name that is safe to put in a shell command.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Package(String);

impl Package {
    pub fn new(name: &str) -> Result<Package> {
        ensure!(
            device::is_package_name(name),
            "invalid package name: {name:?}"
        );
        Ok(Package(name.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Disable(Package),
    Enable(Package),
    /// Set a setting; `None` removes it, so Android uses its default again.
    Set(Setting, Option<Scale>),
}

impl Change {
    fn command(&self) -> String {
        match self {
            Change::Disable(p) => format!("pm disable-user --user 0 {}", p.as_str()),
            Change::Enable(p) => format!("pm enable --user 0 {}", p.as_str()),
            Change::Set(s, Some(v)) => format!("settings put global {} {v}", s.key()),
            Change::Set(s, None) => format!("settings delete global {}", s.key()),
        }
    }
}

/// Sends each change and returns those that failed, with the reason. Changes are independent:
/// one failure does not stop the rest, so the TV is never left half-way through one change.
pub fn apply(sh: &dyn Shell, changes: &[Change]) -> Vec<(Change, String)> {
    changes
        .iter()
        .filter_map(|change| match run(sh, change) {
            Ok(()) => None,
            Err(e) => Some((change.clone(), crate::discovery::clean(&format!("{e:#}")))),
        })
        .collect()
}

fn run(sh: &dyn Shell, change: &Change) -> Result<()> {
    let out = sh.run(&change.command())?;
    // `pm` prints "Package x new state: disabled-user" and still exits 0 on some errors.
    if matches!(change, Change::Disable(_) | Change::Enable(_)) && !out.contains("new state:") {
        bail!("unexpected answer: {}", out.trim());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Recorder {
        sent: RefCell<Vec<String>>,
        fail: &'static str,
    }

    impl Shell for Recorder {
        fn run(&self, cmd: &str) -> Result<String> {
            self.sent.borrow_mut().push(cmd.to_string());
            if !self.fail.is_empty() && cmd.contains(self.fail) {
                bail!("Error: boom")
            }
            let pkg = cmd.rsplit(' ').next().unwrap();
            Ok(if cmd.starts_with("pm") {
                format!("Package {pkg} new state: x\n")
            } else {
                String::new()
            })
        }
    }

    #[test]
    fn commands_are_exact() {
        let p = Package::new("tv.samba.ssm").unwrap();
        assert_eq!(
            Change::Disable(p.clone()).command(),
            "pm disable-user --user 0 tv.samba.ssm"
        );
        assert_eq!(
            Change::Enable(p).command(),
            "pm enable --user 0 tv.samba.ssm"
        );
        let half = Some(Scale::new(0.5).unwrap());
        assert_eq!(
            Change::Set(Setting::WindowAnimationScale, half).command(),
            "settings put global window_animation_scale 0.5"
        );
        assert_eq!(
            Change::Set(Setting::AnimatorDurationScale, None).command(),
            "settings delete global animator_duration_scale"
        );
    }

    #[test]
    fn rejects_unsafe_values() {
        assert!(Package::new("x; reboot").is_err());
        assert!(Package::new("$(reboot)").is_err());
        assert!(Scale::new(f32::NAN).is_err());
        assert!(Scale::new(-1.0).is_err());
        assert!(Scale::new(11.0).is_err());
        assert!(serde_json::from_str::<Scale>("99").is_err());
        assert!(serde_json::from_str::<Setting>("\"adb_enabled\"").is_err());
    }

    #[test]
    fn failures_do_not_stop_the_rest() {
        let tv = Recorder {
            sent: RefCell::default(),
            fail: "b.b",
        };
        let changes = ["a.a", "b.b", "c.c"].map(|p| Change::Disable(Package::new(p).unwrap()));
        let failed = apply(&tv, &changes);
        assert_eq!(tv.sent.borrow().len(), 3);
        assert_eq!(failed.len(), 1);
        assert_eq!(failed[0].0, changes[1]);
    }

    #[test]
    fn pm_answer_is_checked() {
        struct Silent;
        impl Shell for Silent {
            fn run(&self, _: &str) -> Result<String> {
                Ok("Error: java.lang.SecurityException\n".into())
            }
        }
        let change = Change::Disable(Package::new("a.b").unwrap());
        assert_eq!(apply(&Silent, &[change]).len(), 1);
    }
}
