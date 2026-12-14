//! User-facing text in English, Spanish and Russian.
//!
//! Every string the user reads lives here, so a missing translation is a compile error.
//! `--json` output is never translated: scripts and AI agents can rely on it.

use std::ffi::OsString;

use crate::profile::{Category, Selection};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Es,
    Ru,
}

impl Lang {
    /// Reads a locale tag such as `es_ES.UTF-8`, `ru-RU` or `EN`.
    pub fn from_tag(tag: &str) -> Option<Lang> {
        let code = tag.split(['_', '-', '.', '@']).next()?.to_ascii_lowercase();
        match code.as_str() {
            "en" => Some(Lang::En),
            "es" => Some(Lang::Es),
            "ru" => Some(Lang::Ru),
            _ => None,
        }
    }

    /// Picks the language for this run; see [`pick`] for the order.
    pub fn detect(flag: Option<Lang>) -> Lang {
        pick(
            flag,
            |var| std::env::var(var).ok(),
            || sys_locale::get_locales().collect(),
        )
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Lang::En => &EN,
            Lang::Es => &ES,
            Lang::Ru => &RU,
        }
    }

    pub fn searching(self, secs: u64) -> String {
        match self {
            Lang::En => format!("Looking for TVs on the network ({secs} s)..."),
            Lang::Es => format!("Buscando televisores en la red ({secs} s)..."),
            Lang::Ru => format!("Поиск телевизоров в сети ({secs} с)..."),
        }
    }

    /// `who` is "name (ip)" or just the ip.
    pub fn connecting(self, who: &str) -> String {
        match self {
            Lang::En => format!("Connecting to {who}..."),
            Lang::Es => format!("Conectando con {who}..."),
            Lang::Ru => format!("Подключение к {who}..."),
        }
    }

    pub fn confirm_first(self, who: &str) -> String {
        match self {
            Lang::En => format!("First connection to {who}. Is this your TV? [y/N]"),
            Lang::Es => format!("Primera conexión con {who}. ¿Es tu TV? [s/N]"),
            Lang::Ru => format!("Первое подключение к {who}. Это ваш телевизор? [д/Н]"),
        }
    }

    /// Without a terminal to ask: say which TV, and prefer naming it by IP over `--yes`.
    pub fn confirm_needed(self, who: &str) -> String {
        match self {
            Lang::En => format!(
                "This would be the first connection to {who}. If it is your TV, name it by IP\n\
                 (bravia-maxx doctor <ip>) or run the command again with --yes."
            ),
            Lang::Es => format!(
                "Sería la primera conexión con {who}. Si es tu TV, indícala por IP\n\
                 (bravia-maxx doctor <ip>) o vuelve a ejecutar el comando con --yes."
            ),
            Lang::Ru => format!(
                "Это было бы первое подключение к {who}. Если это ваш телевизор, укажите его IP\n\
                 (bravia-maxx doctor <ip>) или запустите команду ещё раз с --yes."
            ),
        }
    }

    pub fn no_match(self, query: &str) -> String {
        match self {
            Lang::En => format!("No TV called \"{query}\" was found."),
            Lang::Es => format!("No se ha encontrado ninguna TV llamada \"{query}\"."),
            Lang::Ru => format!("Телевизор «{query}» не найден."),
        }
    }

    pub fn free_of(self, free: &str, total: &str) -> String {
        match self {
            Lang::En => format!("{free} free of {total}"),
            Lang::Es => format!("{free} libres de {total}"),
            Lang::Ru => format!("свободно {free} из {total}"),
        }
    }

    pub fn apps_summary(self, enabled: &str, disabled: &str, yours: &str) -> String {
        match self {
            Lang::En => format!("{enabled} enabled, {disabled} disabled, {yours} installed by you"),
            Lang::Es => {
                format!("{enabled} activadas, {disabled} desactivadas, {yours} instaladas por ti")
            }
            Lang::Ru => {
                format!("включено: {enabled}, отключено: {disabled}, установлено вами: {yours}")
            }
        }
    }

    /// Decimal number with this language's separator: `0.5` / `0,5`.
    pub fn decimal(self, value: f64, digits: usize) -> String {
        let text = format!("{value:.digits$}");
        match self {
            Lang::En => text,
            Lang::Es | Lang::Ru => text.replace('.', ","),
        }
    }

    pub fn category(self, c: Category) -> &'static str {
        use Category::{Ads, Bloat, Launcher, Tracking};
        match (self, c) {
            (Lang::En, Tracking) => "tracking",
            (Lang::En, Ads) => "ads",
            (Lang::En, Bloat) => "bloat",
            (Lang::Es, Tracking) => "rastreo",
            (Lang::Es, Ads) => "anuncios",
            (Lang::Es, Bloat) => "innecesarias",
            (Lang::Ru, Tracking) => "слежка",
            (Lang::Ru, Ads) => "реклама",
            (Lang::Ru, Bloat) => "ненужное",
            (Lang::En | Lang::Es, Launcher) => "launcher",
            (Lang::Ru, Launcher) => "лаунчер",
        }
    }

    /// "atv3-4k (tested on KD-65AG8)", or "common only" when the model has no profile.
    pub fn profile_desc(self, s: &Selection) -> String {
        let tested = s.tested_on.join(", ");
        match (&s.model, tested.is_empty()) {
            (Some(id), false) => match self {
                Lang::En => format!("{id} (tested on {tested})"),
                Lang::Es => format!("{id} (probado en {tested})"),
                Lang::Ru => format!("{id} (проверен на {tested})"),
            },
            (Some(id), true) => id.clone(),
            (None, _) => match self {
                Lang::En => "common only".into(),
                Lang::Es => "solo el común".into(),
                Lang::Ru => "только общий".into(),
            },
        }
    }

    pub fn profile_mismatch(self, product: &str, android: &str) -> String {
        match self {
            Lang::En => format!(
                "Note: the profile file does not match this TV (product {product}, Android {android}); it is used because you asked for it."
            ),
            Lang::Es => format!(
                "Aviso: el archivo de perfil no corresponde a esta TV (producto {product}, Android {android}); se usa porque lo has pedido."
            ),
            Lang::Ru => format!(
                "Внимание: файл профиля не подходит для этого телевизора (продукт {product}, Android {android}); он используется, потому что вы его указали."
            ),
        }
    }

    pub fn active_apps(self, n: usize, names: &str) -> String {
        match self {
            Lang::En => format!("{n} active: {names}"),
            Lang::Es => format!("{n} activas: {names}"),
            Lang::Ru => format!("активно: {n} ({names})"),
        }
    }

    pub fn plan_title(self, who: &str, profile: &str) -> String {
        match self {
            Lang::En => format!("Plan for {who} · profile: {profile}"),
            Lang::Es => format!("Plan para {who} · perfil: {profile}"),
            Lang::Ru => format!("План для {who} · профиль: {profile}"),
        }
    }

    pub fn plan_counts(self, already: usize, missing: usize) -> String {
        match self {
            Lang::En => {
                format!("Already disabled: {already} · Not installed on this TV: {missing}")
            }
            Lang::Es => format!("Ya desactivadas: {already} · No instaladas en esta TV: {missing}"),
            Lang::Ru => {
                format!("Уже отключено: {already} · Не установлено на этом телевизоре: {missing}")
            }
        }
    }

    pub fn not_installed_count(self, n: usize) -> String {
        match (self, n) {
            (Lang::En, 1) => "(1 app in the profile is not installed on this TV)".into(),
            (Lang::En, _) => format!("({n} apps in the profile are not installed on this TV)"),
            (Lang::Es, 1) => "(1 app del perfil no está instalada en esta TV)".into(),
            (Lang::Es, _) => format!("({n} apps del perfil no están instaladas en esta TV)"),
            (Lang::Ru, _) => {
                format!("(приложений из профиля, которых нет на этом телевизоре: {n})")
            }
        }
    }

    pub fn others_hidden(self, n: usize) -> String {
        match (self, n) {
            (Lang::En, 1) => "(1 other app is not in the profile; --all lists it)".into(),
            (Lang::En, _) => format!("({n} other apps are not in the profile; --all lists them)"),
            (Lang::Es, 1) => "(hay 1 app más que no está en el perfil; --all la muestra)".into(),
            (Lang::Es, _) => {
                format!("(hay {n} apps más que no están en el perfil; --all las muestra)")
            }
            (Lang::Ru, _) => format!("(других приложений вне профиля: {n}; --all покажет их)"),
        }
    }

    pub fn confirm_debloat(self, n: usize) -> String {
        match (self, n) {
            (Lang::En, 1) => "Disable this app? A backup is saved first. [y/N]".into(),
            (Lang::En, _) => format!("Disable these {n} apps? A backup is saved first. [y/N]"),
            (Lang::Es, 1) => {
                "¿Desactivar esta app? Antes se guarda una copia de seguridad. [s/N]".into()
            }
            (Lang::Es, _) => {
                format!("¿Desactivar estas {n} apps? Antes se guarda una copia de seguridad. [s/N]")
            }
            (Lang::Ru, _) => format!(
                "Отключить приложения из плана ({n})? Сначала будет сохранена резервная копия. [д/Н]"
            ),
        }
    }

    pub fn confirm_changes(self, n: usize) -> String {
        match (self, n) {
            (Lang::En, 1) => "Apply this change? A backup is saved first. [y/N]".into(),
            (Lang::En, _) => format!("Apply these {n} changes? A backup is saved first. [y/N]"),
            (Lang::Es, 1) => {
                "¿Aplicar este cambio? Antes se guarda una copia de seguridad. [s/N]".into()
            }
            (Lang::Es, _) => {
                format!("¿Aplicar estos {n} cambios? Antes se guarda una copia de seguridad. [s/N]")
            }
            (Lang::Ru, _) => {
                format!("Применить изменения ({n})? Сначала будет сохранена резервная копия. [д/Н]")
            }
        }
    }

    pub fn backup_saved(self, path: &str) -> String {
        match self {
            Lang::En => format!("Backup saved: {path}"),
            Lang::Es => format!("Copia de seguridad guardada: {path}"),
            Lang::Ru => format!("Резервная копия сохранена: {path}"),
        }
    }

    pub fn disabled_count(self, n: usize) -> String {
        match (self, n) {
            (Lang::En, 1) => "Disabled 1 app.".into(),
            (Lang::En, _) => format!("Disabled {n} apps."),
            (Lang::Es, 1) => "Se ha desactivado 1 app.".into(),
            (Lang::Es, _) => format!("Se han desactivado {n} apps."),
            (Lang::Ru, _) => format!("Отключено приложений: {n}."),
        }
    }

    pub fn perf_title(self, who: &str) -> String {
        match self {
            Lang::En => format!("Animations on {who}:"),
            Lang::Es => format!("Animaciones en {who}:"),
            Lang::Ru => format!("Анимации на {who}:"),
        }
    }

    pub fn perf_nothing(self, scale: &str) -> String {
        match self {
            Lang::En => format!("The animations are already at {scale}; nothing to change."),
            Lang::Es => format!("Las animaciones ya están a {scale}; no hay nada que cambiar."),
            Lang::Ru => format!("Анимации уже {scale}; менять нечего."),
        }
    }

    pub fn measure_go_home(self, on_screen: &str) -> String {
        match self {
            Lang::En => format!(
                "The screen is showing {on_screen}, not the home screen. Press Home, leave the remote alone and run this again."
            ),
            Lang::Es => format!(
                "En pantalla está {on_screen}, no la pantalla de inicio. Pulsa Inicio, no toques el mando y vuelve a ejecutarlo."
            ),
            Lang::Ru => format!(
                "Сейчас на экране {on_screen}, а не главный экран. Нажмите «Домой», не трогайте пульт и запустите команду снова."
            ),
        }
    }

    pub fn measuring(self, secs: u64) -> String {
        match self {
            Lang::En => {
                format!("Measuring the home screen for {secs} s; don't touch the remote...")
            }
            Lang::Es => {
                format!("Midiendo la pantalla de inicio durante {secs} s; no toques el mando...")
            }
            Lang::Ru => format!("Измерение главного экрана ({secs} с); не трогайте пульт..."),
        }
    }

    pub fn fps_value(self, x: &str) -> String {
        match self {
            Lang::En => format!("{x} per second"),
            Lang::Es => format!("{x} por segundo"),
            Lang::Ru => format!("{x} в секунду"),
        }
    }

    pub fn cpu_value(self, x: &str) -> String {
        match self {
            Lang::En => format!("{x}% of one core"),
            Lang::Es => format!("{x} % de un núcleo"),
            Lang::Ru => format!("{x}% одного ядра"),
        }
    }

    pub fn restore_title(self, date: &str, action: &str) -> String {
        match self {
            Lang::En => format!("Restore the backup of {date} (made before {action}):"),
            Lang::Es => format!("Restaurar la copia del {date} (hecha antes de {action}):"),
            Lang::Ru => format!("Восстановить копию от {date} (сделана перед {action}):"),
        }
    }

    pub fn restore_all_title(self, n: usize) -> String {
        match (self, n) {
            (Lang::En, 1) => "Undo every change bravia-maxx made (1 backup):".into(),
            (Lang::En, _) => format!("Undo every change bravia-maxx made ({n} backups):"),
            (Lang::Es, 1) => "Deshacer todos los cambios de bravia-maxx (1 copia):".into(),
            (Lang::Es, _) => format!("Deshacer todos los cambios de bravia-maxx ({n} copias):"),
            (Lang::Ru, _) => format!("Отменить все изменения bravia-maxx (копий: {n}):"),
        }
    }

    pub fn missing_apps(self, list: &str) -> String {
        match self {
            Lang::En => format!("No longer installed, left as they are: {list}"),
            Lang::Es => format!("Ya no están instaladas y se dejan como están: {list}"),
            Lang::Ru => format!("Больше не установлены, оставлены как есть: {list}"),
        }
    }

    pub fn backup_other_tv(self, name: &str) -> String {
        match self {
            Lang::En => format!("This backup is from another TV ({name}); it was not used."),
            Lang::Es => format!("Esta copia es de otra TV ({name}); no se ha usado."),
            Lang::Ru => format!("Эта копия от другого телевизора ({name}); она не использована."),
        }
    }

    pub fn undo_hint(self, command: &str) -> String {
        match self {
            Lang::En => format!("To undo it: {command}"),
            Lang::Es => format!("Para deshacerlo: {command}"),
            Lang::Ru => format!("Чтобы отменить: {command}"),
        }
    }

    /// The connection broke while changing the TV.
    pub fn interrupted(self, backup: &str, undo: &str) -> String {
        match self {
            Lang::En => format!(
                "The connection to the TV failed while changing it: some changes may have been made and others not.\nBackup: {backup}\nTo undo it: {undo}"
            ),
            Lang::Es => format!(
                "La conexión con la TV falló mientras se cambiaba: puede que algunos cambios se hayan hecho y otros no.\nCopia de seguridad: {backup}\nPara deshacerlo: {undo}"
            ),
            Lang::Ru => format!(
                "Связь с телевизором прервалась во время изменений: часть изменений могла примениться, а часть нет.\nРезервная копия: {backup}\nЧтобы отменить: {undo}"
            ),
        }
    }

    pub fn restore_latest_matches(self, date: &str, action: &str) -> String {
        match self {
            Lang::En => format!(
                "The TV is already as in the latest backup ({date}, made before {action}).\nTo undo earlier changes: bravia-maxx restore --all, or bravia-maxx restore --list and --backup <file>."
            ),
            Lang::Es => format!(
                "La TV ya está como en la última copia ({date}, hecha antes de {action}).\nPara deshacer cambios anteriores: bravia-maxx restore --all, o bravia-maxx restore --list y --backup <archivo>."
            ),
            Lang::Ru => format!(
                "Телевизор уже в состоянии из последней копии ({date}, сделана перед {action}).\nЧтобы отменить более ранние изменения: bravia-maxx restore --all или bravia-maxx restore --list и --backup <файл>."
            ),
        }
    }

    pub fn backup_skipped(self, path: &str) -> String {
        match self {
            Lang::En => format!("Skipped a backup that could not be read: {path}"),
            Lang::Es => format!("Se ha saltado una copia que no se puede leer: {path}"),
            Lang::Ru => format!("Пропущена копия, которую не удалось прочитать: {path}"),
        }
    }

    pub fn backup_skipped_other_tv(self, path: &str) -> String {
        match self {
            Lang::En => format!("Skipped a backup of another TV: {path}"),
            Lang::Es => format!("Se ha saltado una copia de otra TV: {path}"),
            Lang::Ru => format!("Пропущена копия другого телевизора: {path}"),
        }
    }

    pub fn kept_home_apps(self, list: &str) -> String {
        match self {
            Lang::En => format!("Left enabled so the TV keeps a home screen: {list}"),
            Lang::Es => {
                format!(
                    "Se dejan activadas para que la TV siga teniendo pantalla de inicio: {list}"
                )
            }
            Lang::Ru => {
                format!("Оставлены включёнными, чтобы у телевизора остался главный экран: {list}")
            }
        }
    }

    pub fn backup_counts(self, apps: usize, settings: usize) -> String {
        match self {
            Lang::En => format!("{apps} apps, {settings} settings"),
            Lang::Es => format!("{apps} apps, {settings} ajustes"),
            Lang::Ru => format!("приложений: {apps}, настроек: {settings}"),
        }
    }

    /// Shown when no BRAVIA was found but other Android TVs were hidden.
    pub fn only_others_found(self, n: usize) -> String {
        match (self, n) {
            (Lang::En, 1) => "No BRAVIA found, but there is 1 other Android TV on the network.\n\
                 Use --all to list it."
                .into(),
            (Lang::En, _) => format!(
                "No BRAVIA found, but there are {n} other Android TVs on the network.\n\
                 Use --all to list them."
            ),
            (Lang::Es, 1) => "No se ha encontrado ninguna BRAVIA, pero hay otro televisor con \
                 Android en la red.\nUsa --all para verlo."
                .into(),
            (Lang::Es, _) => format!(
                "No se ha encontrado ninguna BRAVIA, pero hay otros {n} televisores con \
                 Android en la red.\nUsa --all para verlos."
            ),
            (Lang::Ru, 1) => "Телевизоры BRAVIA не найдены, но в сети есть ещё один телевизор \
                 на Android TV.\nЧтобы показать его, используйте --all."
                .into(),
            // "…: {n}" avoids the Russian plural forms for 2-4 and 5+.
            (Lang::Ru, _) => format!(
                "Телевизоры BRAVIA не найдены, но в сети есть другие телевизоры на Android TV: \
                 {n}.\nЧтобы показать их, используйте --all."
            ),
        }
    }

    /// Footer under the table when non-BRAVIA TVs were left out.
    pub fn hidden(self, n: usize) -> String {
        match (self, n) {
            (Lang::En, 1) => "(1 other Android TV hidden, use --all to show it)".into(),
            (Lang::En, _) => format!("({n} other Android TVs hidden, use --all to show them)"),
            (Lang::Es, 1) => "(hay otro televisor con Android oculto; usa --all para verlo)".into(),
            (Lang::Es, _) => {
                format!("(hay otros {n} televisores con Android ocultos; usa --all para verlos)")
            }
            (Lang::Ru, 1) => {
                "(скрыт ещё один телевизор на Android TV; чтобы показать его, используйте --all)"
                    .into()
            }
            (Lang::Ru, _) => format!(
                "(скрыто других телевизоров на Android TV: {n}; чтобы показать, используйте --all)"
            ),
        }
    }
}

/// A "yes" answer in any of the three languages.
pub fn is_yes(answer: &str) -> bool {
    matches!(
        answer.trim().to_lowercase().as_str(),
        "y" | "yes" | "s" | "si" | "sí" | "д" | "да"
    )
}

/// `--lang` value parser: the same tags as everywhere else (`es`, `ES`, `es-MX`...).
pub fn parse_lang(value: &str) -> Result<Lang, String> {
    Lang::from_tag(value).ok_or_else(|| "en, es, ru".to_string())
}

/// Language order:
/// 1. `--lang`;
/// 2. `BRAVIA_MAXX_LANG` (a value that is not en/es/ru is ignored);
/// 3. `LC_ALL` or `LC_MESSAGES` set to `C`/`POSIX` gives English (the usual way to ask for
///    untranslated output);
/// 4. the first supported entry of GNU `LANGUAGE`, then of the first of `LC_ALL`, `LC_MESSAGES`,
///    `LANG` that is set, then of the OS preferred languages. A neutral `LANG` (VS Code sets
///    `LANG=C.UTF-8`) or one we don't have (`ca_ES`) moves on to the OS list, which on macOS
///    and Windows is the user's real choice;
/// 5. English.
fn pick(
    flag: Option<Lang>,
    env: impl Fn(&str) -> Option<String>,
    os_locales: impl Fn() -> Vec<String>,
) -> Lang {
    let set = |var: &str| env(var).filter(|v| !v.is_empty());
    if let Some(lang) = flag.or_else(|| set("BRAVIA_MAXX_LANG").as_deref().and_then(Lang::from_tag))
    {
        return lang;
    }
    let posix = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|var| set(var).map(|tag| (var, tag)));
    if let Some((var, tag)) = &posix
        && *var != "LANG"
        && is_neutral(tag)
    {
        return Lang::En;
    }
    let language = set("LANGUAGE").unwrap_or_default();
    language
        .split(':')
        .map(str::to_owned)
        .chain(posix.map(|(_, tag)| tag))
        .chain(std::iter::once(()).flat_map(|()| os_locales()))
        .find_map(|tag| Lang::from_tag(&tag))
        .unwrap_or(Lang::En)
}

/// `C`, `C.UTF-8` and `POSIX` name no language (VS Code's terminal sets `LANG=C.UTF-8`).
fn is_neutral(tag: &str) -> bool {
    let code = tag.split(['.', '@']).next().unwrap_or_default();
    code.eq_ignore_ascii_case("C") || code.eq_ignore_ascii_case("POSIX")
}

/// Finds `--lang X` or `--lang=X` before clap runs, so `--help` is already translated.
pub fn lang_from_args(args: &[OsString]) -> Option<Lang> {
    let mut iter = args.iter().skip(1).map(|a| a.to_string_lossy());
    while let Some(arg) = iter.next() {
        if arg == "--" {
            break;
        }
        if arg == "--lang" {
            return iter.next().as_deref().and_then(Lang::from_tag);
        }
        if let Some(value) = arg.strip_prefix("--lang=") {
            return Lang::from_tag(value);
        }
    }
    None
}

/// Fixed strings. One `Texts` per language, so the compiler checks none is missing.
pub struct Texts {
    // Help
    pub about: &'static str,
    pub usage: &'static str,
    pub commands: &'static str,
    pub options: &'static str,
    pub options_word: &'static str,
    pub command_word: &'static str,
    pub help: &'static str,
    pub version: &'static str,
    pub lang: &'static str,
    pub scan_about: &'static str,
    pub scan_long: &'static str,
    pub scan_wait: &'static str,
    pub seconds_word: &'static str,
    pub scan_all: &'static str,
    pub scan_json: &'static str,
    pub arguments: &'static str,
    pub doctor_about: &'static str,
    pub doctor_long: &'static str,
    pub doctor_tv: &'static str,
    pub tv_word: &'static str,
    pub system_adb: &'static str,
    pub waiting_auth: &'static str,
    pub err_adb_closed: &'static str,
    pub err_not_authorized: &'static str,
    pub err_no_system_adb: &'static str,
    pub err_connect: &'static str,
    pub err_timeout: &'static str,
    pub several_tvs: &'static str,
    pub tvs_found: &'static str,
    pub label_model: &'static str,
    pub label_android: &'static str,
    pub label_patch: &'static str,
    pub label_memory: &'static str,
    pub label_storage: &'static str,
    pub label_home: &'static str,
    pub label_animations: &'static str,
    pub label_apps: &'static str,
    pub build_word: &'static str,
    pub default_word: &'static str,
    pub anim_window: &'static str,
    pub anim_transition: &'static str,
    pub anim_animator: &'static str,
    pub gb: &'static str,
    pub nothing_changed: &'static str,
    pub yes: &'static str,
    pub err_no_answer: &'static str,
    pub err_bad_ip: &'static str,
    pub cancelled: &'static str,
    pub apps_about: &'static str,
    pub apps_long: &'static str,
    pub apps_all: &'static str,
    pub debloat_about: &'static str,
    pub debloat_long: &'static str,
    pub dry_run: &'static str,
    pub only: &'static str,
    pub categories_word: &'static str,
    pub include_caution: &'static str,
    pub profile_help: &'static str,
    pub file_word: &'static str,
    pub err_bad_profile: &'static str,
    pub label_profile: &'static str,
    pub label_tracking: &'static str,
    pub none_active: &'static str,
    pub state_enabled: &'static str,
    pub state_disabled: &'static str,
    pub risk_safe: &'static str,
    pub risk_caution: &'static str,
    pub col_package: &'static str,
    pub col_state: &'static str,
    pub col_category: &'static str,
    pub col_risk: &'static str,
    pub other_apps: &'static str,
    pub yours: &'static str,
    pub no_model_profile: &'static str,
    pub plan_disable: &'static str,
    pub plan_caution: &'static str,
    pub plan_kept: &'static str,
    pub plan_nothing: &'static str,
    pub plan_none: &'static str,
    pub err_read_apps: &'static str,
    pub dry_run_footer: &'static str,
    pub err_needs_yes: &'static str,
    pub err_backup: &'static str,
    pub not_applied: &'static str,
    pub failed_heading: &'static str,
    pub err_read_settings: &'static str,
    pub err_json_needs_yes: &'static str,
    pub tv_changed: &'static str,
    pub backup_invalid: &'static str,
    pub no_backups_any: &'static str,
    pub verb_enable: &'static str,
    pub verb_disable: &'static str,
    pub done: &'static str,
    pub perf_about: &'static str,
    pub perf_long: &'static str,
    pub animations_help: &'static str,
    pub speed_word: &'static str,
    pub measure_help: &'static str,
    pub measure_no_home: &'static str,
    pub label_fps: &'static str,
    pub label_cpu: &'static str,
    pub measure_note: &'static str,
    pub restore_about: &'static str,
    pub restore_long: &'static str,
    pub backup_help: &'static str,
    pub all_help: &'static str,
    pub list_help: &'static str,
    pub no_backups: &'static str,
    pub restore_nothing: &'static str,
    pub measure_nothing_on_screen: &'static str,
    // Output
    pub error: &'static str,
    pub scan_failed: &'static str,
    pub detail: &'static str,
    pub none_android: &'static str,
    pub none_bravia: &'static str,
    pub col_name: &'static str,
    pub col_model: &'static str,
    pub adb_open: &'static str,
    pub adb_closed: &'static str,
    pub hint_closed: &'static str,
    pub hint_open: &'static str,
}

const EN: Texts = Texts {
    about: "Clean up, speed up and restyle Sony BRAVIA Android TVs.",
    usage: "Usage",
    commands: "Commands",
    options: "Options",
    options_word: "OPTIONS",
    command_word: "COMMAND",
    help: "Print help",
    version: "Print version",
    lang: "Language for messages: en, es or ru (default: the system language)",
    scan_about: "Find the TVs on your local network",
    scan_long: "Find the TVs on your local network.\n\n\
        Exits with 0 whether or not a TV is found; with --json an empty list is printed as [].",
    scan_wait: "Seconds to listen for TVs, 1-60 (default: 4)",
    seconds_word: "SECONDS",
    scan_all: "Also list Android TVs that are not Sony BRAVIA",
    scan_json: "Print the result as JSON (the same in every language)",
    arguments: "Arguments",
    doctor_about: "Show a report of a TV (changes nothing)",
    doctor_long: "Show a report of a TV: model, Android version, memory, storage, home screen, animations and apps.\n\nIt only reads; nothing is changed on the TV.",
    doctor_tv: "Name or IP of the TV (not needed if there is only one BRAVIA)",
    tv_word: "TV",
    system_adb: "Use the adb program installed on this computer (and its key) instead of the built-in connection",
    waiting_auth: "Waiting for the TV... If it asks to allow USB debugging, accept with the remote and tick\n\"Always allow from this computer\". If you do not want to allow it, press Ctrl+C here.",
    err_adb_closed: "ADB is closed on this TV.",
    err_not_authorized: "The TV did not allow this computer. Run the command again and, when the TV asks,\naccept with the remote and tick \"Always allow from this computer\".",
    err_no_system_adb: "--system-adb was given, but the adb program is not installed or not in PATH.",
    err_connect: "Could not connect to the TV over ADB",
    err_timeout: "The TV stopped responding.",
    several_tvs: "There are several BRAVIA TVs on the network. Choose one by name or IP:",
    tvs_found: "TVs found:",
    label_model: "Model",
    label_android: "Android",
    label_patch: "Security patch",
    label_memory: "Memory",
    label_storage: "Storage",
    label_home: "Home screen",
    label_animations: "Animations",
    label_apps: "Apps",
    build_word: "build",
    default_word: "default",
    anim_window: "windows",
    anim_transition: "transitions",
    anim_animator: "animator",
    gb: "GB",
    nothing_changed: "Nothing was changed on the TV.",
    yes: "Do not ask for confirmation",
    err_no_answer: "The TV accepts connections on the ADB port but does not answer. Restart the TV and try again.",
    err_bad_ip: "Use the local IPv4 address of the TV (like 192.168.1.30). bravia-maxx only connects to\ndevices on your local network.",
    cancelled: "Cancelled. Nothing was done.",
    apps_about: "List the TV's apps and what the profile says about them (changes nothing)",
    apps_long: "List the TV's apps: those in the profile first, with their state, category, risk and reason.\n\nIt only reads; nothing is changed on the TV.",
    apps_all: "Also list the apps that are not in the profile (--json always includes them)",
    debloat_about: "Disable tracking, ads and useless apps, after showing the plan and asking",
    debloat_long: "Show the plan to disable tracking, ads and useless apps, grouped by category with the reason for each, and apply it after asking.\n\nA backup is saved first; bravia-maxx restore undoes it. Apps are never uninstalled.",
    dry_run: "Only show the plan; change nothing",
    only: "Only these categories, separated by commas: tracking, ads, bloat, launcher",
    categories_word: "CATEGORIES",
    include_caution: "Also include apps marked \"caution\"",
    profile_help: "Use this model profile (a TOML file) instead of the built-in one",
    file_word: "FILE",
    err_bad_profile: "Could not read the profile file",
    label_profile: "Profile",
    label_tracking: "Tracking/ads",
    none_active: "none active",
    state_enabled: "enabled",
    state_disabled: "disabled",
    risk_safe: "safe",
    risk_caution: "caution",
    col_package: "PACKAGE",
    col_state: "STATE",
    col_category: "CATEGORY",
    col_risk: "RISK",
    other_apps: "Other apps (not in the profile):",
    yours: "installed by you",
    no_model_profile: "This model has no tested profile yet: only the apps that are safe on every BRAVIA are used.",
    plan_disable: "To disable",
    plan_caution: "Not included because they need care (add --include-caution):",
    plan_kept: "Kept so the TV keeps a home screen (set another launcher as home first):",
    plan_nothing: "Nothing to disable: every app in the profile is already disabled or not installed.",
    plan_none: "Nothing to disable.",
    err_read_apps: "Could not read the list of apps from the TV",
    dry_run_footer: "Nothing was changed on the TV (--dry-run).",
    err_needs_yes: "This changes the TV, so it needs your confirmation: run it in a terminal, or add --yes.",
    err_backup: "Could not save the backup, so nothing was changed",
    not_applied: "the TV accepted it but did not apply it",
    failed_heading: "These changes failed:",
    err_read_settings: "Could not read the animation settings from the TV, so nothing was changed",
    err_json_needs_yes: "With --json nothing is asked: add --yes to apply the changes, or --dry-run to only see them.",
    tv_changed: "The TV changed while waiting for your answer, so nothing was done. Run it again to see the new plan.",
    backup_invalid: "(unreadable)",
    no_backups_any: "There are no backups yet: bravia-maxx has not changed any TV.",
    verb_enable: "enable",
    verb_disable: "disable",
    done: "Done.",
    perf_about: "Make the TV feel faster: animations at 0.5x (asks first, with a backup)",
    perf_long: "Change the animation speed of the TV (0.5x by default), after showing the change and asking. A backup is saved first; bravia-maxx restore undoes it.\n\nWith --measure, measure how much the home screen uses while idle instead; that changes nothing.",
    animations_help: "Animation speed: 0 (off), 0.5 or 1 (normal)",
    speed_word: "SPEED",
    measure_help: "Measure how much the home screen uses while idle (changes nothing)",
    measure_no_home: "Could not find which app is the home screen",
    label_fps: "Frames while idle",
    label_cpu: "CPU",
    measure_note: "While nobody touches the remote, a home screen should draw 0 frames and use almost no CPU.",
    restore_about: "Put the TV back as it was before the last change (asks first)",
    restore_long: "Put the TV back as it was in a backup: by default, before the last debloat or perf. --all goes back to before the first change bravia-maxx made.\n\nThe current state is saved first, so a restore can be undone too.",
    backup_help: "Restore this backup file instead of the latest one",
    all_help: "Undo every change bravia-maxx made on this TV",
    list_help: "List the backups saved on this computer, of every TV (does not connect)",
    no_backups: "There are no backups of this TV yet: bravia-maxx has not changed anything on it.",
    restore_nothing: "The TV is already as in the backup; nothing to change.",
    measure_nothing_on_screen: "Nothing is on screen (the TV may be in standby or showing its screensaver). Press Home, leave the remote alone and run this again.",
    error: "Error",
    scan_failed: "Could not search the network",
    detail: "technical detail",
    none_android: "No Android TV found. Check that the TV is on and on the same network.",
    none_bravia: "No BRAVIA found. Check that the TV is on and on the same network.",
    col_name: "NAME",
    col_model: "MODEL",
    adb_open: "open",
    adb_closed: "closed",
    hint_closed: "ADB \"closed\": on the TV, open Settings > Device Preferences > About and press Build\n\
        7 times. Then go back to Device Preferences and turn on Developer options > USB debugging.",
    hint_open: "ADB \"open\": the first time this computer connects, the TV asks to allow USB debugging.\n\
        Accept it with the remote and tick \"Always allow from this computer\".",
};

const ES: Texts = Texts {
    about: "Limpia, acelera y renueva el aspecto de los televisores Sony BRAVIA con Android TV.",
    usage: "Uso",
    commands: "Comandos",
    options: "Opciones",
    options_word: "OPCIONES",
    command_word: "COMANDO",
    help: "Muestra la ayuda",
    version: "Muestra la versión",
    lang: "Idioma de los mensajes: en, es o ru (por defecto, el del sistema)",
    scan_about: "Busca los televisores de tu red local",
    scan_long: "Busca los televisores de tu red local.\n\n\
        Termina con código 0 tanto si encuentra alguna TV como si no; con --json, si no hay \
        ninguna, imprime [].",
    scan_wait: "Segundos de búsqueda, de 1 a 60 (por defecto, 4)",
    seconds_word: "SEGUNDOS",
    scan_all: "Muestra también los televisores con Android que no son Sony BRAVIA",
    scan_json: "Imprime el resultado en JSON (igual en todos los idiomas)",
    arguments: "Argumentos",
    doctor_about: "Muestra un informe de una TV (no cambia nada)",
    doctor_long: "Muestra un informe de una TV: modelo, versión de Android, memoria, almacenamiento, pantalla de inicio, animaciones y apps.\n\nSolo lee; no cambia nada en la TV.",
    doctor_tv: "Nombre o IP de la TV (no hace falta si solo hay una BRAVIA)",
    tv_word: "TV",
    system_adb: "Usa el programa adb instalado en este ordenador (y su clave) en vez de la conexión integrada",
    waiting_auth: "Esperando a la TV... Si pide permiso para la depuración USB, acéptalo con el mando y marca\n\"Permitir siempre desde este ordenador\". Si no quieres permitirlo, pulsa Ctrl+C aquí.",
    err_adb_closed: "ADB está cerrado en esta TV.",
    err_not_authorized: "La TV no ha dado permiso a este ordenador. Vuelve a ejecutar el comando y, cuando la TV\npregunte, acepta con el mando y marca \"Permitir siempre desde este ordenador\".",
    err_no_system_adb: "Se ha pedido --system-adb, pero el programa adb no está instalado o no está en el PATH.",
    err_connect: "No se ha podido conectar con la TV por ADB",
    err_timeout: "La TV ha dejado de responder.",
    several_tvs: "Hay varias BRAVIA en la red. Elige una por nombre o IP:",
    tvs_found: "Televisores encontrados:",
    label_model: "Modelo",
    label_android: "Android",
    label_patch: "Parche de seguridad",
    label_memory: "Memoria",
    label_storage: "Almacenamiento",
    label_home: "Pantalla de inicio",
    label_animations: "Animaciones",
    label_apps: "Apps",
    build_word: "compilación",
    default_word: "por defecto",
    anim_window: "ventanas",
    anim_transition: "transiciones",
    anim_animator: "animador",
    gb: "GB",
    nothing_changed: "No se ha cambiado nada en la TV.",
    yes: "No pide confirmación",
    err_no_answer: "La TV acepta conexiones en el puerto de ADB pero no responde. Reinicia la TV y vuelve a intentarlo.",
    err_bad_ip: "Usa la dirección IPv4 local de la TV (como 192.168.1.30). bravia-maxx solo se conecta a\naparatos de tu red local.",
    cancelled: "Cancelado. No se ha hecho nada.",
    apps_about: "Lista las apps de la TV y lo que dice el perfil de ellas (no cambia nada)",
    apps_long: "Lista las apps de la TV: primero las del perfil, con su estado, categoría, riesgo y motivo.\n\nSolo lee; no cambia nada en la TV.",
    apps_all: "Lista también las apps que no están en el perfil (--json las incluye siempre)",
    debloat_about: "Desactiva rastreo, anuncios y apps inútiles, tras enseñar el plan y preguntar",
    debloat_long: "Muestra el plan para desactivar rastreo, anuncios y apps inútiles, agrupado por categoría y con el motivo de cada una, y lo aplica tras preguntar.\n\nAntes guarda una copia de seguridad; bravia-maxx restore lo deshace. Nunca se desinstala ninguna app.",
    dry_run: "Solo muestra el plan; no cambia nada",
    only: "Solo estas categorías, separadas por comas: tracking, ads, bloat, launcher",
    categories_word: "CATEGORÍAS",
    include_caution: "Incluye también las apps marcadas con \"precaución\"",
    profile_help: "Usa este perfil de modelo (un archivo TOML) en vez del integrado",
    file_word: "ARCHIVO",
    err_bad_profile: "No se ha podido leer el archivo de perfil",
    label_profile: "Perfil",
    label_tracking: "Rastreo/anuncios",
    none_active: "ninguna activa",
    state_enabled: "activada",
    state_disabled: "desactivada",
    risk_safe: "segura",
    risk_caution: "precaución",
    col_package: "PAQUETE",
    col_state: "ESTADO",
    col_category: "CATEGORÍA",
    col_risk: "RIESGO",
    other_apps: "Otras apps (no están en el perfil):",
    yours: "instalada por ti",
    no_model_profile: "Este modelo aún no tiene un perfil probado: solo se usan las apps seguras en todas las BRAVIA.",
    plan_disable: "Para desactivar",
    plan_caution: "No incluidas porque requieren precaución (añade --include-caution):",
    plan_kept: "Se mantienen para que la TV conserve una pantalla de inicio (pon antes otro launcher como inicio):",
    plan_nothing: "Nada que desactivar: todas las apps del perfil ya están desactivadas o no están instaladas.",
    plan_none: "Nada que desactivar.",
    err_read_apps: "No se ha podido leer la lista de apps de la TV",
    dry_run_footer: "No se ha cambiado nada en la TV (--dry-run).",
    err_needs_yes: "Esto cambia la TV, así que necesita tu confirmación: ejecútalo en un terminal o añade --yes.",
    err_backup: "No se ha podido guardar la copia de seguridad, así que no se ha cambiado nada",
    not_applied: "la TV lo aceptó pero no lo aplicó",
    failed_heading: "Estos cambios han fallado:",
    err_read_settings: "No se han podido leer los ajustes de animación de la TV, así que no se ha cambiado nada",
    err_json_needs_yes: "Con --json no se pregunta nada: añade --yes para aplicar los cambios o --dry-run para solo verlos.",
    tv_changed: "La TV ha cambiado mientras esperaba tu respuesta, así que no se ha hecho nada. Vuelve a ejecutarlo para ver el plan nuevo.",
    backup_invalid: "(no se puede leer)",
    no_backups_any: "Todavía no hay copias: bravia-maxx no ha cambiado ninguna TV.",
    verb_enable: "activar",
    verb_disable: "desactivar",
    done: "Hecho.",
    perf_about: "Hace que la TV vaya más ágil: animaciones a 0,5x (pregunta antes y guarda una copia)",
    perf_long: "Cambia la velocidad de las animaciones de la TV (0,5x por defecto) tras enseñar el cambio y preguntar. Antes guarda una copia de seguridad; bravia-maxx restore lo deshace.\n\nCon --measure, en cambio, mide cuánto consume la pantalla de inicio en reposo; eso no cambia nada.",
    animations_help: "Velocidad de las animaciones: 0 (sin animaciones), 0.5 o 1 (normal)",
    speed_word: "VELOCIDAD",
    measure_help: "Mide cuánto consume la pantalla de inicio en reposo (no cambia nada)",
    measure_no_home: "No se ha podido saber qué app es la pantalla de inicio",
    label_fps: "Fotogramas en reposo",
    label_cpu: "CPU",
    measure_note: "Mientras nadie toca el mando, una pantalla de inicio debería dibujar 0 fotogramas y casi no usar CPU.",
    restore_about: "Deja la TV como estaba antes del último cambio (pregunta antes)",
    restore_long: "Deja la TV como estaba en una copia de seguridad: por defecto, antes del último debloat o perf. --all vuelve a antes del primer cambio que hizo bravia-maxx.\n\nAntes guarda el estado actual, así que también se puede deshacer una restauración.",
    backup_help: "Restaura este archivo de copia en vez de la última",
    all_help: "Deshace todos los cambios que bravia-maxx hizo en esta TV",
    list_help: "Lista las copias guardadas en este ordenador, de todas las TVs (no se conecta)",
    no_backups: "Todavía no hay copias de esta TV: bravia-maxx no ha cambiado nada en ella.",
    restore_nothing: "La TV ya está como en la copia; no hay nada que cambiar.",
    measure_nothing_on_screen: "No hay nada en pantalla (la TV puede estar en reposo o con el salvapantallas). Pulsa Inicio, no toques el mando y vuelve a ejecutarlo.",
    error: "Error",
    scan_failed: "No se ha podido buscar en la red",
    detail: "detalle técnico",
    none_android: "No se ha encontrado ningún televisor con Android. Comprueba que esté encendido \
        y en la misma red.",
    none_bravia: "No se ha encontrado ninguna BRAVIA. Comprueba que la TV esté encendida y en la \
        misma red.",
    col_name: "NOMBRE",
    col_model: "MODELO",
    adb_open: "abierto",
    adb_closed: "cerrado",
    hint_closed: "ADB \"cerrado\": en la TV, abre Ajustes > Preferencias del dispositivo > Información\n\
        (o Acerca de) y pulsa 7 veces en Compilación. Después vuelve a Preferencias del dispositivo\n\
        y activa Opciones para desarrolladores > Depuración USB.",
    hint_open: "ADB \"abierto\": la primera vez que este ordenador se conecte, la TV pedirá permiso para\n\
        la depuración USB. Acéptalo con el mando y marca \"Permitir siempre desde este ordenador\".",
};

const RU: Texts = Texts {
    about: "Очистка, ускорение и новый облик для телевизоров Sony BRAVIA на Android TV.",
    usage: "Использование",
    commands: "Команды",
    options: "Параметры",
    options_word: "ПАРАМЕТРЫ",
    command_word: "КОМАНДА",
    help: "Показать справку",
    version: "Показать версию",
    lang: "Язык сообщений: en, es или ru (по умолчанию — язык системы)",
    scan_about: "Найти телевизоры в локальной сети",
    scan_long: "Найти телевизоры в локальной сети.\n\n\
        Код выхода 0, даже если телевизор не найден; с --json пустой список выводится как [].",
    scan_wait: "Сколько секунд искать, от 1 до 60 (по умолчанию 4)",
    seconds_word: "СЕКУНДЫ",
    scan_all: "Показать и другие телевизоры на Android TV, не только Sony BRAVIA",
    scan_json: "Вывести результат в формате JSON (одинаков для всех языков)",
    arguments: "Аргументы",
    doctor_about: "Показать отчёт о телевизоре (ничего не меняет)",
    doctor_long: "Показать отчёт о телевизоре: модель, версия Android, память, хранилище, главный экран, анимации и приложения.\n\nТолько читает данные; на телевизоре ничего не меняется.",
    doctor_tv: "Название или IP телевизора (не нужно, если BRAVIA в сети одна)",
    tv_word: "ТВ",
    system_adb: "Использовать программу adb, установленную на компьютере (и её ключ), вместо встроенного подключения",
    waiting_auth: "Ожидание телевизора... Если он запросит разрешение на отладку по USB, подтвердите пультом\nи отметьте «Всегда разрешать отладку с этого компьютера». Если не хотите разрешать, нажмите здесь Ctrl+C.",
    err_adb_closed: "На этом телевизоре ADB закрыт.",
    err_not_authorized: "Телевизор не разрешил подключение этого компьютера. Запустите команду ещё раз и, когда\nтелевизор спросит, подтвердите пультом и отметьте «Всегда разрешать отладку с этого компьютера».",
    err_no_system_adb: "Указан --system-adb, но программа adb не установлена или её нет в PATH.",
    err_connect: "Не удалось подключиться к телевизору по ADB",
    err_timeout: "Телевизор перестал отвечать.",
    several_tvs: "В сети несколько телевизоров BRAVIA. Укажите нужный по названию или IP:",
    tvs_found: "Найденные телевизоры:",
    label_model: "Модель",
    label_android: "Android",
    label_patch: "Патч безопасности",
    label_memory: "Память",
    label_storage: "Хранилище",
    label_home: "Главный экран",
    label_animations: "Анимации",
    label_apps: "Приложения",
    build_word: "сборка",
    default_word: "по умолчанию",
    anim_window: "окна",
    anim_transition: "переходы",
    anim_animator: "аниматор",
    gb: "ГБ",
    nothing_changed: "На телевизоре ничего не изменено.",
    yes: "Не спрашивать подтверждение",
    err_no_answer: "Телевизор принимает подключения на порту ADB, но не отвечает. Перезапустите телевизор и попробуйте снова.",
    err_bad_ip: "Укажите локальный IPv4-адрес телевизора (например, 192.168.1.30). bravia-maxx подключается\nтолько к устройствам в вашей локальной сети.",
    cancelled: "Отменено. Ничего не сделано.",
    apps_about: "Показать приложения телевизора и что о них говорит профиль (ничего не меняет)",
    apps_long: "Показать приложения телевизора: сначала из профиля, с состоянием, категорией, риском и причиной.\n\nТолько читает данные; на телевизоре ничего не меняется.",
    apps_all: "Показать также приложения, которых нет в профиле (в --json они есть всегда)",
    debloat_about: "Отключить слежку, рекламу и ненужные приложения, показав план и спросив подтверждение",
    debloat_long: "Показать план отключения слежки, рекламы и ненужных приложений по категориям, с причиной для каждого, и применить его после подтверждения.\n\nСначала сохраняется резервная копия; bravia-maxx restore всё отменяет. Приложения никогда не удаляются.",
    dry_run: "Только показать план, ничего не меняя",
    only: "Только эти категории через запятую: tracking, ads, bloat, launcher",
    categories_word: "КАТЕГОРИИ",
    include_caution: "Добавить в план и приложения с пометкой «осторожно»",
    profile_help: "Использовать этот профиль модели (файл TOML) вместо встроенного",
    file_word: "ФАЙЛ",
    err_bad_profile: "Не удалось прочитать файл профиля",
    label_profile: "Профиль",
    label_tracking: "Слежка/реклама",
    none_active: "активных нет",
    state_enabled: "включено",
    state_disabled: "отключено",
    risk_safe: "безопасно",
    risk_caution: "осторожно",
    col_package: "ПАКЕТ",
    col_state: "СОСТОЯНИЕ",
    col_category: "КАТЕГОРИЯ",
    col_risk: "РИСК",
    other_apps: "Другие приложения (нет в профиле):",
    yours: "установлено вами",
    no_model_profile: "Для этой модели ещё нет проверенного профиля: используются только приложения, безопасные для всех BRAVIA.",
    plan_disable: "Отключить",
    plan_caution: "Не вошли в план, так как требуют осторожности (добавьте --include-caution):",
    plan_kept: "Оставлены, чтобы у телевизора был главный экран (сначала назначьте главным экраном другой лаунчер):",
    plan_nothing: "Отключать нечего: все приложения из профиля уже отключены или не установлены.",
    plan_none: "Отключать нечего.",
    err_read_apps: "Не удалось прочитать список приложений телевизора",
    dry_run_footer: "На телевизоре ничего не изменено (--dry-run).",
    err_needs_yes: "Эта команда меняет телевизор, поэтому нужно подтверждение: запустите её в терминале или добавьте --yes.",
    err_backup: "Не удалось сохранить резервную копию, поэтому ничего не изменено",
    not_applied: "телевизор принял изменение, но не применил его",
    failed_heading: "Эти изменения не удались:",
    err_read_settings: "Не удалось прочитать настройки анимации телевизора, поэтому ничего не изменено",
    err_json_needs_yes: "С --json ничего не спрашивается: добавьте --yes, чтобы применить изменения, или --dry-run, чтобы только посмотреть их.",
    tv_changed: "Телевизор изменился, пока ожидался ответ, поэтому ничего не сделано. Запустите команду снова, чтобы увидеть новый план.",
    backup_invalid: "(не читается)",
    no_backups_any: "Резервных копий пока нет: bravia-maxx ещё не менял ни один телевизор.",
    verb_enable: "включить",
    verb_disable: "отключить",
    done: "Готово.",
    perf_about: "Ускорить отклик телевизора: анимации 0,5x (с подтверждением и резервной копией)",
    perf_long: "Изменить скорость анимаций телевизора (по умолчанию 0,5x), показав изменение и спросив подтверждение. Сначала сохраняется резервная копия; bravia-maxx restore всё отменяет.\n\nС --measure вместо этого измеряет, сколько ресурсов главный экран тратит в простое; ничего не меняется.",
    animations_help: "Скорость анимаций: 0 (без анимаций), 0.5 или 1 (обычная)",
    speed_word: "СКОРОСТЬ",
    measure_help: "Измерить, сколько ресурсов главный экран тратит в простое (ничего не меняет)",
    measure_no_home: "Не удалось определить, какое приложение служит главным экраном",
    label_fps: "Кадры в простое",
    label_cpu: "ЦП",
    measure_note: "Пока пультом никто не пользуется, главный экран должен рисовать 0 кадров и почти не нагружать ЦП.",
    restore_about: "Вернуть телевизор в состояние до последнего изменения (с подтверждением)",
    restore_long: "Вернуть телевизор в состояние из резервной копии: по умолчанию — до последнего debloat или perf. --all возвращает к состоянию до первого изменения bravia-maxx.\n\nСначала сохраняется текущее состояние, так что восстановление тоже можно отменить.",
    backup_help: "Восстановить этот файл копии вместо последней",
    all_help: "Отменить все изменения, сделанные bravia-maxx на этом телевизоре",
    list_help: "Показать копии, сохранённые на этом компьютере, для всех телевизоров (без подключения)",
    no_backups: "Резервных копий этого телевизора пока нет: bravia-maxx ничего на нём не менял.",
    restore_nothing: "Телевизор уже в состоянии из копии; менять нечего.",
    measure_nothing_on_screen: "На экране ничего нет (телевизор может быть в режиме ожидания или показывать заставку). Нажмите «Домой», не трогайте пульт и запустите команду снова.",
    error: "Ошибка",
    scan_failed: "Не удалось выполнить поиск в сети",
    detail: "техническая информация",
    none_android: "Телевизоры на Android TV не найдены. Проверьте, что телевизор включён и \
        подключён к той же сети.",
    none_bravia: "Телевизоры BRAVIA не найдены. Проверьте, что телевизор включён и подключён \
        к той же сети.",
    col_name: "НАЗВАНИЕ",
    col_model: "МОДЕЛЬ",
    adb_open: "открыт",
    adb_closed: "закрыт",
    hint_closed: "ADB «закрыт»: на телевизоре откройте «Настройки» > «Настройки устройства» > \
        «Об устройстве»\nи нажмите 7 раз на пункт «Сборка». Затем вернитесь в «Настройки устройства» \
        и включите\n«Для разработчиков» > «Отладка по USB».",
    hint_open: "ADB «открыт»: при первом подключении этого компьютера телевизор спросит, разрешить ли\n\
        отладку по USB. Подтвердите пультом и отметьте «Всегда разрешать отладку с этого компьютера».",
};

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Lang; 3] = [Lang::En, Lang::Es, Lang::Ru];

    #[test]
    fn reads_locale_tags() {
        assert_eq!(Lang::from_tag("es_ES.UTF-8"), Some(Lang::Es));
        assert_eq!(Lang::from_tag("ru-RU"), Some(Lang::Ru));
        assert_eq!(Lang::from_tag("EN"), Some(Lang::En));
        assert_eq!(Lang::from_tag("en@euro"), Some(Lang::En));
        assert_eq!(Lang::from_tag("de_DE.UTF-8"), None);
        assert_eq!(Lang::from_tag("C"), None);
        assert!(is_neutral("C.UTF-8") && is_neutral("POSIX") && is_neutral("c"));
        assert!(!is_neutral("es_ES.UTF-8"));
        assert_eq!(Lang::from_tag(""), None);
    }

    #[test]
    fn finds_lang_flag_before_parsing() {
        let args = |v: &[&str]| v.iter().map(OsString::from).collect::<Vec<_>>();
        assert_eq!(
            lang_from_args(&args(&["bm", "scan", "--lang", "ru"])),
            Some(Lang::Ru)
        );
        assert_eq!(
            lang_from_args(&args(&["bm", "--lang=es", "scan"])),
            Some(Lang::Es)
        );
        assert_eq!(lang_from_args(&args(&["bm", "scan"])), None);
        assert_eq!(lang_from_args(&args(&["bm", "--lang"])), None);
        assert_eq!(lang_from_args(&args(&["bm", "--", "--lang", "ru"])), None);
    }

    /// Runs `pick` with a fake environment and OS language list.
    fn pick_with(flag: Option<Lang>, vars: &[(&str, &str)], os: &[&str]) -> Lang {
        let env = |name: &str| {
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_string())
        };
        pick(flag, env, || os.iter().map(|s| (*s).to_string()).collect())
    }

    #[test]
    fn language_order() {
        use Lang::{En, Es, Ru};
        // Flag beats the variable, the variable beats the locale.
        assert_eq!(pick_with(Some(Ru), &[("BRAVIA_MAXX_LANG", "es")], &[]), Ru);
        assert_eq!(
            pick_with(None, &[("BRAVIA_MAXX_LANG", "ES"), ("LANG", "ru_RU")], &[]),
            Es
        );
        // An invalid BRAVIA_MAXX_LANG is ignored.
        assert_eq!(
            pick_with(None, &[("BRAVIA_MAXX_LANG", "xx"), ("LANG", "ru_RU")], &[]),
            Ru
        );
        // POSIX order: LC_ALL > LC_MESSAGES > LANG, empty values skipped.
        let vars = [
            ("LC_ALL", ""),
            ("LC_MESSAGES", "es_ES.UTF-8"),
            ("LANG", "ru_RU.UTF-8"),
        ];
        assert_eq!(pick_with(None, &vars, &[]), Es);
        assert_eq!(
            pick_with(None, &[("LC_ALL", "ru_RU"), ("LANG", "es_ES")], &[]),
            Ru
        );
        // LC_ALL=C asks for untranslated output, even on a Spanish system.
        assert_eq!(pick_with(None, &[("LC_ALL", "C")], &["es-ES"]), En);
        assert_eq!(pick_with(None, &[("LC_MESSAGES", "POSIX")], &["ru-RU"]), En);
        // A neutral LANG (VS Code) asks the OS.
        assert_eq!(
            pick_with(None, &[("LANG", "C.UTF-8")], &["es-ES", "en-GB"]),
            Es
        );
        // An unsupported language moves on to the next supported OS language.
        assert_eq!(
            pick_with(None, &[("LANG", "ca_ES.UTF-8")], &["ca-ES", "es-ES"]),
            Es
        );
        // GNU LANGUAGE list: first supported entry.
        assert_eq!(
            pick_with(None, &[("LANGUAGE", "de:ru:en"), ("LANG", "en_US")], &[]),
            Ru
        );
        // Nothing usable: English.
        assert_eq!(pick_with(None, &[("LANG", "de_DE")], &["de-DE"]), En);
        assert_eq!(pick_with(None, &[], &[]), En);
    }

    #[test]
    fn hints_name_the_adb_column_values() {
        for lang in ALL {
            let t = lang.texts();
            assert!(t.hint_closed.contains(t.adb_closed), "{lang:?}");
            assert!(t.hint_open.contains(t.adb_open), "{lang:?}");
        }
    }

    #[test]
    fn yes_in_three_languages() {
        for a in ["y", "YES", " s ", "Sí", "si", "д", "Да"] {
            assert!(is_yes(a), "{a}");
        }
        for a in ["", "n", "no", "нет", "yes please"] {
            assert!(!is_yes(a), "{a}");
        }
    }

    #[test]
    fn plurals() {
        assert!(Lang::En.hidden(1).contains("1 other Android TV hidden"));
        assert!(Lang::En.hidden(3).contains("3 other Android TVs"));
        assert!(Lang::Es.hidden(1).contains("otro televisor"));
        assert!(Lang::Es.hidden(2).contains("otros 2 televisores"));
        assert!(Lang::Ru.hidden(1).contains("ещё один телевизор"));
        assert!(Lang::Ru.only_others_found(1).contains("ещё один телевизор"));
        for lang in ALL {
            assert!(lang.only_others_found(2).contains("--all"));
            assert!(lang.hidden(2).contains("--all"));
        }
    }
}
