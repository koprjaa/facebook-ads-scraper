// Project: facebook-ads-scraper
// File: tests/audit.rs
// Description: Subprocess driver for offline differential audit fixtures.
// Author: Jan Alexandr Kopřiva
// Based on facebook-ad-library-scraper by Max Woolf (@minimaxir)
// License: AGPL-3.0-or-later
use facebook_ads_scraper::{AdData, FacebookAdsClient, Settings};
use serde_json::{json, Value};

#[test]
fn differential_probe() {
    let Ok(input) = std::env::var("FB_AUDIT_INPUT") else {
        return;
    };
    let input: Value = serde_json::from_str(&input).unwrap();
    let result = match input["kind"].as_str().unwrap() {
        "config" => {
            match Settings::from_lookup(|key| input["env"][key].as_str().map(str::to_owned)) {
                Ok(s) => json!({"limit":s.limit,"output":s.output_file}),
                Err(e) => json!({"error":e}),
            }
        }
        "model" => json!({"model":AdData::from_api(&input["ad"]).to_dict()}),
        "http" => {
            let settings = Settings {
                access_token: "audit-token".into(),
                ad_account_id: "act_1".into(),
                timeout: 1,
                ..Settings::default()
            };
            let client = FacebookAdsClient::with_endpoint(
                settings,
                input["endpoint"].as_str().unwrap().into(),
            )
            .unwrap();
            match client.fetch_all(input["limit"].as_i64()) {
                Ok(ads) => json!({"ads":ads}),
                Err(e) => json!({"error":e.to_string()}),
            }
        }
        _ => unreachable!(),
    };
    println!("AUDIT:{result}");
}

#[test]
fn replay_recorded_differential_cases() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("fixtures/differential-after.json")).unwrap();
    for case in cases {
        let input = &case["input"];
        let mut expected = case["rust"].clone();
        let result = match input["kind"].as_str().unwrap() {
            "config" => {
                match Settings::from_lookup(|key| input["env"][key].as_str().map(str::to_owned)) {
                    Ok(s) => json!({"limit":s.limit,"output":s.output_file}),
                    Err(e) => json!({"error":e}),
                }
            }
            "model" => json!({"model":AdData::from_api(&input["ad"]).to_dict()}),
            "http" => {
                let server = httpmock::MockServer::start();
                let hex = input["body_hex"].as_str().unwrap();
                let body: Vec<u8> = (0..hex.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
                    .collect();
                server.mock(|when, then| {
                    when.path("/ads");
                    let then = then
                        .status(input["status"].as_u64().unwrap() as u16)
                        .body(body);
                    if let Some(ct) = input["content_type"].as_str() {
                        then.header("Content-Type", ct);
                    }
                });
                let endpoint = server.url("/ads");
                expected = serde_json::from_str(
                    &expected
                        .to_string()
                        .replace(input["endpoint"].as_str().unwrap(), &endpoint),
                )
                .unwrap();
                let client = FacebookAdsClient::with_endpoint(
                    Settings {
                        access_token: "audit-token".into(),
                        ad_account_id: "act_1".into(),
                        timeout: 1,
                        ..Settings::default()
                    },
                    endpoint,
                )
                .unwrap();
                match client.fetch_all(input["limit"].as_i64()) {
                    Ok(ads) => json!({"ads":ads}),
                    Err(e) => json!({"error":e.to_string()}),
                }
            }
            _ => unreachable!(),
        };
        assert_eq!(result, expected, "{}", case["case"]);
    }
}
