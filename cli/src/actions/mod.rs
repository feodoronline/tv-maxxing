//! Commands that act on a connected TV, and what the ones that change it share.

pub mod apps;
pub mod debloat;
pub mod perf;
pub mod restore;

use std::fmt::Write;

use anyhow::Result;
use serde::Serialize;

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
            format!(
                "{} ({name}): {} → {}",
                t.label_animations,
                scale_text(lang, info.setting(*s).map(Scale::get)),
                scale_text(lang, value.map(Scale::get))
            )
        }
    }
}

#[derive(Debug, Serialize)]
pub struct Failure {
    pub change: String,
    pub reason: String,
}

/// Sends `changes`, reads the TV again and checks that each one took effect: a change the TV
/// accepted but did not apply is reported too.
pub fn apply_and_verify(s: &mut Session, lang: Lang, changes: &[Change]) -> Result<Vec<Failure>> {
    let before = s.info.clone();
    let list = changes.to_vec();
    let refused = s.with_shell(move |sh| changes::apply(sh, &list))?;
    s.reread()?;
    let packages = s.packages()?;

    let mut failures = Vec::new();
    for change in changes {
        let reason = if let Some((_, why)) = refused.iter().find(|(c, _)| c == change) {
            Some(why.clone())
        } else {
            let done = match change {
                Change::Disable(p) => !packages.is_enabled(p.as_str()),
                Change::Enable(p) => packages.is_enabled(p.as_str()),
                Change::Set(setting, value) => {
                    s.info.setting(*setting).map(Scale::get) == value.map(Scale::get)
                }
            };
            (!done).then(|| lang.texts().not_applied.to_string())
        };
        if let Some(reason) = reason {
            failures.push(Failure {
                change: describe(lang, change, &before),
                reason,
            });
        }
    }
    Ok(failures)
}

/// What happened, for people: the result line, any failures and how to undo it.
pub fn outcome(lang: Lang, done: &str, failures: &[Failure]) -> String {
    let t = lang.texts();
    let mut out = done.to_string();
    if !failures.is_empty() {
        let _ = write!(out, "\n\n{}", t.failed_heading);
        for f in failures {
            let _ = write!(out, "\n  {}: {}", f.change, f.reason);
        }
    }
    let _ = write!(out, "\n\n{}", t.undo_hint);
    out
}
