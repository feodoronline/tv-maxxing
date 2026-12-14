//! `bravia-maxx perf`: animation speed (with a backup, after asking) and `--measure`, which
//! reads how much the home screen uses while nobody touches the remote.

use std::fmt::Write;
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::actions::{ChangeJson, Failure, UNDO, describe, finish, save_and_apply};
use crate::adb::Shell;
use crate::backup::Backup;
use crate::changes::{Change, Package, Scale, Setting};
use crate::device::{self, DeviceInfo, Packages};
use crate::i18n::Lang;
use crate::session::{self, TvArgs};

#[derive(Serialize)]
struct PerfReport {
    changes: Vec<ChangeJson>,
    dry_run: bool,
    backup: Option<String>,
    failed: Vec<Failure>,
    error: Option<String>,
}

/// Sets the animation scales to `target`, after asking and saving a backup.
pub fn run(lang: Lang, args: &TvArgs, target: Scale, dry_run: bool) -> Result<()> {
    let t = lang.texts();
    let mut s = session::open(lang, args)?;
    s.check_settings()?;
    let changes = animation_changes(&s.info, target)?;
    if !args.json {
        let mut text = lang.perf_title(&session::describe(&s.tv));
        for change in &changes {
            let _ = write!(text, "\n  {}", describe(lang, change, &s.info));
        }
        println!("{text}");
    }
    let mut report = PerfReport {
        changes: ChangeJson::list(&changes, &s.info),
        dry_run: true,
        backup: None,
        failed: Vec::new(),
        error: None,
    };
    if changes.is_empty() || dry_run {
        if args.json {
            println!("{}", serde_json::to_string_pretty(&report)?);
        } else if changes.is_empty() {
            println!(
                "\n{}",
                lang.perf_nothing(&crate::report::scale_text(lang, Some(target.get())))
            );
        } else {
            println!("\n{}", t.dry_run_footer);
        }
        return Ok(());
    }

    if session::confirm(lang, &lang.confirm_changes(changes.len()), args)? {
        // The TV may have changed during the question: go on only with the same changes.
        s.reread()?;
        s.check_settings()?;
        if animation_changes(&s.info, target)? != changes {
            bail!(t.tv_changed);
        }
    }
    let backup = Backup::capture(
        "perf",
        &s.tv,
        &s.info,
        &Packages::default(),
        &[],
        &Setting::ANIMATIONS,
    )?;
    let applied = save_and_apply(&mut s, lang, args.json, &backup, &changes)?;
    if args.json {
        report.dry_run = false;
        report.backup = Some(applied.backup.clone());
        report.failed.clone_from(&applied.failed);
        report.error = applied.error_text();
        println!("{}", serde_json::to_string_pretty(&report)?);
    }
    finish(lang, args.json, t.done, UNDO, applied)
}

/// `perf --measure`: how much the home screen uses while idle. Changes nothing.
pub fn run_measure(lang: Lang, args: &TvArgs) -> Result<()> {
    let t = lang.texts();
    let mut s = session::open(lang, args)?;
    let home = s.info.home_package.clone().context(t.measure_no_home)?;
    let package = Package::new(&home)?;
    let resumed = s.with_shell(|sh| sh.run(CMD_RESUMED))??;
    match check_on_screen(parse_resumed(&resumed).as_deref(), &home) {
        Ok(()) => {}
        Err(Some(other)) => bail!(lang.measure_go_home(&other)),
        Err(None) => bail!(t.measure_nothing_on_screen),
    }
    if !args.json {
        eprintln!("{}", lang.measuring(MEASURE_TIME.as_secs()));
    }
    let m = s.with_shell(move |sh| measure(sh, &package, MEASURE_TIME))??;
    if args.json {
        println!("{}", serde_json::to_string_pretty(&m)?);
        return Ok(());
    }
    let name =
        device::launcher_name(&home).map_or_else(|| home.clone(), |n| format!("{n} ({home})"));
    let rows = [
        (t.label_home, name),
        (t.label_fps, lang.fps_value(&lang.decimal(m.fps, 1))),
        (t.label_cpu, lang.cpu_value(&lang.decimal(m.cpu_percent, 0))),
        (
            t.label_memory,
            #[allow(clippy::cast_precision_loss)] // KiB of one app
            m.memory_kb.map_or_else(
                || "-".into(),
                |kb| format!("{} MB", lang.decimal(kb as f64 / 1024.0, 0)),
            ),
        ),
    ];
    let width = rows
        .iter()
        .map(|(l, _)| l.chars().count())
        .max()
        .unwrap_or(0)
        + 2;
    let mut text = format!("{}\n", session::describe(&s.tv));
    for (label, value) in rows {
        let _ = writeln!(
            text,
            "  {label}{}{value}",
            " ".repeat(width - label.chars().count())
        );
    }
    text.push('\n');
    text.push_str(t.measure_note);
    println!("{text}");
    Ok(())
}

/// How long `--measure` watches the home screen.
pub const MEASURE_TIME: Duration = Duration::from_secs(5);
/// Android's kernel clock ticks per second (`CLK_TCK`), used by /proc/<pid>/stat.
const CLOCK_TICKS: f64 = 100.0;

/// The changes that set every animation scale to `target`. A setting that is not set counts as
/// 1x (Android's default), so asking for 1x changes nothing there. Fails if the settings could
/// not be read.
pub fn animation_changes(info: &DeviceInfo, target: Scale) -> Result<Vec<Change>> {
    let mut changes = Vec::new();
    for s in Setting::ANIMATIONS {
        let now = info.setting(s)?.map_or(1.0, Scale::get);
        if (now - target.get()).abs() > f32::EPSILON {
            changes.push(Change::Set(s, Some(target)));
        }
    }
    Ok(changes)
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Measurement {
    pub package: String,
    /// Frames drawn per second while idle; 0 is ideal.
    pub fps: f64,
    /// CPU used, in % of one core.
    pub cpu_percent: f64,
    /// Proportional memory (PSS), in KiB.
    pub memory_kb: Option<u64>,
}

/// The activity stack; its `mResumedActivity` line is the app on screen now. It is parsed here
/// rather than with `grep` on the TV, because `grep` fails when there is none (screensaver or
/// standby), and only `mResumedActivity` counts: a plain `ResumedActivity:` line can be stale.
pub const CMD_RESUMED: &str = "dumpsys activity activities";

pub fn parse_resumed(text: &str) -> Option<String> {
    // "mResumedActivity: ActivityRecord{1e87163 u0 com.netflix.ninja/.MainActivity t17342}"
    let record = text.lines().find(|l| l.contains("mResumedActivity"))?;
    let component = record.split_whitespace().find(|w| w.contains('/'))?;
    let package = component.split('/').next()?;
    crate::device::is_package_name(package).then(|| package.to_string())
}

/// Watches `package` (the home screen) for `time`.
pub fn measure(sh: &dyn Shell, package: &Package, time: Duration) -> Result<Measurement> {
    let pkg = package.as_str();
    let pid: u32 = sh
        .run(&format!("pidof {pkg}"))?
        .split_whitespace()
        .next()
        .and_then(|p| p.parse().ok())
        .context("the home screen is not running")?;
    let sample = || -> Result<(u64, u64)> {
        let frames = parse_total_frames(&sh.run(&format!("dumpsys gfxinfo {pkg}"))?)
            .context("no frame count")?;
        let ticks =
            parse_cpu_ticks(&sh.run(&format!("cat /proc/{pid}/stat"))?).context("no CPU time")?;
        Ok((frames, ticks))
    };
    let (frames0, ticks0) = sample()?;
    thread::sleep(time);
    let (frames1, ticks1) = sample()?;
    let memory_kb = parse_pss_kb(&sh.run(&format!("dumpsys meminfo {pkg}"))?);

    let secs = time.as_secs_f64();
    #[allow(clippy::cast_precision_loss)] // frame and tick counts are far below 2^52
    let (frames, ticks) = (
        frames1.saturating_sub(frames0) as f64,
        ticks1.saturating_sub(ticks0) as f64,
    );
    Ok(Measurement {
        package: pkg.to_string(),
        fps: frames / secs,
        cpu_percent: ticks / CLOCK_TICKS / secs * 100.0,
        memory_kb,
    })
}

/// "Total frames rendered: 10703" from `dumpsys gfxinfo`.
fn parse_total_frames(text: &str) -> Option<u64> {
    text.lines()
        .find_map(|l| l.trim().strip_prefix("Total frames rendered:"))?
        .trim()
        .parse()
        .ok()
}

/// utime + stime from /proc/<pid>/stat. The process name (field 2) is in parentheses and may
/// contain spaces, so fields are counted after the last ')'.
fn parse_cpu_ticks(stat: &str) -> Option<u64> {
    let rest = &stat[stat.rfind(')')? + 1..];
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // After ')': field 3 (state) is index 0, so utime (14) is 11 and stime (15) is 12.
    Some(fields.get(11)?.parse::<u64>().ok()? + fields.get(12)?.parse::<u64>().ok()?)
}

/// "TOTAL:    64024" (or "TOTAL PSS:") from `dumpsys meminfo`.
fn parse_pss_kb(text: &str) -> Option<u64> {
    text.lines().find_map(|l| {
        let l = l.trim();
        let rest = l
            .strip_prefix("TOTAL PSS:")
            .or_else(|| l.strip_prefix("TOTAL:"))?;
        rest.split_whitespace().next()?.parse().ok()
    })
}

/// Fails unless the home screen is what is on screen: measuring it while a video plays would
/// say nothing about its idle use.
pub fn check_on_screen(resumed: Option<&str>, home: &str) -> Result<(), Option<String>> {
    match resumed {
        Some(p) if p == home => Ok(()),
        other => Err(other.map(String::from)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn parses_dumpsys_output() {
        let resumed = "    mResumedActivity: ActivityRecord{1e87163 u0 com.netflix.ninja/.MainActivity t17342}\n";
        assert_eq!(parse_resumed(resumed).as_deref(), Some("com.netflix.ninja"));
        assert_eq!(parse_resumed("nothing"), None);
        // Screensaver: only a stale "ResumedActivity:" line is left.
        let dreaming =
            "  ResumedActivity: ActivityRecord{1e87163 u0 com.netflix.ninja/.MainActivity t1}\n";
        assert_eq!(parse_resumed(dreaming), None);
        assert_eq!(
            parse_total_frames("Stats since: 1ns\nTotal frames rendered: 10703\nJanky frames: 1"),
            Some(10703)
        );
        // Real line from a KD-65AG8, with a process name that has a space added.
        let stat =
            "25628 (cky.proj engmenu) S 18396 4179 0 0 -1 1077952832 9 0 0 0 1500 320 0 0 20 0";
        assert_eq!(parse_cpu_ticks(stat), Some(1820));
        let mem = "        TOTAL    64024    45524\n               TOTAL:    64024       TOTAL SWAP PSS:        0\n";
        assert_eq!(parse_pss_kb(mem), Some(64024));
    }

    #[test]
    fn measures_frames_and_cpu() {
        struct FakeTv {
            second: Cell<bool>,
        }
        impl Shell for FakeTv {
            fn run(&self, cmd: &str) -> Result<String> {
                let later = self.second.get();
                Ok(match cmd {
                    "pidof com.spocky.projengmenu" => "25628\n".into(),
                    "dumpsys gfxinfo com.spocky.projengmenu" => {
                        format!(
                            "Total frames rendered: {}\n",
                            if later { 1275 } else { 1000 }
                        )
                    }
                    "cat /proc/25628/stat" => {
                        let t = if later { 190 } else { 0 };
                        self.second.set(true);
                        format!("25628 (x) S 1 1 0 0 -1 0 0 0 0 0 {t} 0 0 0")
                    }
                    "dumpsys meminfo com.spocky.projengmenu" => "TOTAL:    81920\n".into(),
                    other => panic!("unexpected command {other}"),
                })
            }
        }
        let tv = FakeTv {
            second: Cell::new(false),
        };
        let pkg = Package::new("com.spocky.projengmenu").unwrap();
        let m = measure(&tv, &pkg, Duration::from_millis(1)).unwrap();
        assert_eq!(m.memory_kb, Some(81920));
        assert!(m.fps > 1000.0, "275 frames in 1 ms");
        assert!(m.cpu_percent > 0.0);
    }

    fn info(scales: [Option<f32>; 3]) -> DeviceInfo {
        let mut d = DeviceInfo::sample();
        d.animation_scales = Some(scales);
        d
    }

    fn changes(info: &DeviceInfo, target: Scale) -> Vec<Change> {
        animation_changes(info, target).unwrap()
    }

    #[test]
    fn only_changes_what_differs() {
        let half = Scale::new(0.5).unwrap();
        let one = Scale::new(1.0).unwrap();
        assert_eq!(changes(&info([Some(0.5); 3]), half), vec![]);
        assert_eq!(changes(&info([None; 3]), half).len(), 3);
        assert_eq!(
            changes(&info([None; 3]), one),
            vec![],
            "unset already means 1x"
        );
        let mut unread = DeviceInfo::sample();
        unread.animation_scales = None;
        assert!(animation_changes(&unread, half).is_err(), "never guessed");
        assert_eq!(
            changes(&info([Some(0.5), Some(1.0), None]), half),
            vec![
                Change::Set(Setting::TransitionAnimationScale, Some(half)),
                Change::Set(Setting::AnimatorDurationScale, Some(half)),
            ]
        );
    }

    #[test]
    fn home_must_be_on_screen() {
        assert!(check_on_screen(Some("a.b"), "a.b").is_ok());
        assert_eq!(
            check_on_screen(Some("com.netflix.ninja"), "a.b"),
            Err(Some("com.netflix.ninja".into()))
        );
        assert_eq!(check_on_screen(None, "a.b"), Err(None));
    }
}
