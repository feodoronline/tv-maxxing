//! User-facing text in English, Spanish and Russian.
//!
//! Every string the user reads lives here, so a missing translation is a compile error.
//! `--json` output is never translated: scripts and AI agents can rely on it.

use std::ffi::OsString;

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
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

    /// Picks the language: `--lang`, then `BRAVIA_MAXX_LANG`, then the system locale, then English.
    pub fn detect(flag: Option<Lang>) -> Lang {
        flag.or_else(|| env_lang("BRAVIA_MAXX_LANG"))
            .or_else(system_lang)
            .unwrap_or(Lang::En)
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
            Lang::Ru => format!("Ищу телевизоры в сети ({secs} с)..."),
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
            // "…: {n}" avoids Russian plural forms.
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
            (Lang::Ru, _) => format!(
                "(скрыто других телевизоров на Android TV: {n}; чтобы показать, используйте --all)"
            ),
        }
    }
}

fn env_lang(var: &str) -> Option<Lang> {
    std::env::var(var).ok().as_deref().and_then(Lang::from_tag)
}

/// POSIX order (`LC_ALL`, `LC_MESSAGES`, `LANG`): the first one set decides. A language we
/// don't have falls back to English; a neutral locale (`C`, `POSIX`) asks the OS instead
/// (on macOS and Windows the terminal often sets nothing useful).
fn system_lang() -> Option<Lang> {
    let posix = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.is_empty());
    match posix.as_deref() {
        Some(tag) if !is_neutral(tag) => Some(Lang::from_tag(tag).unwrap_or(Lang::En)),
        _ => sys_locale::get_locale().as_deref().and_then(Lang::from_tag),
    }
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
    // Output
    pub error: &'static str,
    pub scan_failed: &'static str,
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
    error: "Error",
    scan_failed: "Could not search the network",
    none_android: "No Android TV found. Check that the TV is on and on the same network.",
    none_bravia: "No BRAVIA found. Check that the TV is on and on the same network.",
    col_name: "NAME",
    col_model: "MODEL",
    adb_open: "open",
    adb_closed: "closed",
    hint_closed: "ADB \"closed\": on the TV, open Settings > Device Preferences > About, press Build\n\
        7 times, then enable Developer options > USB debugging.",
    hint_open: "ADB \"open\": the first time this computer connects, the TV asks to allow USB\n\
        debugging. Accept it with the remote (tick \"Always allow\").",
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
        Termina con código 0 encuentre o no alguna TV; con --json, si no hay ninguna, imprime [].",
    scan_wait: "Segundos de búsqueda, de 1 a 60 (por defecto, 4)",
    seconds_word: "SEGUNDOS",
    scan_all: "Muestra también los televisores con Android que no son Sony BRAVIA",
    scan_json: "Imprime el resultado en JSON (igual en todos los idiomas)",
    error: "Error",
    scan_failed: "No se ha podido buscar en la red",
    none_android: "No se ha encontrado ningún televisor con Android. Comprueba que esté encendido \
        y en la misma red.",
    none_bravia: "No se ha encontrado ninguna BRAVIA. Comprueba que la TV esté encendida y en la \
        misma red.",
    col_name: "NOMBRE",
    col_model: "MODELO",
    adb_open: "abierto",
    adb_closed: "cerrado",
    hint_closed: "ADB \"cerrado\": en la TV, abre Ajustes > Preferencias del dispositivo > \
        Información,\npulsa 7 veces en Compilación y activa Opciones para desarrolladores > \
        Depuración USB.",
    hint_open: "ADB \"abierto\": la primera vez que este ordenador se conecte, la TV pedirá \
        permiso\npara la depuración USB. Acéptalo con el mando (marca \"Permitir siempre\").",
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
    scan_json: "Вывести результат в JSON (одинаковый для всех языков)",
    error: "Ошибка",
    scan_failed: "Не удалось выполнить поиск в сети",
    none_android: "Телевизоры на Android TV не найдены. Проверьте, что телевизор включён и \
        подключён к той же сети.",
    none_bravia: "Телевизоры BRAVIA не найдены. Проверьте, что телевизор включён и подключён \
        к той же сети.",
    col_name: "НАЗВАНИЕ",
    col_model: "МОДЕЛЬ",
    adb_open: "открыт",
    adb_closed: "закрыт",
    hint_closed: "ADB «закрыт»: на телевизоре откройте Настройки > Настройки устройства > \
        Об устройстве,\nнажмите 7 раз на «Сборка», затем включите «Для разработчиков» > \
        «Отладка по USB».",
    hint_open: "ADB «открыт»: при первом подключении этого компьютера телевизор спросит, \
        разрешить ли\nотладку по USB. Подтвердите пультом (отметьте «Всегда разрешать»).",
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

    #[test]
    fn flag_wins_over_everything() {
        assert_eq!(Lang::detect(Some(Lang::Ru)), Lang::Ru);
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
    fn plurals() {
        assert!(Lang::En.hidden(1).contains("1 other Android TV hidden"));
        assert!(Lang::En.hidden(3).contains("3 other Android TVs"));
        assert!(Lang::Es.hidden(1).contains("otro televisor"));
        assert!(Lang::Es.hidden(2).contains("otros 2 televisores"));
        for lang in ALL {
            assert!(lang.only_others_found(2).contains("--all"));
            assert!(lang.hidden(2).contains("--all"));
        }
    }
}
