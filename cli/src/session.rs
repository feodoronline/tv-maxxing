//! What every command that talks to a TV does first: pick the TV, confirm it the first time,
//! connect over ADB and read its state.

use std::io::{BufRead, IsTerminal};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};

use crate::adb::{self, Shell};
use crate::device::{self, DeviceInfo};
use crate::discovery::{self, Tv};
use crate::i18n::{self, Lang};
use crate::profile::{self, Selection};
use crate::report::{cell, tv_label};
use crate::{known, target};

/// How long commands listen for TVs when none is named by IP.
const FIND_WAIT: Duration = Duration::from_secs(4);
/// Reading the TV takes about a second; this only catches a TV that stops answering.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Options shared by `doctor`, `apps` and `debloat`.
#[derive(clap::Args, Debug)]
pub struct TvArgs {
    pub tv: Option<String>,
    #[arg(long)]
    pub json: bool,
    #[arg(long)]
    pub system_adb: bool,
    #[arg(long, short)]
    pub yes: bool,
    #[arg(long)]
    pub profile: Option<PathBuf>,
}

/// A connected TV and what it reported.
pub struct Session {
    pub tv: Tv,
    pub info: DeviceInfo,
    pub profiles: Selection,
    lang: Lang,
    /// Taken while a command runs on another thread (see `with_shell`).
    shell: Option<Box<dyn Shell>>,
}

/// Applying a batch of changes takes a few seconds; this only catches a TV that stops answering.
const APPLY_TIMEOUT: Duration = Duration::from_secs(120);

impl Session {
    /// Runs `f` with the TV's shell on another thread, giving up if the TV stops answering.
    pub fn with_shell<T: Send + 'static>(
        &mut self,
        f: impl FnOnce(&dyn Shell) -> T + Send + 'static,
    ) -> Result<T> {
        let t = self.lang.texts();
        let shell = self.shell.take().ok_or_else(|| anyhow!(t.err_timeout))?;
        let (shell, out) = with_timeout(APPLY_TIMEOUT, move || {
            let out = f(shell.as_ref());
            (shell, out)
        })
        .ok_or_else(|| anyhow!(t.err_timeout))?;
        self.shell = Some(shell);
        Ok(out)
    }

    /// Reads the TV again, to check what a change did.
    pub fn reread(&mut self) -> Result<()> {
        let t = self.lang.texts();
        self.info = self
            .with_shell(|sh| device::collect(sh))?
            .context(t.err_connect)?;
        Ok(())
    }

    /// The installed packages, or an error if the TV did not give them.
    pub fn packages(&self) -> Result<&device::Packages> {
        self.info
            .packages
            .as_ref()
            .context(self.lang.texts().err_read_apps)
    }

    /// Fails unless the animation settings were read: changes and backups are never built
    /// from a guess.
    pub fn check_settings(&self) -> Result<()> {
        if self.info.animation_scales.is_none() {
            bail!(self.lang.texts().err_read_settings);
        }
        Ok(())
    }
}

/// Asks before changing the TV and returns whether it asked: the TV may have changed during
/// the question, so the caller reads it again. `--yes` skips the question; without a terminal
/// and without `--yes`, nothing is changed. With `--json` the plan was not shown, so it never
/// asks: `--yes` is required.
pub fn confirm(lang: Lang, question: &str, args: &TvArgs) -> Result<bool> {
    if args.yes {
        return Ok(false);
    }
    if args.json {
        bail!(lang.texts().err_json_needs_yes);
    }
    if !std::io::stdin().is_terminal() {
        bail!(lang.texts().err_needs_yes);
    }
    eprint!("{question} ");
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    if i18n::is_yes(&answer) {
        Ok(true)
    } else {
        bail!(lang.texts().cancelled)
    }
}

/// Picks the TV, connects, reads it and chooses its profiles. Prints progress to stderr
/// unless `--json` was given.
pub fn open(lang: Lang, args: &TvArgs) -> Result<Session> {
    let t = lang.texts();
    // Read --profile first, so a typo is reported before touching the network.
    let custom = match &args.profile {
        Some(path) => Some(profile::load_file(path).context(t.err_bad_profile)?),
        None => None,
    };

    let (tv, named_by_ip) = find_tv(lang, args.tv.as_deref(), args.json)?;
    let who = describe(&tv);
    if !named_by_ip && !args.yes && !known::is_known(tv.ip, tv.name.as_deref()) {
        confirm_first_connection(lang, &who)?;
    }
    if !args.json {
        eprintln!("{}", lang.connecting(&who));
    }

    let shell = adb::connect(tv.ip, args.system_adb, &|| eprintln!("{}", t.waiting_auth))
        .map_err(|e| connect_error(lang, e))?;
    // Not being able to save it only means the question comes again next time.
    let _ = known::remember(tv.ip, tv.name.as_deref());
    let (shell, info) = read_device(lang, shell)?;

    let profiles = profile::select(info.product.as_deref(), info.android.as_deref(), custom)?;
    if profiles.forced_mismatch {
        eprintln!(
            "{}",
            lang.profile_mismatch(
                info.product.as_deref().unwrap_or("-"),
                info.android.as_deref().unwrap_or("-")
            )
        );
    }
    Ok(Session {
        tv,
        info,
        profiles,
        lang,
        shell: Some(shell),
    })
}

fn read_device(lang: Lang, shell: Box<dyn Shell>) -> Result<(Box<dyn Shell>, DeviceInfo)> {
    let t = lang.texts();
    let (shell, info) = with_timeout(READ_TIMEOUT, move || {
        let info = device::collect(shell.as_ref());
        (shell, info)
    })
    .ok_or_else(|| anyhow!(t.err_timeout))?;
    Ok((shell, info.context(t.err_connect)?))
}

/// "KD-65AG8 (192.168.1.30)", or just the address when the TV has no name.
pub fn describe(tv: &Tv) -> String {
    let (label, ip) = (tv_label(tv), tv.ip.to_string());
    if label == ip {
        ip
    } else {
        format!("{label} ({ip})")
    }
}

/// Asks before connecting for the first time to a TV that was found on the network: anything
/// on the LAN can answer mDNS as a "BRAVIA". Without a terminal to ask, it refuses.
fn confirm_first_connection(lang: Lang, who: &str) -> Result<()> {
    if !std::io::stdin().is_terminal() {
        bail!(lang.confirm_needed(who));
    }
    eprint!("{} ", lang.confirm_first(who));
    let mut answer = String::new();
    std::io::stdin().lock().read_line(&mut answer)?;
    if i18n::is_yes(&answer) {
        Ok(())
    } else {
        bail!(lang.texts().cancelled)
    }
}

/// The TV a command acts on: the IP given, the TV with the name given, or the only BRAVIA.
/// The flag says whether the user gave the IP (then no confirmation is needed).
fn find_tv(lang: Lang, query: Option<&str>, quiet: bool) -> Result<(Tv, bool)> {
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

fn tv_list(tvs: &[Tv]) -> String {
    tvs.iter()
        .map(|tv| format!("  {:<24} {}", cell(&tv_label(tv), 24), tv.ip))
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
