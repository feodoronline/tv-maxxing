//! The `doctor` report, as text for people or JSON for scripts and AI agents.

use std::fmt::Write;

use serde::Serialize;

use crate::device::{self, DeviceInfo};
use crate::discovery::Tv;
use crate::i18n::Lang;

const UNKNOWN: &str = "-";

#[derive(Serialize)]
pub struct Report<'a> {
    pub tv: &'a Tv,
    pub device: &'a DeviceInfo,
}

/// Name to show for a TV: its friendly name, else its model, else its address.
pub fn tv_label(tv: &Tv) -> String {
    tv.name
        .clone()
        .or_else(|| tv.model.clone())
        .or_else(|| tv.cast_model.clone())
        .unwrap_or_else(|| tv.ip.to_string())
}

pub fn render(lang: Lang, tv: &Tv, d: &DeviceInfo) -> String {
    let t = lang.texts();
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
        (t.label_animations, animations(lang, d.animation_scales)),
        (t.label_apps, apps(lang, d)),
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
    // `{}` prints 0.5 as "0.5", 1.0 as "1" and 0.0 as "0".
    let value = |s: Option<f32>| {
        let text = format!("{}x", s.unwrap_or(1.0));
        if lang == Lang::En {
            text
        } else {
            text.replace('.', ",")
        }
    };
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

    fn sample() -> (Tv, DeviceInfo) {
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
            animation_scales: [Some(0.5), Some(0.5), Some(0.5)],
            packages_enabled: Some(175),
            packages_disabled: Some(20),
            packages_third_party: Some(17),
        };
        (tv, d)
    }

    #[test]
    fn renders_a_full_report() {
        let (tv, d) = sample();
        let text = render(Lang::En, &tv, &d);
        assert!(text.starts_with("KD-65AG8 · 192.168.1.30\n"));
        assert!(text.contains("Sony KD-65AG8 (BRAVIA_ATV3_4K_EU)"));
        assert!(text.contains("9 (API 28), build PTT1.190515.001.S54"));
        assert!(text.contains("0.2 GB free of 1.9 GB"));
        assert!(text.contains("Projectivy Launcher (com.spocky.projengmenu)"));
        assert!(text.contains("  Animations      0.5x\n"));
        assert!(text.contains("175 enabled, 20 disabled, 17 installed by you"));
        assert!(text.ends_with("Nothing was changed on the TV."));

        let es = render(Lang::Es, &tv, &d);
        assert!(es.contains("0,2 GB libres de 1,9 GB") && es.contains("0,5x"));
        let ru = render(Lang::Ru, &tv, &d);
        assert!(ru.contains("свободно 3,1 ГБ из 8,2 ГБ"));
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
        let (tv, mut d) = sample();
        d.memory_total_kb = None;
        d.home_package = None;
        d.packages_enabled = None;
        let text = render(Lang::En, &tv, &d);
        assert!(text.contains("Memory          -\n"));
        assert!(text.contains("- enabled"));
    }
}
