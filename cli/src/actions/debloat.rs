//! `bravia-maxx debloat`: shows which apps would be disabled, grouped by category, with the
//! reason for each. In this version it only shows the plan; applying it (with a backup and
//! confirmation) comes with `restore` in phase C3.

use std::fmt::Write;

use serde::Serialize;

use crate::discovery::Tv;
use crate::i18n::Lang;
use crate::profile::{App, Category, Plan, Selection, SelectionSummary};
use crate::report::cell;

#[derive(Serialize)]
pub struct PlanReport<'a> {
    pub tv: &'a Tv,
    pub profile: SelectionSummary<'a>,
    pub plan: &'a Plan<'a>,
    /// Always true in this version: nothing is changed on the TV.
    pub dry_run: bool,
}

pub fn render(lang: Lang, who: &str, profiles: &Selection, plan: &Plan) -> String {
    let t = lang.texts();
    let mut out = lang.plan_title(who, &lang.profile_desc(profiles));
    out.push('\n');
    if profiles.model.is_none() {
        let _ = writeln!(out, "{}", t.no_model_profile);
    }

    let line = |out: &mut String, app: &App| {
        let _ = writeln!(
            out,
            "    {:<40} {}",
            cell(&app.package, 40),
            app.reason.get(lang)
        );
    };
    if plan.is_empty() {
        // "Everything is already done" is only true when nothing was held back either.
        let nothing = if plan.caution.is_empty() && plan.kept_home.is_empty() {
            t.plan_nothing
        } else {
            t.plan_none
        };
        let _ = writeln!(out, "\n{nothing}");
    } else {
        let _ = writeln!(out, "\n{} ({}):", t.plan_disable, plan.disable.len());
        for category in Category::ALL {
            let apps: Vec<&&App> = plan
                .disable
                .iter()
                .filter(|a| a.category == category)
                .collect();
            if apps.is_empty() {
                continue;
            }
            let _ = writeln!(out, "  {}", capitalize(lang.category(category)));
            for app in apps {
                line(&mut out, app);
            }
        }
    }
    if !plan.caution.is_empty() {
        let _ = writeln!(out, "\n{}", t.plan_caution);
        for app in &plan.caution {
            line(&mut out, app);
        }
    }
    if !plan.kept_home.is_empty() {
        let _ = writeln!(out, "\n{}", t.plan_kept);
        for app in &plan.kept_home {
            line(&mut out, app);
        }
    }
    let _ = writeln!(
        out,
        "\n{}",
        lang.plan_counts(plan.already_disabled, plan.not_installed)
    );
    let _ = write!(out, "\n{}", t.plan_preview_only);
    out
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Packages;
    use crate::profile;

    fn set(v: &[&str]) -> std::collections::BTreeSet<String> {
        v.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn renders_groups_caution_and_kept_home() {
        let sel = profile::select(Some("BRAVIA_ATV3_4K_EU"), Some("9"), None).unwrap();
        let pk = Packages {
            all: set(&[
                "tv.samba.ssm",
                "com.sony.dtv.promos",
                "com.sony.dtv.youview",
                "com.google.android.tvlauncher",
            ]),
            disabled: set(&["com.sony.dtv.promos"]),
            third_party: set(&[]),
        };
        let plan = profile::plan(
            &sel.apps,
            &pk,
            Some("com.google.android.tvlauncher"),
            None,
            false,
        );
        let text = render(Lang::En, "KD-65AG8 (192.168.1.30)", &sel, &plan);

        assert!(
            text.starts_with("Plan for KD-65AG8 (192.168.1.30)"),
            "{text}"
        );
        assert!(
            text.contains("To disable (1):\n  Tracking\n    tv.samba.ssm"),
            "{text}"
        );
        assert!(text.contains("--include-caution") && text.contains("com.sony.dtv.youview"));
        assert!(text.contains("com.google.android.tvlauncher"));
        assert!(text.contains("Already disabled: 1"));
        assert!(text.ends_with(Lang::En.texts().plan_preview_only));

        let ru = render(Lang::Ru, "KD-65AG8", &sel, &plan);
        assert!(ru.contains("Слежка") && ru.contains("распознаёт"));
    }

    #[test]
    fn nothing_to_disable_but_something_held_back() {
        let sel = profile::select(None, None, None).unwrap();
        let pk = Packages {
            all: set(&["com.google.android.tvlauncher"]),
            disabled: set(&[]),
            third_party: set(&[]),
        };
        let only = profile::Categories(vec![Category::Launcher]);
        let plan = profile::plan(
            &sel.apps,
            &pk,
            Some("com.google.android.tvlauncher"),
            Some(&only),
            true,
        );
        let text = render(Lang::En, "TV", &sel, &plan);
        assert!(text.contains("\nNothing to disable.\n"), "{text}");
        assert!(!text.contains(Lang::En.texts().plan_nothing));
    }

    #[test]
    fn nothing_to_do() {
        let sel = profile::select(None, None, None).unwrap();
        let pk = Packages {
            all: set(&["tv.samba.ssm"]),
            disabled: set(&["tv.samba.ssm"]),
            third_party: set(&[]),
        };
        let plan = profile::plan(&sel.apps, &pk, None, None, false);
        let text = render(Lang::Es, "TV", &sel, &plan);
        assert!(text.contains(Lang::Es.texts().plan_nothing));
        assert!(text.contains(Lang::Es.texts().no_model_profile));
    }
}
