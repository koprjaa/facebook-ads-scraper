// Project: facebook-ads-scraper
// File: tests/cli.rs
// Description: Offline CLI exit codes and exact output serialization.
// Author: Jan Alexandr Kopřiva
// Based on facebook-ad-library-scraper by Max Woolf (@minimaxir)
// License: AGPL-3.0-or-later
use std::process::Command;
fn command() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_fb-ads-scraper"));
    for k in [
        "FACEBOOK_ACCESS_TOKEN",
        "FACEBOOK_AD_ACCOUNT_ID",
        "FACEBOOK_ADS_LIMIT",
        "FACEBOOK_ADS_OUTPUT_FILE",
        "FACEBOOK_ADS_LOG_LEVEL",
        "FACEBOOK_ADS_TIMEOUT",
    ] {
        c.env_remove(k);
    }
    c
}
#[test]
fn help_and_parser_errors() {
    assert!(command().arg("--help").output().unwrap().status.success());
    for args in [
        vec!["--unknown"],
        vec!["--limit", "bad"],
        vec!["--log-level", "critical"],
    ] {
        assert_eq!(
            command().args(args).output().unwrap().status.code(),
            Some(2)
        );
    }
}
#[test]
fn missing_config_exits_two() {
    let o = command().output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stdout)
        .contains("FACEBOOK_ACCESS_TOKEN environment variable is required"));
}
#[test]
fn malformed_env_and_override_order() {
    let o = command()
        .env("FACEBOOK_ADS_LIMIT", "broken")
        .args(["--page-size", "3"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stdout).contains("must be an integer"));
}
#[test]
fn invalid_log_level_is_handled() {
    let o = command()
        .env("FACEBOOK_ACCESS_TOKEN", "placeholder")
        .env("FACEBOOK_AD_ACCOUNT_ID", "act_1")
        .env("FACEBOOK_ADS_LOG_LEVEL", "LOUD")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
}
#[test]
fn cli_page_override_validation() {
    let o = command()
        .env("FACEBOOK_ACCESS_TOKEN", "placeholder")
        .env("FACEBOOK_AD_ACCOUNT_ID", "act_1")
        .args(["--page-size", "0"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stdout).contains("FACEBOOK_ADS_LIMIT"));
}
#[test]
fn exact_json_bytes() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
        "target/test-output-{}/nested/ads.json",
        std::process::id()
    ));
    let ad = facebook_ads_scraper::AdData::from_api(
        &serde_json::json!({"id":"1","name":"Žluťoučký 🦀"}),
    );
    facebook_ads_scraper::write_json(&[ad], &path).unwrap();
    assert_eq!(
        std::fs::read(&path).unwrap(),
        include_bytes!("fixtures/output.json")
    );
    facebook_ads_scraper::write_json(&[], &path).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), b"[]");
    std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
}
#[test]
fn network_error_exits_one_without_live_requests() {
    let server = httpmock::MockServer::start();
    server.mock(|when, then| {
        when.any_request();
        then.status(502).body("Local proxy refuses tunnel");
    });
    let o = command()
        .env("FACEBOOK_ACCESS_TOKEN", "local-placeholder")
        .env("FACEBOOK_AD_ACCOUNT_ID", "act_1")
        .env("HTTPS_PROXY", server.base_url())
        .env("https_proxy", server.base_url())
        .env("NO_PROXY", "")
        .env("no_proxy", "")
        .env("FACEBOOK_ADS_TIMEOUT", "1")
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&o.stdout);
    assert!(stdout.contains("Request failed:"));
    assert!(!stdout.contains("local-placeholder"));
}

#[test]
fn repeated_abbreviated_and_unicode_integer_options() {
    for args in [
        vec!["--page-size", "3", "--page-size", "0"],
        vec!["--page-s", "0"],
        vec!["--page-size", "-١"],
    ] {
        let out = command()
            .env("FACEBOOK_ACCESS_TOKEN", "placeholder")
            .env("FACEBOOK_AD_ACCOUNT_ID", "act_1")
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&out.stdout).contains("LIMIT must be a positive integer"));
    }
}
#[test]
fn critical_level_suppresses_configuration_error() {
    let out = command()
        .env("FACEBOOK_ADS_LOG_LEVEL", "CRITICAL")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
}

#[test]
fn output_errors_are_returned_without_panics() {
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    assert!(facebook_ads_scraper::write_json(&[], &directory).is_err());
    let blocked_parent = directory.join("output.json/child.json");
    assert!(facebook_ads_scraper::write_json(&[], &blocked_parent).is_err());
}

#[test]
fn failed_write_keeps_previous_output() {
    let dir = std::env::temp_dir().join(format!("fb-atomic-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("out.json.tmp")).unwrap();
    let path = dir.join("out.json");
    std::fs::write(&path, "old").unwrap();
    assert!(facebook_ads_scraper::write_json(&[], &path).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
    std::fs::remove_dir_all(dir).unwrap();
}
