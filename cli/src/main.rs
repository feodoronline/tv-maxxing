mod discovery;
mod i18n;

use std::ffi::OsString;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result};
use clap::{ArgAction, CommandFactory, FromArgMatches, Parser, Subcommand};

use i18n::Lang;

// Help texts live in i18n.rs; `localize` puts them in place for the chosen language.
#[derive(Parser)]
#[command(
    name = "bravia-maxx",
    version,
    disable_help_flag = true,
    disable_version_flag = true,
    disable_help_subcommand = true,
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
    #[arg(long, global = true, value_name = "en|es|ru", value_parser = i18n::parse_lang)]
    lang: Option<Lang>,
    #[arg(short, long, global = true, action = ArgAction::Help)]
    help: Option<bool>,
    #[arg(short = 'V', long, action = ArgAction::Version)]
    version: Option<bool>,
}

#[derive(Subcommand)]
enum Command {
    Scan {
        #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u64).range(1..=60))]
        wait: u64,
        #[arg(long)]
        all: bool,
        #[arg(long)]
        json: bool,
    },
}

/// Puts the help texts of `lang` into the clap command.
fn localize(cmd: clap::Command, lang: Lang) -> clap::Command {
    let t = lang.texts();
    let leaf = format!(
        "{{about-with-newline}}\n{}: {{usage}}\n\n{}:\n{{options}}\n",
        t.usage, t.options
    );
    let root = format!(
        "{{about-with-newline}}\n{}: {{usage}}\n\n{}:\n{{subcommands}}\n\n{}:\n{{options}}\n",
        t.usage, t.commands, t.options
    );
    cmd.about(t.about)
        .help_template(root)
        .override_usage(format!(
            "bravia-maxx [{}] <{}>",
            t.options_word, t.command_word
        ))
        .mut_arg("lang", |a| a.help(t.lang).display_order(100))
        .mut_arg("help", |a| a.help(t.help).display_order(101))
        .mut_arg("version", |a| a.help(t.version).display_order(102))
        .mut_subcommand("scan", |s| {
            s.about(t.scan_about)
                .long_about(t.scan_long)
                .help_template(leaf)
                .override_usage(format!("bravia-maxx scan [{}]", t.options_word))
                .mut_arg("wait", |a| {
                    a.help(t.scan_wait)
                        .value_name(t.seconds_word)
                        .hide_default_value(true)
                })
                .mut_arg("all", |a| a.help(t.scan_all))
                .mut_arg("json", |a| a.help(t.scan_json))
        })
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().collect();
    let lang = Lang::detect(i18n::lang_from_args(&args));
    let matches = localize(Cli::command(), lang).get_matches_from(args);
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    let lang = cli.lang.unwrap_or(lang);

    let result = match cli.command {
        Command::Scan { wait, all, json } => scan(lang, wait, all, json),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // The top message is translated; the causes below it come from the OS or
            // libraries, so they are shown as a technical detail.
            let t = lang.texts();
            eprintln!("{}: {e}", t.error);
            let causes: Vec<String> = e.chain().skip(1).map(ToString::to_string).collect();
            if !causes.is_empty() {
                eprintln!("  ({}: {})", t.detail, causes.join(": "));
            }
            ExitCode::FAILURE
        }
    }
}

fn scan(lang: Lang, wait: u64, all: bool, json: bool) -> Result<()> {
    let t = lang.texts();
    if !json {
        eprintln!("{}", lang.searching(wait));
    }
    let found = discovery::scan(Duration::from_secs(wait)).context(t.scan_failed)?;
    let hidden = if all {
        0
    } else {
        found.iter().filter(|tv| !tv.is_bravia).count()
    };
    let tvs: Vec<_> = found.into_iter().filter(|tv| all || tv.is_bravia).collect();

    if json {
        println!("{}", serde_json::to_string_pretty(&tvs)?);
        return Ok(());
    }

    if tvs.is_empty() {
        if all {
            println!("{}", t.none_android);
        } else if hidden > 0 {
            println!("{}", lang.only_others_found(hidden));
        } else {
            println!("{}", t.none_bravia);
        }
        return Ok(());
    }

    println!("{:<24} {:<18} {:<16} ADB", t.col_name, t.col_model, "IP");
    for tv in &tvs {
        let model = tv
            .model
            .as_deref()
            .or(tv.cast_model.as_deref())
            .unwrap_or("-");
        let adb = if tv.adb_open {
            t.adb_open
        } else {
            t.adb_closed
        };
        println!(
            "{:<24} {:<18} {:<16} {adb}",
            cell(tv.name.as_deref().unwrap_or("-"), 24),
            cell(model, 18),
            tv.ip.to_string()
        );
    }
    if hidden > 0 {
        println!("{}", lang.hidden(hidden));
    }

    if tvs.iter().any(|tv| !tv.adb_open) {
        println!("\n{}", t.hint_closed);
    }
    if tvs.iter().any(|tv| tv.adb_open) {
        println!("\n{}", t.hint_open);
    }
    Ok(())
}

/// Fits a value into a table column, marking it with "…" when it is cut.
/// The full value is still available with --json.
fn cell(s: &str, width: usize) -> String {
    if s.chars().count() <= width {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(width - 1).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cell_truncates_long_values() {
        assert_eq!(cell("KD-65AG8", 18), "KD-65AG8");
        assert_eq!(cell("A very long TV name here", 10), "A very lo…");
        assert_eq!(cell("A very lo…", 10).chars().count(), 10);
    }

    #[test]
    fn help_is_valid_and_translated_in_every_language() {
        for (lang, word) in [
            (Lang::En, "Options"),
            (Lang::Es, "Opciones"),
            (Lang::Ru, "Параметры"),
        ] {
            localize(Cli::command(), lang).debug_assert();
            let mut cmd = localize(Cli::command(), lang);
            cmd.build();
            let help = cmd
                .find_subcommand_mut("scan")
                .unwrap()
                .render_long_help()
                .to_string();
            assert!(help.contains(word), "{lang:?}: {help}");
            assert!(help.contains("--lang"), "{lang:?}: global --lang missing");
            assert!(help.contains(lang.texts().scan_json), "{lang:?}");
        }
    }

    #[test]
    fn lang_flag_accepts_the_same_tags_as_the_environment() {
        for (value, lang) in [
            ("es", Lang::Es),
            ("ES", Lang::Es),
            ("es-MX", Lang::Es),
            ("ru", Lang::Ru),
        ] {
            let m = localize(Cli::command(), Lang::En)
                .try_get_matches_from(["bravia-maxx", "scan", "--lang", value])
                .unwrap();
            assert_eq!(
                Cli::from_arg_matches(&m).unwrap().lang,
                Some(lang),
                "{value}"
            );
        }
        assert!(
            localize(Cli::command(), Lang::En)
                .try_get_matches_from(["bravia-maxx", "scan", "--lang", "de"])
                .is_err()
        );
    }
}
