mod app;
mod view;

use app::run_ui;
use clap::Parser;
use std::io;
use wattcheck_core::provider::CombinedProvider;
use wattcheck_core::verdict::ClaimedWattage;

#[derive(Parser)]
#[command(name = "wattcheck", version, about = "USB-C cable analyzer and e-marker inspector")]
struct Cli {
    /// Use built-in demo fixtures (no macOS / no cable required)
    #[arg(long)]
    demo: bool,
    /// Print parsed port readings as JSON and exit
    #[arg(long)]
    dump_json: bool,
}

fn main() {
    let cli = Cli::parse();
    if cli.dump_json {
        if let Err(e) = dump_json(cli.demo) {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        return;
    }
    if let Err(e) = run_ui(cli.demo) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn dump_json(demo: bool) -> io::Result<()> {
    let mut provider = CombinedProvider::new(demo, ClaimedWattage::Auto);
    provider.set_claimed(ClaimedWattage::W100);
    let reading = provider.refresh()?;
    let json = serde_json::to_string_pretty(&reading)?;
    println!("{json}");
    Ok(())
}