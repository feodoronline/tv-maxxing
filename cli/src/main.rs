mod adb;
mod device;
mod discovery;
mod i18n;
mod known;
mod report;
mod target;

use std::ffi::OsString;
use std::io::{BufRead, IsTerminal};
use std::net::IpAddr;
use std::process::ExitCode;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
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
    Doctor {
        tv: Option<String>,
        #[arg(long)]
        json: bool,
        #[arg(long)]
        system_adb: bool,
        #[arg(long, short)]
        yes: bool,
    },
}

/// How long `doctor` and the other commands listen for TVs when none is named by IP.
const FIND_WAIT: Duration = Duration::from_secs(4);
/// Reading the TV takes about a second; this only catches a TV that stops answering.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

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
            s.about(t.doctor_about)
                .long_about(t.doctor_long)
                .help_template(leaf_with_args)
                .override_usage(format!(
                    "bravia-maxx doctor [{}] [{}]",
                    t.options_word, t.tv_word
                ))
                .mut_arg("tv", |a| a.help(t.doctor_tv).value_name(t.tv_word))
                .mut_arg("json", |a| a.help(t.scan_json))
                .mut_arg("system_adb", |a| a.help(t.system_adb))
                .mut_arg("yes", |a| a.help(t.yes))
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
        Command::Doctor {
            tv,
            json,
            system_adb,
            yes,
        } => doctor(lang, tv.as_deref(), json, system_adb, yes),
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

fn doctor(lang: Lang, query: Option<&str>, json: bool, system_adb: bool, yes: bool) -> Result<()> {
    let t = lang.texts();
    let (tv, named_by_ip) = find_tv(lang, query, json)?;
    let who = describe(&tv);
    if !named_by_ip && !yes && !known::is_known(tv.ip, tv.name.as_deref()) {
        confirm_first_connection(lang, &who)?;
    }
    if !json {
        eprintln!("{}", lang.connecting(&who));
    }

    let shell = adb::connect(tv.ip, system_adb, &|| eprintln!("{}", t.waiting_auth))
        .map_err(|e| connect_error(lang, e))?;
    // Not being able to save it only means the question comes again next time.
    let _ = known::remember(tv.ip, tv.name.as_deref());
    let info = with_timeout(READ_TIMEOUT, move || device::collect(shell.as_ref()))
        .ok_or_else(|| anyhow!(t.err_timeout))?
        .context(t.err_connect)?;

    if json {
        let report = report::Report {
            tv: &tv,
            device: &info,
        };
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!("{}", report::render(lang, &tv, &info));
    }
    Ok(())
}

/// "KD-65AG8 (192.168.1.30)", or just the address when the TV has no name.
fn describe(tv: &discovery::Tv) -> String {
    let (label, ip) = (report::tv_label(tv), tv.ip.to_string());
    if label == ip {
        ip
    } else {
        format!("{label} ({ip})")
    }
}

/// Asks before connecting for the first time to a TV that was found on the network: anything
/// on the LAN can answer mDNS as a "BRAVIA". Without a terminal to ask, it refuses.
fn confirm_first_connection(lang: Lang, who: &str) -> Result<()> {
    let t = lang.texts();
    if !std::io::stdin().is_terminal() {
        bail!(lang.confirm_needed(who));
    }
    eprint!("{} ", lang.confirm_first(who));
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    if i18n::is_yes(&answer) {
        Ok(())
    } else {
        bail!(t.cancelled)
    }
}

/// The TV a command acts on: the IP given, the TV with the name given, or the only BRAVIA.
/// The flag says whether the user gave the IP (then no confirmation is needed).
fn find_tv(lang: Lang, query: Option<&str>, quiet: bool) -> Result<(discovery::Tv, bool)> {
    let t = lang.texts();
    if let Some(ip) = query.and_then(|q| q.trim().parse::<IpAddr>().ok()) {
        if !is_allowed_target(ip) {
            bail!(t.err_bad_ip);
        }
        return Ok((discovery::probe_ip(ip), true));
    }
    if !quiet {
        eprintln!("{}", lang.searching(FIND_WAIT.as_secs()));
    }
    let tvs = discovery::scan(FIND_WAIT).context(t.scan_failed)?;
    match target::choose(query, tvs) {
        target::Choice::One(tv) => Ok((*tv, false)),
        target::Choice::NoneFound => bail!(t.none_bravia),
        target::Choice::Several(tvs) => bail!("{}\n{}", t.several_tvs, tv_list(&tvs)),
        target::Choice::NoMatch(tvs) => {
            let wanted = discovery::clean(query.unwrap_or_default());
            if tvs.is_empty() {
                bail!(lang.no_match(&wanted))
            }
            bail!(
                "{}\n{}\n{}",
                lang.no_match(&wanted),
                t.tvs_found,
                tv_list(&tvs)
            )
        }
    }
}

/// Only IPv4 addresses of the local network (or this computer, for an emulator).
fn is_allowed_target(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => discovery::is_local(v4) || v4.is_loopback(),
        IpAddr::V6(_) => false,
    }
}

fn tv_list(tvs: &[discovery::Tv]) -> String {
    tvs.iter()
        .map(|tv| format!("  {:<24} {}", cell(&report::tv_label(tv), 24), tv.ip))
        .collect::<Vec<_>>()
        .join("\n")
}

fn connect_error(lang: Lang, e: adb::ConnectError) -> anyhow::Error {
    let t = lang.texts();
    match e {
        adb::ConnectError::PortClosed => anyhow!("{}\n\n{}", t.err_adb_closed, t.hint_closed),
        adb::ConnectError::NotAuthorized => anyhow!(t.err_not_authorized),
        adb::ConnectError::NoSystemAdb => anyhow!(t.err_no_system_adb),
        adb::ConnectError::NoAnswer => anyhow!(t.err_no_answer),
        adb::ConnectError::Failed(e) => e.context(t.err_connect),
    }
}

/// Runs `f` on another thread and gives up after `limit` (the thread is left behind).
fn with_timeout<T: Send + 'static>(
    limit: Duration,
    f: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let _ = tx.send(f());
    });
    rx.recv_timeout(limit).ok()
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
    fn only_local_ipv4_targets() {
        for ok in [
            "192.168.1.30",
            "10.0.0.2",
            "172.16.5.4",
            "169.254.1.1",
            "127.0.0.1",
        ] {
            assert!(is_allowed_target(ok.parse().unwrap()), "{ok}");
        }
        for bad in ["8.8.8.8", "1.1.1.1", "fe80::1", "fd00::1", "::1"] {
            assert!(!is_allowed_target(bad.parse().unwrap()), "{bad}");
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
