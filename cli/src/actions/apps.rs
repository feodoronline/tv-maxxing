//! `bravia-maxx apps`: the apps of the TV with what the profile says about them.

use std::fmt::Write;

use serde::Serialize;

use crate::device::Packages;
use crate::discovery::Tv;
use crate::i18n::Lang;
use crate::profile::{App, Category, Reason, Risk, Selection, SelectionSummary};
use crate::report::cell;

#[derive(Serialize)]
pub struct AppRow<'a> {
    pub package: &'a str,
    pub enabled: bool,
    pub third_party: bool,
    pub category: Option<Category>,
    pub risk: Option<Risk>,
    pub reason: Option<&'a Reason>,
}

#[derive(Serialize)]
pub struct AppsReport<'a> {
    pub tv: &'a Tv,
    pub profile: SelectionSummary<'a>,
    /// Every installed app: those in the profile first, in profile order.
    pub apps: Vec<AppRow<'a>>,
    /// Apps of the profile that this TV does not have.
    pub not_installed: Vec<&'a str>,
}

pub fn build<'a>(tv: &'a Tv, profiles: &'a Selection, packages: &'a Packages) -> AppsReport<'a> {
    let row = |package: &'a str, app: Option<&'a App>| AppRow {
        package,
        enabled: packages.is_enabled(package),
        third_party: packages.third_party.contains(package),
        category: app.map(|a| a.category),
        risk: app.map(|a| a.risk),
        reason: app.map(|a| &a.reason),
    };
    let mut apps: Vec<AppRow> = profiles
        .apps
        .iter()
        .filter(|a| packages.is_installed(&a.package))
        .map(|a| row(&a.package, Some(a)))
        .collect();
    let in_profile = |p: &str| profiles.apps.iter().any(|a| a.package == p);
    apps.extend(
        packages
            .all
            .iter()
            .filter(|p| !in_profile(p))
            .map(|p| row(p, None)),
    );
    let not_installed = profiles
        .apps
        .iter()
        .filter(|a| !packages.is_installed(&a.package))
        .map(|a| a.package.as_str())
        .collect();
    AppsReport {
        tv,
        profile: profiles.summary(),
        apps,
        not_installed,
    }
}

pub fn render(
    lang: Lang,
    who: &str,
    profiles: &Selection,
    report: &AppsReport,
    all: bool,
) -> String {
    let t = lang.texts();
    let mut out = format!(
        "{who} · {}: {}\n",
        t.label_profile,
        lang.profile_desc(profiles)
    );
    if profiles.model.is_none() {
        let _ = writeln!(out, "{}", t.no_model_profile);
    }
    let _ = writeln!(
        out,
        "\n{:<44} {:<14} {:<14} {}",
        t.col_package, t.col_state, t.col_category, t.col_risk
    );

    let state = |enabled: bool| {
        if enabled {
            t.state_enabled
        } else {
            t.state_disabled
        }
    };
    let (listed, others): (Vec<&AppRow>, Vec<&AppRow>) =
        report.apps.iter().partition(|r| r.category.is_some());
    for r in &listed {
        let risk = match r.risk {
            Some(Risk::Caution) => t.risk_caution,
            _ => t.risk_safe,
        };
        let _ = writeln!(
            out,
            "{:<44} {:<14} {:<14} {risk}",
            cell(r.package, 44),
            state(r.enabled),
            r.category.map_or("-", |c| lang.category(c)),
        );
        if let Some(reason) = r.reason {
            let _ = writeln!(out, "    {}", reason.get(lang));
        }
    }

    if all {
        let _ = writeln!(out, "\n{}", t.other_apps);
        for r in &others {
            let mine = if r.third_party { t.yours } else { "" };
            let _ = writeln!(
                out,
                "{:<44} {:<14} {mine}",
                cell(r.package, 44),
                state(r.enabled)
            );
        }
    } else if !others.is_empty() {
        let _ = writeln!(out, "\n{}", lang.others_hidden(others.len()));
    }
    if !report.not_installed.is_empty() {
        let _ = writeln!(
            out,
            "{}",
            lang.not_installed_count(report.not_installed.len())
        );
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile;
    use std::net::{IpAddr, Ipv4Addr};

    fn sample() -> (Tv, Selection, Packages) {
        let tv = Tv::sample(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 30)));
        let sel = profile::select(Some("BRAVIA_ATV3_4K_EU"), Some("9"), None).unwrap();
        let set = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect();
        let pk = Packages {
            all: set(&[
                "tv.samba.ssm",
                "com.sony.dtv.promos",
                "com.netflix.ninja",
                "com.android.x",
            ]),
            disabled: set(&["tv.samba.ssm"]),
            third_party: set(&["com.netflix.ninja"]),
        };
        (tv, sel, pk)
    }

    #[test]
    fn lists_profile_apps_first_and_hides_the_rest() {
        let (tv, sel, pk) = sample();
        let report = build(&tv, &sel, &pk);
        assert_eq!(report.apps[0].package, "tv.samba.ssm");
        assert!(!report.apps[0].enabled);
        assert_eq!(report.apps.len(), 4);
        assert_eq!(report.not_installed.len(), sel.apps.len() - 2);

        let text = render(Lang::Es, "KD-65AG8", &sel, &report, false);
        assert!(text.contains("tv.samba.ssm"));
        assert!(text.contains("desactivada") && text.contains("rastreo"));
        assert!(text.contains("Samba TV: reconoce"));
        assert!(!text.contains("com.netflix.ninja"));
        assert!(text.contains("--all"));

        let all = render(Lang::En, "KD-65AG8", &sel, &report, true);
        assert!(all.contains("com.netflix.ninja") && all.contains("installed by you"));
    }

    #[test]
    fn json_is_not_translated() {
        let (tv, sel, pk) = sample();
        let json = serde_json::to_string(&build(&tv, &sel, &pk)).unwrap();
        assert!(json.contains("\"category\":\"tracking\"") && json.contains("\"risk\":\"safe\""));
        assert!(json.contains("\"model\":\"atv3-4k\""));
    }
}
