//! App profiles: which apps can be disabled on a BRAVIA, and why.
//!
//! `profiles/common.toml` applies to every BRAVIA; `profiles/models/*.toml` add the apps of
//! one family of models, chosen by the TV's product name. The built-in profiles are compiled
//! into the program; `--profile <file>` uses another model profile (to test a new one).

use std::collections::{BTreeSet, HashSet};
use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};

use crate::device::{self, Packages};
use crate::i18n::Lang;

const COMMON: &str = include_str!("../../profiles/common.toml");

/// Packages no profile may list: disabling them can leave the TV unable to start, to show a
/// home screen or settings, or to talk ADB, which `restore` could then not undo. Not
/// exhaustive; a last line of defence for profiles from the community or `--profile`.
const NEVER_DISABLE: &[&str] = &[
    "android",
    "com.android.systemui",
    "com.android.settings",
    "com.android.tv.settings",
    "com.android.shell",
    "com.android.packageinstaller",
    "com.google.android.packageinstaller",
    "com.android.inputdevices",
    "com.android.tv",
    "com.google.android.gms",
    "com.google.android.gsf",
    "com.google.android.webview",
    "com.google.android.leanback.ime",
    "com.google.android.tungsten.setupwraith",
    "com.sony.dtv.tvx",
    "dev.tvmaxxing.launcher",
];
const NEVER_DISABLE_PREFIXES: &[&str] = &["com.android.providers.", "com.sony.dtv.tvinput"];
/// Longest reason accepted, in characters.
const MAX_REASON: usize = 300;

pub fn is_protected(package: &str) -> bool {
    NEVER_DISABLE.contains(&package)
        || NEVER_DISABLE_PREFIXES
            .iter()
            .any(|p| package.starts_with(p))
}

/// Text that will be printed: no control or invisible format characters, so a profile cannot
/// rewrite the terminal and make the plan look different from what it is.
fn is_printable(text: &str) -> bool {
    text.chars()
        .all(|c| crate::discovery::clean(&c.to_string()) == c.to_string())
}
const MODELS: &[(&str, &str)] = &[(
    "atv3-4k",
    include_str!("../../profiles/models/atv3-4k.toml"),
)];

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    #[serde(rename = "match")]
    pub matcher: Option<Match>,
    #[serde(default, rename = "app")]
    pub apps: Vec<App>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Match {
    /// `ro.product.name` values, e.g. `BRAVIA_ATV3_4K_EU`.
    pub product: Vec<String>,
    /// Android versions (`ro.build.version.release`); empty means any.
    #[serde(default)]
    pub android: Vec<String>,
    /// Models this profile was checked on.
    #[serde(default)]
    pub tested_on: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct App {
    pub package: String,
    pub category: Category,
    #[serde(default)]
    pub risk: Risk,
    pub reason: Reason,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Tracking,
    Ads,
    Bloat,
    Launcher,
}

impl Category {
    pub const ALL: [Category; 4] = [
        Category::Tracking,
        Category::Ads,
        Category::Bloat,
        Category::Launcher,
    ];
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Risk {
    #[default]
    Safe,
    Caution,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Reason {
    pub en: String,
    pub es: Option<String>,
    pub ru: Option<String>,
}

impl Reason {
    /// The reason in `lang`, or in English if it has not been translated.
    pub fn get(&self, lang: Lang) -> &str {
        match lang {
            Lang::En => None,
            Lang::Es => self.es.as_deref(),
            Lang::Ru => self.ru.as_deref(),
        }
        .unwrap_or(&self.en)
    }
}

/// `--only tracking,ads`.
#[derive(Debug, Clone, PartialEq)]
pub struct Categories(pub Vec<Category>);

pub fn parse_categories(value: &str) -> Result<Categories, String> {
    let names = || "tracking, ads, bloat, launcher".to_string();
    let mut out = Vec::new();
    for part in value.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        // The English names, and the names the table shows in Spanish and Russian.
        let category = match part.to_lowercase().as_str() {
            "tracking" | "rastreo" | "слежка" => Category::Tracking,
            "ads" | "anuncios" | "реклама" => Category::Ads,
            "bloat" | "innecesarias" | "ненужное" => Category::Bloat,
            "launcher" | "лаунчер" => Category::Launcher,
            _ => return Err(names()),
        };
        if !out.contains(&category) {
            out.push(category);
        }
    }
    if out.is_empty() {
        Err(names())
    } else {
        Ok(Categories(out))
    }
}

/// Parses and checks a profile. `is_model` profiles need a `[match]`; `common` must not have one.
pub fn parse(text: &str, is_model: bool) -> Result<Profile> {
    let profile: Profile = toml::from_str(text)?;
    validate(&profile, is_model)?;
    Ok(profile)
}

fn validate(profile: &Profile, is_model: bool) -> Result<()> {
    match (&profile.matcher, is_model) {
        (Some(m), true) => {
            ensure!(!m.product.is_empty(), "[match] needs at least one product");
            for value in m.product.iter().chain(&m.android).chain(&m.tested_on) {
                ensure!(
                    !value.trim().is_empty() && value.trim() == value && is_printable(value),
                    "[match]: invalid value {value:?}"
                );
            }
        }
        (None, true) => bail!("a model profile needs a [match] section"),
        (Some(_), false) => bail!("common.toml must not have a [match] section"),
        (None, false) => {}
    }
    let mut seen = HashSet::new();
    for app in &profile.apps {
        let package = &app.package;
        ensure!(
            device::is_package_name(package),
            "invalid package name: {package:?}"
        );
        ensure!(seen.insert(package), "{package} is listed twice");
        ensure!(!is_protected(package), "{package} must never be disabled");
        ensure!(
            app.category != Category::Launcher || device::launcher_name(package).is_some(),
            "{package}: only known home screens can have category \"launcher\""
        );
        for text in [
            Some(&app.reason.en),
            app.reason.es.as_ref(),
            app.reason.ru.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            ensure!(!text.trim().is_empty(), "{package}: empty reason");
            ensure!(
                text.chars().count() <= MAX_REASON,
                "{package}: reason longer than {MAX_REASON}"
            );
            ensure!(
                is_printable(text),
                "{package}: reason has control characters"
            );
        }
    }
    Ok(())
}

/// The profiles that apply to one TV.
#[derive(Debug)]
pub struct Selection {
    /// Id of the model profile (`atv3-4k`, or the file name with `--profile`), if any.
    pub model: Option<String>,
    pub tested_on: Vec<String>,
    /// The model profile came from `--profile` but does not list this TV's product.
    pub forced_mismatch: bool,
    /// Apps of `common.toml` followed by those of the model profile.
    pub apps: Vec<App>,
}

#[derive(Serialize)]
pub struct SelectionSummary<'a> {
    pub model: Option<&'a str>,
    pub tested_on: &'a [String],
    /// False when `--profile` forced a profile whose [match] does not fit this TV.
    pub matches_tv: bool,
}

impl Selection {
    pub fn summary(&self) -> SelectionSummary<'_> {
        SelectionSummary {
            model: self.model.as_deref(),
            tested_on: &self.tested_on,
            matches_tv: !self.forced_mismatch,
        }
    }
}

/// Reads a profile given with `--profile`; its id is the file name without `.toml`.
pub fn load_file(path: &Path) -> Result<(String, Profile)> {
    let text = std::fs::read_to_string(path)?;
    let id = path.file_stem().map_or_else(
        || "custom".into(),
        |s| crate::discovery::clean(&s.to_string_lossy()),
    );
    Ok((
        id,
        parse(&text, true).with_context(|| path.display().to_string())?,
    ))
}

/// Picks the profiles for a TV with this product name and Android version.
pub fn select(
    product: Option<&str>,
    android: Option<&str>,
    custom: Option<(String, Profile)>,
) -> Result<Selection> {
    let common = parse(COMMON, false).context("built-in common.toml")?;
    let matches = |m: &Match| {
        product.is_some_and(|p| m.product.iter().any(|x| x == p))
            && (m.android.is_empty() || android.is_some_and(|a| m.android.iter().any(|x| x == a)))
    };

    let (model, forced_mismatch) = if let Some((id, profile)) = custom {
        let fits = profile.matcher.as_ref().is_some_and(matches);
        (Some((id, profile)), !fits)
    } else {
        let mut found = None;
        for (id, text) in MODELS {
            let profile = parse(text, true).with_context(|| format!("built-in {id}.toml"))?;
            if profile.matcher.as_ref().is_some_and(matches) {
                found = Some(((*id).to_string(), profile));
                break;
            }
        }
        (found, false)
    };

    let mut apps = common.apps;
    let mut tested_on = Vec::new();
    let mut id = None;
    if let Some((model_id, profile)) = model {
        // A model profile can redefine an app of common.toml.
        apps.retain(|a| !profile.apps.iter().any(|m| m.package == a.package));
        apps.extend(profile.apps);
        tested_on = profile.matcher.map_or_else(Vec::new, |m| m.tested_on);
        id = Some(model_id);
    }
    Ok(Selection {
        model: id,
        tested_on,
        forced_mismatch,
        apps,
    })
}

/// Tracking and ads apps of the profile that are installed and still enabled.
pub fn active_tracking<'a>(apps: &'a [App], packages: &Packages) -> Vec<&'a App> {
    apps.iter()
        .filter(|a| matches!(a.category, Category::Tracking | Category::Ads))
        .filter(|a| packages.is_enabled(&a.package))
        .collect()
}

/// What `debloat` would do. Nothing in here touches the TV.
#[derive(Debug, Serialize)]
pub struct Plan<'a> {
    /// Apps to disable, in profile order.
    pub disable: Vec<&'a App>,
    pub already_disabled: usize,
    pub not_installed: usize,
    /// Left out because they are `caution` and `--include-caution` was not given.
    pub caution: Vec<&'a App>,
    /// Kept so the TV still has a working home screen.
    pub kept_home: Vec<&'a App>,
}

impl Plan<'_> {
    pub fn is_empty(&self) -> bool {
        self.disable.is_empty()
    }
}

/// Builds the plan. `home` is the package that opens with the Home button now.
///
/// Safety rule from PLAN.md: an app is never disabled if it is the current home screen, and a
/// launcher is only disabled when another launcher (installed by the user, or a known home
/// screen, and not a launcher of the profile) is the home screen and enabled.
pub fn plan<'a>(
    apps: &'a [App],
    packages: &Packages,
    home: Option<&str>,
    only: Option<&Categories>,
    include_caution: bool,
) -> Plan<'a> {
    let profile_launchers: BTreeSet<&str> = apps
        .iter()
        .filter(|a| a.category == Category::Launcher)
        .map(|a| a.package.as_str())
        .collect();
    // "Another launcher" must be positively a launcher: an app the user installed, or a
    // known home screen. Android's own fallback (com.android.tv.settings/FallbackHome, shown
    // right after boot or when no launcher works) and setup wizards do not count.
    let other_home_in_use =
        home.is_some_and(|h| !profile_launchers.contains(h) && is_working_launcher(h, packages));

    let mut plan = Plan {
        disable: Vec::new(),
        already_disabled: 0,
        not_installed: 0,
        caution: Vec::new(),
        kept_home: Vec::new(),
    };
    for app in apps {
        if only.is_some_and(|o| !o.0.contains(&app.category)) {
            continue;
        }
        if !packages.is_installed(&app.package) {
            plan.not_installed += 1;
        } else if !packages.is_enabled(&app.package) {
            plan.already_disabled += 1;
        } else if home == Some(app.package.as_str())
            || (app.category == Category::Launcher && !other_home_in_use)
        {
            plan.kept_home.push(app);
        } else if app.risk == Risk::Caution && !include_caution {
            plan.caution.push(app);
        } else {
            plan.disable.push(app);
        }
    }
    plan
}

/// Whether `home` is positively a launcher that works: an app the user installed, or a known
/// home screen, and enabled. Android's own fallback (com.android.tv.settings/FallbackHome,
/// shown right after boot or when no launcher works) and setup wizards do not count.
fn is_working_launcher(home: &str, packages: &Packages) -> bool {
    packages.is_enabled(home)
        && (packages.third_party.contains(home) || device::launcher_name(home).is_some())
}

/// The same rule as [`plan`], for a package outside any profile (`restore`): disabling it is
/// refused if it is the current home screen, or a known launcher while no other launcher is.
pub fn needed_for_home(package: &str, home: Option<&str>, packages: &Packages) -> bool {
    home == Some(package)
        || (device::launcher_name(package).is_some()
            && !home.is_some_and(|h| h != package && is_working_launcher(h, packages)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packages(installed: &[&str], disabled: &[&str]) -> Packages {
        let set = |v: &[&str]| v.iter().map(|s| (*s).to_string()).collect();
        Packages {
            all: set(installed),
            disabled: set(disabled),
            // Only these two count as installed by the user.
            third_party: set(&["my.launcher", "a.tracking"]),
        }
    }

    fn app(package: &str, category: Category, risk: Risk) -> App {
        App {
            package: package.into(),
            category,
            risk,
            reason: Reason {
                en: "why".into(),
                es: None,
                ru: None,
            },
        }
    }

    #[test]
    fn built_in_profiles_are_valid_and_do_not_overlap() {
        let common = parse(COMMON, false).unwrap();
        let mut all: HashSet<String> = common.apps.iter().map(|a| a.package.clone()).collect();
        for (id, text) in MODELS {
            let profile = parse(text, true).unwrap_or_else(|e| panic!("{id}: {e:#}"));
            for a in &profile.apps {
                assert!(
                    all.insert(a.package.clone()),
                    "{id}: {} is also elsewhere",
                    a.package
                );
                assert!(
                    a.reason.es.is_some() && a.reason.ru.is_some(),
                    "{}: translate",
                    a.package
                );
            }
        }
        assert!(
            common
                .apps
                .iter()
                .all(|a| a.reason.es.is_some() && a.reason.ru.is_some())
        );
    }

    #[test]
    fn rejects_bad_profiles() {
        let bad = [
            (
                "[[app]]\npackage = \"x.y\"\ncategory = \"spyware\"\nreason.en = \"a\"",
                false,
            ),
            (
                "[[app]]\npackage = \"x;reboot\"\ncategory = \"ads\"\nreason.en = \"a\"",
                false,
            ),
            (
                "[[app]]\npackage = \"x.y\"\ncategory = \"ads\"\nreason.en = \" \"",
                false,
            ),
            (
                "[[app]]\npackage = \"x.y\"\ncategory = \"ads\"\nreson.en = \"a\"",
                false,
            ),
            (
                "[[app]]\npackage = \"x.y\"\ncategory = \"ads\"\nreason.en = \"a\"\n\
                 [[app]]\npackage = \"x.y\"\ncategory = \"ads\"\nreason.en = \"a\"",
                false,
            ),
            ("[match]\nproduct = [\"A\"]", false),
            (
                "[[app]]\npackage = \"x.y\"\ncategory = \"ads\"\nreason.en = \"a\"",
                true,
            ),
            ("[match]\nproduct = []", true),
            ("[match]\nproduct = [\"\"]", true),
            ("[match]\nproduct = [\"A\"]\nandroid = [\" 9\"]", true),
            (
                "[match]\nproduct = [\"A\"]\ntested_on = [\"X\\u001b[2K\"]",
                true,
            ),
            // Control characters that could rewrite the terminal.
            (
                "[[app]]\npackage = \"x.y\"\ncategory = \"ads\"\nreason.en = \"\\r\\u001b[2K fake\"",
                false,
            ),
            (
                "[[app]]\npackage = \"x.y\"\ncategory = \"ads\"\nreason.en = \"a\\nb\"",
                false,
            ),
            (
                "[[app]]\npackage = \"x.y\"\ncategory = \"ads\"\nreason.en = \"a\\u202eb\"",
                false,
            ),
            // Critical packages and launcher misuse.
            (
                "[[app]]\npackage = \"com.android.systemui\"\ncategory = \"bloat\"\nreason.en = \"a\"",
                false,
            ),
            (
                "[[app]]\npackage = \"com.android.providers.settings\"\ncategory = \"bloat\"\nreason.en = \"a\"",
                false,
            ),
            (
                "[[app]]\npackage = \"x.y\"\ncategory = \"launcher\"\nreason.en = \"a\"",
                false,
            ),
        ];
        for (text, is_model) in bad {
            assert!(parse(text, is_model).is_err(), "{text}");
        }
    }

    #[test]
    fn selects_the_model_profile_by_product_and_android() {
        let s = select(Some("BRAVIA_ATV3_4K_EU"), Some("9"), None).unwrap();
        assert_eq!(s.model.as_deref(), Some("atv3-4k"));
        assert_eq!(s.tested_on, vec!["KD-65AG8"]);
        assert!(s.apps.iter().any(|a| a.package == "tv.samba.ssm"));
        assert!(s.apps.iter().any(|a| a.package == "com.qterics.da.product"));

        for (product, android) in [
            (Some("BRAVIA_ATV3_4K_EU"), Some("10")),
            (Some("OTHER"), Some("9")),
            (None, None),
        ] {
            let s = select(product, android, None).unwrap();
            assert_eq!(s.model, None, "{product:?} {android:?}");
            assert!(!s.apps.iter().any(|a| a.package == "com.qterics.da.product"));
        }
    }

    #[test]
    fn custom_profile_overrides_and_flags_mismatch() {
        let text = "[match]\nproduct = [\"OTHER\"]\n[[app]]\npackage = \"tv.samba.ssm\"\n\
                    category = \"tracking\"\nrisk = \"caution\"\nreason.en = \"mine\"";
        let custom = ("mine".to_string(), parse(text, true).unwrap());
        let s = select(Some("BRAVIA_ATV3_4K_EU"), Some("9"), Some(custom)).unwrap();
        assert_eq!(s.model.as_deref(), Some("mine"));
        assert!(
            serde_json::to_string(&s.summary())
                .unwrap()
                .contains("\"matches_tv\":false")
        );
        assert!(s.forced_mismatch);
        let samba: Vec<_> = s
            .apps
            .iter()
            .filter(|a| a.package == "tv.samba.ssm")
            .collect();
        assert_eq!(samba.len(), 1);
        assert_eq!(samba[0].risk, Risk::Caution);
    }

    #[test]
    fn categories_flag() {
        assert_eq!(
            parse_categories("tracking, ADS,tracking").unwrap(),
            Categories(vec![Category::Tracking, Category::Ads])
        );
        assert_eq!(
            parse_categories("rastreo,Реклама").unwrap(),
            Categories(vec![Category::Tracking, Category::Ads])
        );
        assert!(parse_categories("spyware").is_err());
        assert!(parse_categories(" , ").is_err());
    }

    #[test]
    fn reason_falls_back_to_english() {
        let r = Reason {
            en: "en".into(),
            es: Some("es".into()),
            ru: None,
        };
        assert_eq!(r.get(Lang::Es), "es");
        assert_eq!(r.get(Lang::Ru), "en");
    }

    #[test]
    fn plan_sorts_apps() {
        use Category::{Ads, Bloat, Launcher, Tracking};
        let apps = vec![
            app("a.tracking", Tracking, Risk::Safe),
            app("b.gone", Ads, Risk::Safe),
            app("c.done", Bloat, Risk::Safe),
            app("d.careful", Bloat, Risk::Caution),
            app("com.google.android.tvlauncher", Launcher, Risk::Safe),
        ];
        let pk = packages(
            &[
                "a.tracking",
                "c.done",
                "d.careful",
                "com.google.android.tvlauncher",
                "my.launcher",
                "com.android.tv.settings",
            ],
            &["c.done"],
        );
        let names = |v: &[&App]| v.iter().map(|a| a.package.clone()).collect::<Vec<_>>();

        // Another launcher is the home screen: the profile launcher can go.
        let p = plan(&apps, &pk, Some("my.launcher"), None, false);
        assert_eq!(
            names(&p.disable),
            ["a.tracking", "com.google.android.tvlauncher"]
        );
        assert_eq!((p.already_disabled, p.not_installed), (1, 1));
        assert_eq!(names(&p.caution), ["d.careful"]);
        assert_eq!(names(&p.kept_home), Vec::<String>::new());

        // The profile launcher is the home screen, the home screen is unknown, or it is
        // Android's fallback home (right after boot): keep it.
        for home in [
            Some("com.google.android.tvlauncher"),
            None,
            Some("not.installed"),
            Some("com.android.tv.settings"),
        ] {
            let p = plan(&apps, &pk, home, None, false);
            assert_eq!(
                names(&p.kept_home),
                ["com.google.android.tvlauncher"],
                "{home:?}"
            );
        }

        // --include-caution and --only.
        let p = plan(&apps, &pk, Some("my.launcher"), None, true);
        assert!(names(&p.disable).contains(&"d.careful".to_string()));
        let only = Categories(vec![Tracking]);
        let p = plan(&apps, &pk, Some("my.launcher"), Some(&only), true);
        assert_eq!(names(&p.disable), ["a.tracking"]);
        assert_eq!(p.not_installed, 0, "other categories are not counted");
    }

    #[test]
    fn never_disables_the_current_home_screen() {
        // Even if a profile lists it under another category.
        let apps = vec![app("odd.home", Category::Bloat, Risk::Safe)];
        let pk = packages(&["odd.home"], &[]);
        let p = plan(&apps, &pk, Some("odd.home"), None, true);
        assert_eq!(p.disable.len(), 0);
        assert_eq!(p.kept_home.len(), 1);
    }

    #[test]
    fn needed_for_home_outside_a_profile() {
        let tvl = "com.google.android.tvlauncher";
        let proj = "com.spocky.projengmenu";
        let fallback = "com.android.tv.settings";
        let mut pk = packages(&[tvl, proj, fallback, "a.b"], &[]);
        pk.third_party.insert(proj.into());
        // The current home screen, whatever it is.
        assert!(needed_for_home("a.b", Some("a.b"), &pk));
        // Another launcher works: the stock one may go, an ordinary app too.
        assert!(!needed_for_home(tvl, Some(proj), &pk));
        assert!(!needed_for_home("a.b", Some(proj), &pk));
        // Only Android's fallback is left, or nothing is known: keep the launcher.
        assert!(needed_for_home(tvl, Some(fallback), &pk));
        assert!(needed_for_home(tvl, None, &pk));
        // The other launcher is disabled: it does not count.
        pk.disabled.insert(proj.into());
        assert!(needed_for_home(tvl, Some(proj), &pk));
    }
}
