mod actions;
mod adb;
mod backup;
mod changes;
mod device;
mod discovery;
mod i18n;
mod known;
mod profile;
mod report;
mod session;
mod target;

use std::ffi::OsString;
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{Context, Result};
use clap::{ArgAction, CommandFactory, FromArgMatches, Parser, Subcommand};

use i18n::{Lang, Texts};
use report::cell;
use session::TvArgs;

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
    Doctor {
        #[command(flatten)]
        args: TvArgs,
    },
    Apps {
        #[command(flatten)]
        args: TvArgs,
        #[arg(long)]
        all: bool,
    },
    Debloat {
        #[command(flatten)]
        args: TvArgs,
        #[arg(long)]
        dry_run: bool,
        #[arg(long, value_parser = profile::parse_categories)]
        only: Option<profile::Categories>,
        #[arg(long)]
        include_caution: bool,
    },
    Perf {
        #[command(flatten)]
        args: TvArgs,
        #[arg(long, default_value = "0.5", value_parser = parse_speed)]
        animations: changes::Scale,
        #[arg(long, conflicts_with_all = ["animations", "dry_run"])]
        measure: bool,
        #[arg(long)]
        dry_run: bool,
    },
    Restore {
        #[command(flatten)]
        args: TvArgs,
        #[arg(long)]
        backup: Option<std::path::PathBuf>,
        #[arg(long, conflicts_with = "backup")]
        all: bool,
        #[arg(long)]
        list: bool,
        #[arg(long)]
        dry_run: bool,
    },
}

/// `--animations`: 0 (off), 0.5 or 1.
fn parse_speed(value: &str) -> Result<changes::Scale, String> {
    match value.replace(',', ".").as_str() {
        "0" => Ok(0.0),
        "0.5" => Ok(0.5),
        "1" => Ok(1.0),
        _ => Err("0, 0.5, 1".into()),
    }
    .and_then(|v| changes::Scale::new(v).map_err(|e| e.to_string()))
}

/// Puts the help texts of `lang` into the clap command.
fn localize(cmd: clap::Command, lang: Lang) -> clap::Command {
    let t = lang.texts();
    let leaf = format!(
        "{{about-with-newline}}\n{}: {{usage}}\n\n{}:\n{{options}}\n",
        t.usage, t.options
    );
    let leaf_with_args = format!(
        "{{about-with-newline}}\n{}: {{usage}}\n\n{}:\n{{positionals}}\n\n{}:\n{{options}}\n",
        t.usage, t.arguments, t.options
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
        .mut_subcommand("doctor", |s| {
            tv_command(
                s,
                t,
                "doctor",
                &leaf_with_args,
                t.doctor_about,
                t.doctor_long,
            )
        })
        .mut_subcommand("apps", |s| {
            tv_command(s, t, "apps", &leaf_with_args, t.apps_about, t.apps_long)
                .mut_arg("all", |a| a.help(t.apps_all))
        })
        .mut_subcommand("debloat", |s| {
            tv_command(
                s,
                t,
                "debloat",
                &leaf_with_args,
                t.debloat_about,
                t.debloat_long,
            )
            .mut_arg("dry_run", |a| a.help(t.dry_run))
            .mut_arg("only", |a| a.help(t.only).value_name(t.categories_word))
            .mut_arg("include_caution", |a| a.help(t.include_caution))
        })
        .mut_subcommand("perf", |s| {
            tv_command(s, t, "perf", &leaf_with_args, t.perf_about, t.perf_long)
                .mut_arg("animations", |a| {
                    a.help(t.animations_help)
                        .value_name(t.speed_word)
                        .hide_default_value(true)
                })
                .mut_arg("measure", |a| a.help(t.measure_help))
                .mut_arg("dry_run", |a| a.help(t.dry_run))
        })
        .mut_subcommand("restore", |s| {
            tv_command(
                s,
                t,
                "restore",
                &leaf_with_args,
                t.restore_about,
                t.restore_long,
            )
            .mut_arg("backup", |a| a.help(t.backup_help).value_name(t.file_word))
            .mut_arg("all", |a| a.help(t.all_help))
            .mut_arg("list", |a| a.help(t.list_help))
            .mut_arg("dry_run", |a| a.help(t.dry_run))
        })
}

/// Help texts of the options every TV command shares (`TvArgs`).
fn tv_command(
    s: clap::Command,
    t: &'static Texts,
    name: &str,
    template: &str,
    about: &'static str,
    long: &'static str,
) -> clap::Command {
    s.about(about)
        .long_about(long)
        .help_template(template.to_string())
        .override_usage(format!(
            "bravia-maxx {name} [{}] [{}]",
            t.options_word, t.tv_word
        ))
        .mut_arg("tv", |a| a.help(t.doctor_tv).value_name(t.tv_word))
        .mut_arg("json", |a| a.help(t.scan_json))
        .mut_arg("system_adb", |a| a.help(t.system_adb))
        .mut_arg("yes", |a| a.help(t.yes))
        .mut_arg("profile", |a| {
            a.help(t.profile_help).value_name(t.file_word)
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
        Command::Doctor { args } => doctor(lang, &args),
        Command::Apps { args, all } => apps(lang, &args, all),
        Command::Debloat {
            args,
            dry_run,
            only,
            include_caution,
        } => actions::debloat::run(lang, &args, only.as_ref(), include_caution, dry_run),
        Command::Perf {
            args,
            animations,
            measure,
            dry_run,
        } => {
            if measure {
                actions::perf::run_measure(lang, &args)
            } else {
                actions::perf::run(lang, &args, animations, dry_run)
            }
        }
        Command::Restore {
            args,
            backup,
            all,
            list,
            dry_run,
        } => actions::restore::run(
            lang,
            &args,
            &actions::restore::Options {
                backup,
                all,
                list,
                dry_run,
            },
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        // The command already printed what failed.
        Err(e) if e.is::<actions::AlreadyReported>() => ExitCode::FAILURE,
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

fn doctor(lang: Lang, args: &TvArgs) -> Result<()> {
    let s = session::open(lang, args)?;
    let report = report::Report::new(&s.tv, &s.info, &s.profiles);
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!("{}", report::render(lang, &report, &s.profiles));
    }
    Ok(())
}

fn apps(lang: Lang, args: &TvArgs, all: bool) -> Result<()> {
    let s = session::open(lang, args)?;
    let packages = s
        .info
        .packages
        .as_ref()
        .context(lang.texts().err_read_apps)?;
    let report = actions::apps::build(&s.tv, &s.profiles, packages);
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        let who = session::describe(&s.tv);
        println!(
            "{}",
            actions::apps::render(lang, &who, &s.profiles, &report, all)
        );
    }
    Ok(())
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
            for sub in ["scan", "doctor", "apps", "debloat", "perf", "restore"] {
                let help = cmd
                    .find_subcommand_mut(sub)
                    .unwrap()
                    .render_long_help()
                    .to_string();
                assert!(help.contains(word), "{lang:?} {sub}: {help}");
                assert!(
                    help.contains("--lang"),
                    "{lang:?} {sub}: global --lang missing"
                );
                assert!(help.contains(lang.texts().scan_json), "{lang:?} {sub}");
            }
        }
    }

    #[test]
    fn debloat_options_parse() {
        let m = localize(Cli::command(), Lang::En)
            .try_get_matches_from([
                "bravia-maxx",
                "debloat",
                "--dry-run",
                "--only",
                "tracking,ads",
                "Salon",
            ])
            .unwrap();
        let Command::Debloat { args, only, .. } = Cli::from_arg_matches(&m).unwrap().command else {
            panic!("not debloat");
        };
        assert_eq!(args.tv.as_deref(), Some("Salon"));
        assert_eq!(only.unwrap().0.len(), 2);
        assert!(
            localize(Cli::command(), Lang::En)
                .try_get_matches_from(["bravia-maxx", "debloat", "--only", "spyware"])
                .is_err()
        );
    }

    #[test]
    fn measure_takes_no_change_options() {
        let parse = |args: &[&str]| {
            localize(Cli::command(), Lang::En)
                .try_get_matches_from(["bravia-maxx", "perf"].iter().chain(args))
                .is_ok()
        };
        assert!(parse(&["--measure"]), "the default speed is not a conflict");
        assert!(!parse(&["--measure", "--dry-run"]));
        assert!(!parse(&["--measure", "--animations", "1"]));
        assert!(parse(&["--animations", "1", "--dry-run"]));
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
