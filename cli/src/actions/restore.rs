//! `bravia-maxx restore`: puts the TV back as it was in a backup.
//!
//! - default: the latest backup made by `debloat` or `perf` (undoes the last change);
//! - `--all`: every backup together, the oldest state of each thing (undoes all of them);
//! - `--backup <file>`: that backup, including those `restore` itself makes before acting,
//!   so a restore can be undone too;
//! - `--list`: the backups on this computer, of every TV, without connecting.
//!
//! Only backups of the connected TV are used (see [`Backup::is_from`]), and the safety rules of
//! `debloat` hold: no protected package and no app the home screen needs is ever disabled.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use serde::Serialize;

use crate::actions::{ChangeJson, Failure, UNDO, describe, finish, save_and_apply};
use crate::backup::{self, Backup, RestorePlan, format_time};
use crate::changes::Setting;
use crate::device::DeviceInfo;
use crate::i18n::Lang;
use crate::session::{self, Session, TvArgs};

pub struct Options {
    pub backup: Option<PathBuf>,
    pub all: bool,
    pub list: bool,
    pub dry_run: bool,
}

#[derive(Serialize)]
struct RestoreReport<'a> {
    from: Vec<String>,
    changes: Vec<ChangeJson>,
    missing: Vec<&'a str>,
    /// Left enabled so the TV keeps a home screen.
    kept_home: &'a [String],
    dry_run: bool,
    backup: Option<String>,
    failed: Vec<Failure>,
    error: Option<String>,
}

/// The backup to restore and the files it comes from.
struct Chosen {
    backup: Backup,
    from: Vec<PathBuf>,
}

pub fn run(lang: Lang, args: &TvArgs, opts: &Options) -> Result<()> {
    if opts.list {
        return list(lang, args.json);
    }
    let t = lang.texts();
    let mut s = session::open(lang, args)?;
    let files = backup::list(s.info.serial.as_deref(), &s.tv.ip.to_string())?;

    let Some(Chosen {
        backup: target,
        from,
    }) = choose(lang, &s, &files, opts)?
    else {
        return no_backups(lang, args.json);
    };
    if !target.settings.is_empty() {
        s.check_settings()?;
    }
    let plan = target.restore_plan(&s.info, s.packages()?)?;
    let missing = target.missing(s.packages()?);

    // The default restore found its backup already in place: the user probably wants to go
    // further back, which it never does on its own, so it says how.
    let latest_in_place =
        plan.changes.is_empty() && plan.kept_home.is_empty() && opts.backup.is_none() && !opts.all;
    if !args.json && !latest_in_place {
        let title = if opts.all && opts.backup.is_none() {
            lang.restore_all_title(from.len())
        } else {
            lang.restore_title(&format_time(target.created), &target.action)
        };
        println!("{}", render(lang, title, &plan, &missing, &s.info));
    }
    let mut report = RestoreReport {
        from: from.iter().map(|p| p.display().to_string()).collect(),
        changes: ChangeJson::list(&plan.changes, &s.info),
        missing,
        kept_home: &plan.kept_home,
        dry_run: true,
        backup: None,
        failed: Vec::new(),
        error: None,
    };
    if plan.changes.is_empty() || opts.dry_run {
        if args.json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else if !plan.changes.is_empty() {
            println!("\n{}", t.dry_run_footer);
        } else if latest_in_place {
            println!(
                "{}",
                lang.restore_latest_matches(&format_time(target.created), &target.action)
            );
        } else {
            println!("\n{}", t.restore_nothing);
        }
        return Ok(());
    }

    if session::confirm(lang, &lang.confirm_changes(plan.changes.len()), args)? {
        // The TV may have changed during the question: go on only with the same changes.
        s.reread()?;
        if !target.settings.is_empty() {
            s.check_settings()?;
        }
        if target.restore_plan(&s.info, s.packages()?)? != plan {
            bail!(t.tv_changed);
        }
    }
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
    )?;
    let applied = save_and_apply(&mut s, lang, args.json, &before, &plan.changes)?;
    if args.json {
        report.dry_run = false;
        report.backup = Some(applied.backup.clone());
        report.failed.clone_from(&applied.failed);
        report.error = applied.error_text();
        println!("{}", serde_json::to_string_pretty(&report)?);
    }
    // The default `restore` skips the backups `restore` makes, so it would not undo this one.
    let undo = format!("{UNDO} --backup {}", applied.backup);
    finish(lang, args.json, t.done, &undo, applied)
}

fn no_backups(lang: Lang, json: bool) -> Result<()> {
    if json {
        let empty = RestoreReport {
            from: Vec::new(),
            changes: Vec::new(),
            missing: Vec::new(),
            kept_home: &[],
            dry_run: true,
            backup: None,
            failed: Vec::new(),
            error: None,
        };
        println!("{}", serde_json::to_string_pretty(&empty)?);
    } else {
        println!("{}", lang.texts().no_backups);
    }
    Ok(())
}

fn render(
    lang: Lang,
    mut text: String,
    plan: &RestorePlan,
    missing: &[&str],
    info: &DeviceInfo,
) -> String {
    if !plan.changes.is_empty() {
        text.push('\n');
    }
    for change in &plan.changes {
        let _ = write!(text, "\n  {}", describe(lang, change, info));
    }
    if !plan.kept_home.is_empty() {
        let _ = write!(
            text,
            "\n\n{}",
            lang.kept_home_apps(&plan.kept_home.join(", "))
        );
    }
    if !missing.is_empty() {
        let _ = write!(text, "\n\n{}", lang.missing_apps(&missing.join(", ")));
    }
    text
}

fn choose(lang: Lang, s: &Session, files: &[PathBuf], opts: &Options) -> Result<Option<Chosen>> {
    if let Some(path) = &opts.backup {
        let b = backup::load(path)?;
        // A backup of another TV would set the wrong apps; refuse it.
        if !b.is_from(&s.info) {
            bail!(lang.backup_other_tv(&tv_label(&b)));
        }
        return Ok(Some(Chosen {
            backup: b,
            from: vec![path.clone()],
        }));
    }
    // Backups made by `restore` are skipped: restoring them would undo the last restore. A
    // backup that cannot be read, or that is from another TV (a new TV on the same address,
    // when the TV gives no serial number), is skipped with a warning instead of blocking.
    let mut loaded = Vec::new();
    for path in files {
        let shown = path.display().to_string();
        match backup::load(path) {
            Err(_) => eprintln!("{}", lang.backup_skipped(&shown)),
            Ok(b) if !b.is_from(&s.info) => eprintln!("{}", lang.backup_skipped_other_tv(&shown)),
            Ok(b) if b.action == "restore" => {}
            Ok(b) => loaded.push((path.clone(), b)),
        }
    }
    if opts.all {
        let from = loaded.iter().map(|(p, _)| p.clone()).collect();
        return Ok(backup::merge(loaded.into_iter().map(|(_, b)| b).collect())
            .map(|backup| Chosen { backup, from }));
    }
    Ok(loaded.pop().map(|(path, backup)| Chosen {
        backup,
        from: vec![path],
    }))
}

#[derive(Serialize)]
struct BackupEntry {
    file: String,
    /// False when the file cannot be read or fails the checks; the other fields are then empty.
    valid: bool,
    created: Option<u64>,
    action: Option<String>,
    tv: Option<String>,
    packages: usize,
    settings: usize,
}

/// `--list`: every backup on this computer. Reads only local files.
fn list(lang: Lang, json: bool) -> Result<()> {
    let t = lang.texts();
    let entries: Vec<BackupEntry> = backup::list_all()?.iter().map(|p| entry(p)).collect();
    if json {
        println!("{}", serde_json::to_string_pretty(&entries)?);
    } else if entries.is_empty() {
        println!("{}", t.no_backups_any);
    } else {
        for e in &entries {
            match (e.created, &e.action) {
                (Some(created), Some(action)) if e.valid => println!(
                    "{}  {:<8} {:<16} {}  {}",
                    format_time(created),
                    action,
                    e.tv.as_deref().unwrap_or("-"),
                    lang.backup_counts(e.packages, e.settings),
                    e.file
                ),
                _ => println!("{}  {}", e.file, t.backup_invalid),
            }
        }
    }
    Ok(())
}

/// The TV a backup was made on, for people. The file may have been edited, so it is cleaned.
fn tv_label(b: &Backup) -> String {
    let label =
        b.tv.name
            .as_ref()
            .or(b.tv.model.as_ref())
            .unwrap_or(&b.tv.ip);
    crate::discovery::clean(label)
}

fn entry(path: &Path) -> BackupEntry {
    let file = path.display().to_string();
    match backup::load(path) {
        Ok(b) => BackupEntry {
            file,
            valid: true,
            created: Some(b.created),
            tv: Some(tv_label(&b)),
            action: Some(b.action),
            packages: b.packages.len(),
            settings: b.settings.len(),
        },
        Err(_) => BackupEntry {
            file,
            valid: false,
            created: None,
            action: None,
            tv: None,
            packages: 0,
            settings: 0,
        },
    }
}
