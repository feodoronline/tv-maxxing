mod discovery;

use std::time::Duration;

use anyhow::Result;
use clap::{Parser, Subcommand};

/// Clean up, speed up and restyle Sony BRAVIA Android TVs.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Find the TVs on your local network.
    ///
    /// Exits with 0 whether or not a TV is found; with --json an empty list is printed as [].
    Scan {
        /// Seconds to listen for TVs (1-60).
        #[arg(long, default_value_t = 4, value_parser = clap::value_parser!(u64).range(1..=60))]
        wait: u64,
        /// Also list Android TVs that are not Sony BRAVIA.
        #[arg(long)]
        all: bool,
        /// Print the result as JSON.
        #[arg(long)]
        json: bool,
    },
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Scan { wait, all, json } => scan(wait, all, json),
    }
}

fn scan(wait: u64, all: bool, json: bool) -> Result<()> {
    if !json {
        eprintln!("Looking for TVs on the network ({wait} s)...");
    }
    let found = discovery::scan(Duration::from_secs(wait))?;
    let hidden = if all { 0 } else { found.iter().filter(|tv| !tv.is_bravia).count() };
    let tvs: Vec<_> = found.into_iter().filter(|tv| all || tv.is_bravia).collect();

    if json {
        println!("{}", serde_json::to_string_pretty(&tvs)?);
        return Ok(());
    }

    if tvs.is_empty() {
        if all {
            println!("No Android TV found. Check that the TV is on and on the same network.");
        } else if hidden > 0 {
            println!("No BRAVIA found, but {hidden} other Android TV(s) are on the network.");
            println!("Use --all to list them.");
        } else {
            println!("No BRAVIA found. Check that the TV is on and on the same network.");
        }
        return Ok(());
    }

    println!("{:<24} {:<18} {:<16} ADB", "NAME", "MODEL", "IP");
    for tv in &tvs {
        let model = tv.model.as_deref().or(tv.cast_model.as_deref()).unwrap_or("-");
        let adb = if tv.adb_open { "open" } else { "closed" };
        println!(
            "{:<24} {:<18} {:<16} {adb}",
            cell(tv.name.as_deref().unwrap_or("-"), 24),
            cell(model, 18),
            tv.ip.to_string()
        );
    }
    if hidden > 0 {
        println!("({hidden} other Android TV(s) hidden, use --all to show them)");
    }

    if tvs.iter().any(|tv| !tv.adb_open) {
        println!(
            "\nADB \"closed\": on the TV, open Settings > Device Preferences > About, press Build\n\
             7 times, then enable Developer options > USB debugging."
        );
    }
    if tvs.iter().any(|tv| tv.adb_open) {
        println!(
            "\nADB \"open\": the first time this computer connects, the TV asks to allow USB\n\
             debugging. Accept it with the remote (tick \"Always allow\")."
        );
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
    use super::cell;

    #[test]
    fn cell_truncates_long_values() {
        assert_eq!(cell("KD-65AG8", 18), "KD-65AG8");
        assert_eq!(cell("A very long TV name here", 10), "A very lo…");
        assert_eq!(cell("A very lo…", 10).chars().count(), 10);
    }
}
