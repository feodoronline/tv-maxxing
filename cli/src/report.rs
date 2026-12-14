//! The `doctor` report, as text for people or JSON for scripts and AI agents.

use std::fmt::Write;

use serde::Serialize;

use crate::device::{self, DeviceInfo};
use crate::discovery::Tv;
use crate::i18n::Lang;
use crate::profile::{self, Selection, SelectionSummary};

const UNKNOWN: &str = "-";

#[derive(Serialize)]
pub struct Report<'a> {
    pub tv: &'a Tv,
    pub device: &'a DeviceInfo,
    pub profile: SelectionSummary<'a>,
    /// Tracking and ads apps of the profile that are still enabled (`None`: unknown).
    pub tracking_active: Option<Vec<&'a str>>,
}

impl<'a> Report<'a> {
    pub fn new(tv: &'a Tv, device: &'a DeviceInfo, profiles: &'a Selection) -> Self {
        let tracking_active = device.packages.as_ref().map(|pk| {
            profile::active_tracking(&profiles.apps, pk)
                .into_iter()
                .map(|a| a.package.as_str())
                .collect()
        });
        Report {
            tv,
            device,
            profile: profiles.summary(),
            tracking_active,
        }
    }
}

/// Fits a value into a table column, marking it with "…" when it is cut.
/// The full value is still available with --json.
pub fn cell(s: &str, width: usize) -> String {
    if s.chars().count() <= width {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(width.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

/// Name to show for a TV: its friendly name, else its model, else its address.
pub fn tv_label(tv: &Tv) -> String {
    tv.name
        .clone()
        .or_else(|| tv.model.clone())
        .or_else(|| tv.cast_model.clone())
        .unwrap_or_else(|| tv.ip.to_string())
}

pub fn render(lang: Lang, report: &Report, profiles: &Selection) -> String {
    let t = lang.texts();
    let (tv, d) = (report.tv, report.device);
    let rows = [
        (t.label_model, model(tv, d)),
        (t.label_android, android(lang, d)),
        (
            t.label_patch,
            d.security_patch.clone().unwrap_or_else(|| UNKNOWN.into()),
        ),
        (
            t.label_memory,
            space(lang, d.memory_available_kb, d.memory_total_kb),
        ),
        (
            t.label_storage,
            space(lang, d.storage_free_kb, d.storage_total_kb),
        ),
        (t.label_home, home(d)),
        (
            t.label_animations,
            d.animation_scales
                .map_or_else(|| UNKNOWN.into(), |s| animations(lang, s)),
        ),
        (t.label_apps, apps(lang, d)),
        (t.label_profile, lang.profile_desc(profiles)),
        (
            t.label_tracking,
            tracking(lang, report.tracking_active.as_deref()),
        ),
    ];
    let width = rows
        .iter()
        .map(|(label, _)| label.chars().count())
        .max()
        .unwrap_or(0)
        + 2;

    let mut out = format!("{} · {}\n", tv_label(tv), tv.ip);
    for (label, value) in rows {
        let pad = width - label.chars().count();
        let _ = writeln!(out, "  {label}{}{value}", " ".repeat(pad));
    }
    out.push('\n');
    out.push_str(t.nothing_changed);
    out
}

fn model(tv: &Tv, d: &DeviceInfo) -> String {
    let name = tv.model.as_deref().or(tv.cast_model.as_deref());
    let mut parts: Vec<String> = Vec::new();
    if let Some(m) = &d.manufacturer {
        // Avoid "Sony Sony ..." when the model already starts with the brand.
        if !name.is_some_and(|n| n.to_lowercase().starts_with(&m.to_lowercase())) {
            parts.push(m.clone());
        }
    }
    if let Some(n) = name {
        parts.push(n.to_string());
    }
    if let Some(p) = &d.product {
        parts.push(format!("({p})"));
    }
    if parts.is_empty() {
        UNKNOWN.into()
    } else {
        parts.join(" ")
    }
}

fn android(lang: Lang, d: &DeviceInfo) -> String {
    let mut s = d.android.clone().unwrap_or_else(|| UNKNOWN.into());
    if let Some(sdk) = d.sdk {
        let _ = write!(s, " (API {sdk})");
    }
    if let Some(build) = &d.build {
        let _ = write!(s, ", {} {build}", lang.texts().build_word);
    }
    s
}

#[allow(clippy::cast_precision_loss)] // KiB counts of a TV fit easily in an f64
fn gb(lang: Lang, kib: u64) -> String {
    let gb = kib as f64 / 1024.0 / 1024.0;
    format!("{} {}", lang.decimal(gb, 1), lang.texts().gb)
}

fn space(lang: Lang, free: Option<u64>, total: Option<u64>) -> String {
    match (free, total) {
        (Some(free), Some(total)) => lang.free_of(&gb(lang, free), &gb(lang, total)),
        _ => UNKNOWN.into(),
    }
}

fn home(d: &DeviceInfo) -> String {
    match d.home_package.as_deref() {
        Some(pkg) => match device::launcher_name(pkg) {
            Some(name) => format!("{name} ({pkg})"),
            None => pkg.to_string(),
        },
        None => UNKNOWN.into(),
    }
}

fn animations(lang: Lang, scales: [Option<f32>; 3]) -> String {
    let t = lang.texts();
    let value = |s: Option<f32>| scale_text(lang, Some(s.unwrap_or(1.0)));
    if scales.iter().all(Option::is_none) {
        return format!("1x ({})", t.default_word);
    }
    if scales.iter().all(|s| *s == scales[0]) {
        return value(scales[0]);
    }
    format!(
        "{} {}, {} {}, {} {}",
        t.anim_window,
        value(scales[0]),
        t.anim_transition,
        value(scales[1]),
        t.anim_animator,
        value(scales[2])
    )
}

fn tracking(lang: Lang, active: Option<&[&str]>) -> String {
    const SHOWN: usize = 3;
    match active {
        None => UNKNOWN.into(),
        Some([]) => lang.texts().none_active.into(),
        Some(list) => {
            let mut names = list
                .iter()
                .take(SHOWN)
                .copied()
                .collect::<Vec<_>>()
                .join(", ");
            if list.len() > SHOWN {
                names.push_str(", …");
            }
            lang.active_apps(list.len(), &names)
        }
    }
}

/// "0.5x", "1x (default)" when not set. `{}` prints 0.5 as "0.5", 1.0 as "1", 0.0 as "0".
pub fn scale_text(lang: Lang, scale: Option<f32>) -> String {
    match scale {
        None => format!("1x ({})", lang.texts().default_word),
        Some(v) => {
            let text = format!("{v}x");
            if lang == Lang::En {
                text
            } else {
                text.replace('.', ",")
            }
        }
    }
}

fn apps(lang: Lang, d: &DeviceInfo) -> String {
    let n = |v: Option<usize>| v.map_or_else(|| UNKNOWN.to_string(), |v| v.to_string());
    lang.apps_summary(
        &n(d.packages_enabled),
        &n(d.packages_disabled),
        &n(d.packages_third_party),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    fn sample() -> (Tv, DeviceInfo, Selection) {
        let mut tv = Tv::sample(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 30)));
        tv.name = Some("KD-65AG8".into());
        tv.model = Some("KD-65AG8".into());
        let d = DeviceInfo {
            manufacturer: Some("Sony".into()),
            product: Some("BRAVIA_ATV3_4K_EU".into()),
            android: Some("9".into()),
            sdk: Some(28),
            build: Some("PTT1.190515.001.S54".into()),
            security_patch: Some("2022-01-05".into()),
            memory_total_kb: Some(1_993_356),
            memory_available_kb: Some(239_504),
            storage_total_kb: Some(8_559_064),
            storage_free_kb: Some(3_225_828),
            home_package: Some("com.spocky.projengmenu".into()),
            animation_scales: Some([Some(0.5), Some(0.5), Some(0.5)]),
            packages_enabled: Some(175),
            packages_disabled: Some(20),
            packages_third_party: Some(17),
            packages: Some(device::Packages {
                all: [
                    "tv.samba.ssm",
                    "com.sony.dtv.promos",
                    "com.google.android.feedback",
                ]
                .map(String::from)
                .into(),
                disabled: ["com.google.android.feedback".to_string()].into(),
                third_party: std::collections::BTreeSet::new(),
            }),
            serial: None,
        };
        let sel = profile::select(d.product.as_deref(), d.android.as_deref(), None).unwrap();
        (tv, d, sel)
    }

    fn text(lang: Lang, tv: &Tv, d: &DeviceInfo, sel: &Selection) -> String {
        render(lang, &Report::new(tv, d, sel), sel)
    }

    #[test]
    fn renders_a_full_report() {
        let (tv, d, sel) = sample();
        let text = text(Lang::En, &tv, &d, &sel);
        assert!(text.starts_with("KD-65AG8 · 192.168.1.30\n"));
        assert!(text.contains("Sony KD-65AG8 (BRAVIA_ATV3_4K_EU)"));
        assert!(text.contains("9 (API 28), build PTT1.190515.001.S54"));
        assert!(text.contains("0.2 GB free of 1.9 GB"));
        assert!(text.contains("Projectivy Launcher (com.spocky.projengmenu)"));
        assert!(text.contains("  Animations      0.5x\n"));
        assert!(text.contains("175 enabled, 20 disabled, 17 installed by you"));
        assert!(text.contains("Profile         atv3-4k (tested on KD-65AG8)\n"));
        assert!(text.contains("Tracking/ads    2 active: tv.samba.ssm, com.sony.dtv.promos\n"));
        assert!(text.ends_with("Nothing was changed on the TV."));

        let es = super::tests::text(Lang::Es, &tv, &d, &sel);
        assert!(es.contains("0,2 GB libres de 1,9 GB") && es.contains("0,5x"));
        let ru = super::tests::text(Lang::Ru, &tv, &d, &sel);
        assert!(ru.contains("свободно 3,1 ГБ из 8,2 ГБ"));
    }

    #[test]
    fn tracking_line_and_json() {
        let (tv, mut d, sel) = sample();
        d.packages
            .as_mut()
            .unwrap()
            .disabled
            .extend(["tv.samba.ssm".into(), "com.sony.dtv.promos".into()]);
        let report = Report::new(&tv, &d, &sel);
        assert_eq!(report.tracking_active.as_deref(), Some(&[][..]));
        assert!(render(Lang::Es, &report, &sel).contains("ninguna activa"));
        let json = serde_json::to_string(&report).unwrap();
        assert!(json.contains("\"tracking_active\":[]") && json.contains("\"model\":\"atv3-4k\""));
        assert!(
            !json.contains("\"packages\":"),
            "package lists stay out of doctor's JSON"
        );
    }

    #[test]
    fn animation_scales() {
        assert_eq!(animations(Lang::En, [None, None, None]), "1x (default)");
        assert_eq!(
            animations(Lang::En, [Some(1.0), Some(1.0), Some(1.0)]),
            "1x"
        );
        assert_eq!(
            animations(Lang::Ru, [Some(0.0), Some(0.0), Some(0.0)]),
            "0x"
        );
        assert_eq!(
            animations(Lang::Ru, [Some(1.5), Some(1.5), Some(1.5)]),
            "1,5x"
        );
        assert_eq!(
            animations(Lang::Es, [Some(0.5), None, Some(0.5)]),
            "ventanas 0,5x, transiciones 1x, animador 0,5x"
        );
    }

    #[test]
    fn missing_values_show_a_dash() {
        let (tv, mut d, sel) = sample();
        d.memory_total_kb = None;
        d.home_package = None;
        d.packages_enabled = None;
        d.packages = None;
        let text = text(Lang::En, &tv, &d, &sel);
        assert!(text.contains("Tracking/ads    -\n"));
        assert!(text.contains("Memory          -\n"));
        assert!(text.contains("- enabled"));
    }
}
