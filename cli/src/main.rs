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
    Scan {
        /// Seconds to listen for TVs.
        #[arg(long, default_value_t = 4)]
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
    let tvs: Vec<_> = discovery::scan(Duration::from_secs(wait))?
        .into_iter()
        .filter(|tv| all || tv.is_bravia)
        .collect();

    if json {
        println!("{}", serde_json::to_string_pretty(&tvs)?);
        return Ok(());
    }

    if tvs.is_empty() {
        println!("No BRAVIA found. Check that the TV is on and on the same network.");
        if !all {
            println!("Use --all to list other Android TVs too.");
        }
        return Ok(());
    }

    println!("{:<24} {:<14} {:<16} ADB", "NAME", "MODEL", "IP");
    for tv in &tvs {
        let model = tv.model.as_deref().or(tv.cast_model.as_deref()).unwrap_or("-");
        let adb = if tv.adb_open { "ready" } else { "off" };
        println!(
            "{:<24} {:<14} {:<16} {adb}",
            tv.name.as_deref().unwrap_or("-"),
            model,
            tv.ip.to_string()
        );
    }

    if tvs.iter().any(|tv| !tv.adb_open) {
        println!(
            "\nADB \"off\": on the TV, enable Settings > Device Preferences > About > Build (press 7 times),\n\
             then Developer options > USB debugging."
        );
    }
    Ok(())
}
