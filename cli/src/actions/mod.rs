//! Commands that act on a connected TV, and what the ones that change it share: save a backup,
//! apply, read the TV again to check each change, and report. The exit code is 1 when any
//! change failed or the connection broke half-way.

pub mod apps;
pub mod debloat;
pub mod perf;
pub mod restore;

use std::fmt::{self, Write};

use anyhow::{Context, Result};
use serde::Serialize;

use crate::backup::Backup;
use crate::changes::{self, Change, Scale, Setting};
use crate::device::DeviceInfo;
use crate::i18n::Lang;
use crate::report::scale_text;
use crate::session::Session;

/// "disable tv.samba.ssm", "Animations (windows): 1x (default) → 0.5x".
pub fn describe(lang: Lang, change: &Change, info: &DeviceInfo) -> String {
    let t = lang.texts();
    match change {
        Change::Disable(p) => format!("{} {}", t.verb_disable, p.as_str()),
        Change::Enable(p) => format!("{} {}", t.verb_enable, p.as_str()),
        Change::Set(s, value) => {
            let name = match s {
                Setting::WindowAnimationScale => t.anim_window,
                Setting::TransitionAnimationScale => t.anim_transition,
                Setting::AnimatorDurationScale => t.anim_animator,
            };
            let from = info.setting(*s).map_or_else(
                |_| "?".to_string(),
                |now| scale_text(lang, now.map(Scale::get)),
            );
            format!(
                "{} ({name}): {from} → {}",
                t.label_animations,
                scale_text(lang, value.map(Scale::get))
            )
        }
    }
}

/// A change in `--json` output: the same in every language.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ChangeJson {
    Disable {
        package: String,
    },
    Enable {
        package: String,
    },
    /// `from` and `to` are `null` when the setting is not set (Android's default, 1x).
    Set {
        setting: Setting,
        from: Option<f32>,
        to: Option<f32>,
    },
}

impl ChangeJson {
    pub fn new(change: &Change, info: &DeviceInfo) -> ChangeJson {
        match change {
            Change::Disable(p) => ChangeJson::Disable {
                package: p.as_str().to_string(),
            },
            Change::Enable(p) => ChangeJson::Enable {
                package: p.as_str().to_string(),
            },
            Change::Set(s, value) => ChangeJson::Set {
                setting: *s,
                from: info.setting(*s).ok().flatten().map(Scale::get),
                to: value.map(Scale::get),
            },
        }
    }

    pub fn list(changes: &[Change], info: &DeviceInfo) -> Vec<ChangeJson> {
        changes.iter().map(|c| ChangeJson::new(c, info)).collect()
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Failure {
    pub change: ChangeJson,
    /// `refused`: the TV answered with an error. `not_applied`: it accepted the change, but
    /// reading the TV again shows it was not made.
    pub code: &'static str,
    /// What the TV answered (`refused` only), untranslated.
    pub detail: Option<String>,
    /// The change, described for people.
    #[serde(skip)]
    text: String,
}

/// An error whose explanation was already printed: `main` only sets the exit code.
#[derive(Debug)]
pub struct AlreadyReported;

impl fmt::Display for AlreadyReported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("already reported")
    }
}

impl std::error::Error for AlreadyReported {}

pub struct Applied {
    /// Where the backup was saved.
    pub backup: String,
    pub failed: Vec<Failure>,
    /// The connection broke while changing the TV, so some changes may have been made.
    pub error: Option<anyhow::Error>,
}

impl Applied {
    pub fn error_text(&self) -> Option<String> {
        self.error.as_ref().map(|e| format!("{e:#}"))
    }
}

/// Saves `backup` (if that fails, nothing is changed and this returns the error), sends
/// `changes`, reads the TV again and checks that each one took effect: a change the TV
/// accepted but did not apply is a failure too.
pub fn save_and_apply(
    s: &mut Session,
    lang: Lang,
    json: bool,
    backup: &Backup,
    changes: &[Change],
) -> Result<Applied> {
    let saved = backup
        .save()
        .context(lang.texts().err_backup)?
        .display()
        .to_string();
    if !json {
        eprintln!("{}", lang.backup_saved(&saved));
    }
    let (failed, error) = match apply_and_verify(s, lang, changes) {
        Ok(failed) => (failed, None),
        Err(e) => (Vec::new(), Some(e)),
    };
    Ok(Applied {
        backup: saved,
        failed,
        error,
    })
}

fn apply_and_verify(s: &mut Session, lang: Lang, changes: &[Change]) -> Result<Vec<Failure>> {
    let before = s.info.clone();
    let list = changes.to_vec();
    let refused = s.with_shell(move |sh| changes::apply(sh, &list))?;
    s.reread()?;
    let packages = s.packages()?;

    let mut failures = Vec::new();
    for change in changes {
        let (code, detail) = if let Some((_, why)) = refused.iter().find(|(c, _)| c == change) {
            ("refused", Some(why.clone()))
        } else {
            let done = match change {
                Change::Disable(p) => !packages.is_enabled(p.as_str()),
                Change::Enable(p) => packages.is_enabled(p.as_str()),
                // A setting that cannot be read now is not counted as done.
                Change::Set(setting, value) => s
                    .info
                    .setting(*setting)
                    .is_ok_and(|now| now.map(Scale::get) == value.map(Scale::get)),
            };
            if done {
                continue;
            }
            ("not_applied", None)
        };
        failures.push(Failure {
            change: ChangeJson::new(change, &before),
            code,
            detail,
            text: describe(lang, change, &before),
        });
    }
    Ok(failures)
}

/// Prints the outcome for people (not with `--json`, whose report the caller printed) and
/// returns the exit status: an error when the connection broke half-way, with the backup and
/// how to undo it, or when a change failed.
pub fn finish(lang: Lang, json: bool, done: &str, undo: &str, applied: Applied) -> Result<()> {
    if let Some(e) = applied.error {
        return Err(e.context(lang.interrupted(&applied.backup, undo)));
    }
    if !json {
        println!("\n{}", outcome(lang, done, &applied.failed, undo));
    }
    if applied.failed.is_empty() {
        Ok(())
    } else {
        Err(AlreadyReported.into())
    }
}

/// What happened, for people: the result line, any failures and how to undo it.
fn outcome(lang: Lang, done: &str, failures: &[Failure], undo: &str) -> String {
    let t = lang.texts();
    let mut out = done.to_string();
    if !failures.is_empty() {
        let _ = write!(out, "\n\n{}", t.failed_heading);
        for f in failures {
            let why = f.detail.as_deref().unwrap_or(t.not_applied);
            let _ = write!(out, "\n  {}: {why}", f.text);
        }
    }
    let _ = write!(out, "\n\n{}", lang.undo_hint(undo));
    out
}

/// How to undo a `debloat` or `perf`.
pub const UNDO: &str = "bravia-maxx restore";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::changes::Package;

    #[test]
    fn json_changes_are_structured_and_untranslated() {
        let mut info = DeviceInfo::sample();
        info.animation_scales = Some([Some(0.5), None, None]);
        let changes = [
            Change::Disable(Package::new("a.b").unwrap()),
            Change::Set(
                Setting::WindowAnimationScale,
                Some(Scale::new(1.0).unwrap()),
            ),
            Change::Set(Setting::TransitionAnimationScale, None),
        ];
        let json = serde_json::to_string(&ChangeJson::list(&changes, &info)).unwrap();
        assert_eq!(
            json,
            r#"[{"kind":"disable","package":"a.b"},{"kind":"set","setting":"window_animation_scale","from":0.5,"to":1.0},{"kind":"set","setting":"transition_animation_scale","from":null,"to":null}]"#
        );
    }

    #[test]
    fn outcome_lists_failures_and_how_to_undo() {
        let info = DeviceInfo::sample();
        let change = Change::Disable(Package::new("a.b").unwrap());
        let failure = |detail: Option<&str>| Failure {
            change: ChangeJson::new(&change, &info),
            code: "refused",
            detail: detail.map(String::from),
            text: describe(Lang::En, &change, &info),
        };
        let text = outcome(
            Lang::En,
            "Done.",
            &[failure(Some("Error: boom")), failure(None)],
            UNDO,
        );
        assert!(text.contains("disable a.b: Error: boom"), "{text}");
        assert!(text.contains(&format!("disable a.b: {}", Lang::En.texts().not_applied)));
        assert!(text.ends_with(&Lang::En.undo_hint(UNDO)));
    }
}
