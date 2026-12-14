//! `bravia-maxx restore`: puts the TV back as it was in a backup.
//!
//! - default: the latest backup made by `debloat` or `perf` (undoes the last change);
//! - `--all`: every backup together, the oldest state of each thing (undoes all of them);
//! - `--backup <file>`: that backup, including those `restore` itself makes before acting,
//!   so a restore can be undone too.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::actions::{Failure, apply_and_verify, describe, outcome};
use crate::backup::{self, Backup, format_time};
use crate::changes::Setting;
use crate::i18n::Lang;
use crate::session::{self, Session, TvArgs};

pub struct Options {
    pub backup: Option<PathBuf>,
    pub all: bool,
    pub list: bool,
    pub dry_run: bool,
}

#[derive(Serialize)]
struct BackupEntry {
    file: String,
    created: u64,
    action: String,
    packages: usize,
    settings: usize,
}

#[derive(Serialize)]
struct RestoreReport<'a> {
    from: Vec<String>,
    changes: Vec<String>,
    missing: Vec<&'a str>,
    dry_run: bool,
    backup: Option<String>,
    failed: Vec<Failure>,
}

pub fn run(lang: Lang, args: &TvArgs, opts: &Options) -> Result<()> {
    let t = lang.texts();
    let mut s = session::open(lang, args)?;
    let files = backup::list(s.info.serial.as_deref(), &s.tv.ip.to_string())?;

    if opts.list {
        return list(lang, args.json, &files);
    }

    let (target, from) = choose(lang, &s, &files, opts)?;
    let Some(target) = target else {
        println!("{}", t.no_backups);
        return Ok(());
    };
    let changes = target.changes_to_restore(&s.info, s.packages()?)?;
    let missing = target.missing(s.packages()?);

    let described: Vec<String> = changes.iter().map(|c| describe(lang, c, &s.info)).collect();
    if !args.json {
        let title = if opts.all && opts.backup.is_none() {
            lang.restore_all_title(from.len())
        } else {
            lang.restore_title(&format_time(target.created), &target.action)
        };
        let mut text = format!("{title}\n");
        for line in &described {
            let _ = write!(text, "\n  {line}");
        }
        if !missing.is_empty() {
            let _ = write!(text, "\n\n{}", lang.missing_apps(&missing.join(", ")));
        }
        println!("{text}");
    }
    let mut report = RestoreReport {
        from: from.iter().map(|p| p.display().to_string()).collect(),
        changes: described,
        missing,
        dry_run: opts.dry_run || changes.is_empty(),
        backup: None,
        failed: Vec::new(),
    };
    if changes.is_empty() || opts.dry_run {
        if args.json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else {
            println!(
                "\n{}",
                if changes.is_empty() {
                    t.restore_nothing
                } else {
                    t.dry_run_footer
                }
            );
        }
        return Ok(());
    }

    session::confirm(lang, &lang.confirm_changes(changes.len()), args.yes)?;
    // Save the current state of the same things first, so this restore can be undone.
    let packages: Vec<&str> = target.packages.keys().map(String::as_str).collect();
    let settings: Vec<Setting> = target.settings.keys().copied().collect();
    let before = Backup::capture(
        "restore",
        &s.tv,
        &s.info,
        s.packages()?,
        &packages,
        &settings,
    );
    let saved = before
        .save(s.info.serial.as_deref())
        .context(t.err_backup)?;
    if !args.json {
        eprintln!("{}", lang.backup_saved(&saved.display().to_string()));
    }

    let failures = apply_and_verify(&mut s, lang, &changes)?;
    if args.json {
        report.backup = Some(saved.display().to_string());
        report.failed = failures;
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!("\n{}", outcome(lang, t.done, &failures));
    }
    Ok(())
}

/// The backup to restore and the files it comes from.
fn choose(
    lang: Lang,
    s: &Session,
    files: &[PathBuf],
    opts: &Options,
) -> Result<(Option<Backup>, Vec<PathBuf>)> {
    if let Some(path) = &opts.backup {
        let b = backup::load(path)?;
        // A backup of another TV would set the wrong apps; refuse it.
        if b.tv.product.is_some() && b.tv.product != s.info.product {
            bail!(lang.backup_other_tv(b.tv.name.as_deref().unwrap_or("-")));
        }
        return Ok((Some(b), vec![path.clone()]));
    }
    // Backups made by `restore` are skipped: restoring them would undo the last restore.
    let mut loaded = Vec::new();
    for path in files {
        let b = backup::load(path)?;
        if b.action != "restore" {
            loaded.push((path.clone(), b));
        }
    }
    if opts.all {
        let from = loaded.iter().map(|(p, _)| p.clone()).collect();
        return Ok((
            backup::merge(loaded.into_iter().map(|(_, b)| b).collect()),
            from,
        ));
    }
    Ok(match loaded.pop() {
        Some((path, b)) => (Some(b), vec![path]),
        None => (None, Vec::new()),
    })
}

fn list(lang: Lang, json: bool, files: &[PathBuf]) -> Result<()> {
    let entries: Vec<BackupEntry> = files.iter().filter_map(|p| entry(p).ok()).collect();
    if json {
        println!("{}", serde_json::to_string_pretty(&entries)?);
    } else if entries.is_empty() {
        println!("{}", lang.texts().no_backups);
    } else {
        for e in &entries {
            println!(
                "{}  {:<8} {}  {}",
                format_time(e.created),
                e.action,
                lang.backup_counts(e.packages, e.settings),
                e.file
            );
        }
    }
    Ok(())
}

fn entry(path: &Path) -> Result<BackupEntry> {
    let b = backup::load(path)?;
    Ok(BackupEntry {
        file: path.display().to_string(),
        created: b.created,
        action: b.action,
        packages: b.packages.len(),
        settings: b.settings.len(),
    })
}
