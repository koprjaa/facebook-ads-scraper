// Project: facebook-ads-scraper
// File: examples/example_usage.rs
// Description: Demonstrates streaming and collecting ads.
// Author: Jan Alexandr Kopřiva
// Based on facebook-ad-library-scraper by Max Woolf (@minimaxir)
// License: AGPL-3.0-or-later
use facebook_ads_scraper::{AdData, FacebookAdsClient, Settings};
fn main() {
    let settings = match Settings::from_env().and_then(|s| s.validate().map(|_| s)) {
        Ok(s) => s,
        Err(e) => {
            println!("Configuration error: {e}");
            println!("Set FACEBOOK_ACCESS_TOKEN and FACEBOOK_AD_ACCOUNT_ID environment variables.");
            std::process::exit(2);
        }
    };
    let result = (|| -> Result<(), Box<dyn std::error::Error>> {
        let client = FacebookAdsClient::new(settings)?;
        println!("Streaming ads (first 5):");
        for (i, raw) in client.iter_ads(Some(5)).enumerate() {
            let ad = AdData::from_api(&raw?);
            println!(
                "  [{}] {}  /  {}  /  {}",
                i + 1,
                ad.ad_name,
                ad.campaign_name,
                ad.adset_name
            );
        }
        println!("\nFetching all ads (no limit)...");
        println!("Total: {}", client.fetch_all(None)?.len());
        Ok(())
    })();
    if let Err(e) = result {
        println!("API error: {e}");
        std::process::exit(1);
    }
}
