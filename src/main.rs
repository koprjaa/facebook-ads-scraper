// Project: facebook-ads-scraper
// File: src/main.rs
// Description: Command-line entry point.
// Author: Jan Alexandr Kopřiva
// Based on facebook-ad-library-scraper by Max Woolf (@minimaxir)
// License: AGPL-3.0-or-later
use clap::Parser;
use facebook_ads_scraper::{
    log, normalize_output, parse_integer, write_json, AdData, FacebookAdsClient, Settings,
};
fn cli_integer(raw: &str) -> Result<i64, String> {
    parse_integer(raw).ok_or_else(|| format!("invalid integer: {raw}"))
}
#[derive(Parser)]
#[command(
    name = "fb-ads-scraper",
    args_override_self = true,
    infer_long_args = true,
    about = "Fetch Facebook Ad Account ads via the Graph Marketing API and write them to JSON."
)]
struct Args {
    #[arg(long, help = "Output JSON file (overrides FACEBOOK_ADS_OUTPUT_FILE)")]
    output: Option<std::path::PathBuf>,
    #[arg(
        long,
        allow_hyphen_values = true,
        value_parser = cli_integer,
        help = "Global cap on the number of ads to fetch (default: unlimited; pagination handled automatically)"
    )]
    limit: Option<i64>,
    #[arg(
        long,
        allow_hyphen_values = true,
        value_parser = cli_integer,
        help = "Per-request page size (overrides FACEBOOK_ADS_LIMIT)"
    )]
    page_size: Option<i64>,
    #[arg(long, value_parser=["DEBUG","INFO","WARNING","ERROR"], help="Logging verbosity (overrides FACEBOOK_ADS_LOG_LEVEL)")]
    log_level: Option<String>,
}
fn run() -> i32 {
    let args = Args::parse();
    let mut settings = match Settings::from_env() {
        Ok(s) => s,
        Err(e) => {
            log("ERROR", "INFO", &e);
            return 2;
        }
    };
    if let Some(v) = args.output {
        settings.output_file = normalize_output(&v);
    }
    if let Some(v) = args.page_size {
        settings.limit = v;
    }
    if let Some(v) = args.log_level {
        settings.log_level = v;
    }
    if let Err(e) = settings.validate() {
        log("ERROR", &settings.log_level, &e);
        return 2;
    }
    let mut client = match FacebookAdsClient::new(settings.clone()) {
        Ok(c) => c,
        Err(e) => {
            log("ERROR", &settings.log_level, &e.to_string());
            return 1;
        }
    };
    client.enable_logging();
    let (raw, failure) = client.fetch_partial(args.limit);
    if let Some(e) = &failure {
        log("ERROR", &settings.log_level, &e.to_string());
    }
    if failure.is_some() && raw.is_empty() {
        return 1;
    }
    let ads: Vec<_> = raw.iter().map(AdData::from_api).collect();
    log(
        "INFO",
        &settings.log_level,
        &format!("Processed {} ads", ads.len()),
    );
    if let Err(e) = write_json(&ads, &settings.output_file) {
        log(
            "ERROR",
            &settings.log_level,
            &format!("Failed to write JSON: {e}"),
        );
        return 1;
    }
    log(
        "INFO",
        &settings.log_level,
        &format!(
            "Wrote {} ads to {}",
            ads.len(),
            settings.output_file.display()
        ),
    );
    i32::from(failure.is_some())
}
fn main() {
    std::process::exit(run());
}
