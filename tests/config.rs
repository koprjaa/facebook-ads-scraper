// Project: facebook-ads-scraper
// File: tests/config.rs
// Description: Equivalents of all ten original configuration tests.
// Author: Jan Alexandr Kopřiva
// Based on facebook-ad-library-scraper by Max Woolf (@minimaxir)
// License: AGPL-3.0-or-later
use facebook_ads_scraper::Settings;
fn good() -> Settings {
    Settings {
        access_token: "t".into(),
        ad_account_id: "act_1".into(),
        ..Settings::default()
    }
}
#[test]
fn defaults() {
    let s = Settings::default();
    assert_eq!(s.access_token, "");
    assert_eq!(s.ad_account_id, "");
    assert_eq!(s.limit, 100);
    assert_eq!(s.timeout, 30);
    assert_eq!(s.log_level, "INFO");
    assert_eq!(s.api_version, "v20.0");
}
#[test]
fn from_env_reads_all() {
    let s = Settings::from_lookup(|k| {
        Some(
            match k {
                "FACEBOOK_ACCESS_TOKEN" => "test",
                "FACEBOOK_AD_ACCOUNT_ID" => "act_123",
                "FACEBOOK_ADS_LIMIT" => "250",
                "FACEBOOK_ADS_OUTPUT_FILE" => "out/custom.json",
                "FACEBOOK_ADS_LOG_LEVEL" => "DEBUG",
                "FACEBOOK_ADS_TIMEOUT" => "45",
                _ => return None,
            }
            .into(),
        )
    })
    .unwrap();
    assert_eq!(s.access_token, "test");
    assert_eq!(s.ad_account_id, "act_123");
    assert_eq!(s.limit, 250);
    assert_eq!(
        s.output_file,
        std::path::Path::new("out").join("custom.json")
    );
    assert_eq!(s.log_level, "DEBUG");
    assert_eq!(s.timeout, 45);
}
#[test]
fn validate_missing_token() {
    let mut s = good();
    s.access_token.clear();
    assert!(s.validate().unwrap_err().contains("ACCESS_TOKEN"));
}
#[test]
fn validate_missing_account() {
    let mut s = good();
    s.ad_account_id.clear();
    assert!(s.validate().unwrap_err().contains("AD_ACCOUNT_ID"));
}
#[test]
fn validate_account_must_start_with_act() {
    let mut s = good();
    s.ad_account_id = "123".into();
    assert!(s.validate().unwrap_err().contains("act_"));
}
#[test]
fn validate_non_positive_limit() {
    for n in [0, -1] {
        let mut s = good();
        s.limit = n;
        assert!(s.validate().unwrap_err().contains("LIMIT"));
    }
}
#[test]
fn validate_unknown_log_level() {
    let mut s = good();
    s.log_level = "LOUD".into();
    assert!(s.validate().unwrap_err().contains("LOG_LEVEL"));
}
#[test]
fn int_env_raises_on_garbage() {
    assert!(
        Settings::from_lookup(|k| (k == "FACEBOOK_ADS_LIMIT").then(|| "not-a-number".into()))
            .unwrap_err()
            .contains("must be an integer")
    );
}
#[test]
fn int_env_handles_empty_string_as_default() {
    assert_eq!(
        Settings::from_lookup(|_| Some(String::new()))
            .unwrap()
            .limit,
        100
    );
}
#[test]
fn validate_all_good() {
    good().validate().unwrap();
}
#[test]
fn timeout_and_case_variations() {
    let mut s = good();
    s.timeout = 0;
    assert!(s.validate().unwrap_err().contains("TIMEOUT"));
    s.timeout = 1;
    for level in ["debug", "critical", "WARNING"] {
        s.log_level = level.into();
        s.validate().unwrap();
    }
}
#[test]
fn integer_underscore_syntax() {
    for raw in ["_1", "1_", "1__0", " ", "+_1"] {
        assert!(
            Settings::from_lookup(|k| (k == "FACEBOOK_ADS_LIMIT").then(|| raw.into())).is_err()
        );
    }
    assert_eq!(
        Settings::from_lookup(|k| (k == "FACEBOOK_ADS_LIMIT").then(|| " +1_000 ".into()))
            .unwrap()
            .limit,
        1000
    );
}

#[test]
fn unicode_decimal_integers_and_signs() {
    use facebook_ads_scraper::parse_integer;
    for raw in ["١٢", "１２", " +١_٢ ", "𝟙𝟚"] {
        assert_eq!(parse_integer(raw), Some(12), "{raw}");
    }
    for raw in ["++1", "--1", "+-1", "²", "\u{1c}1", "9223372036854775808"] {
        assert_eq!(parse_integer(raw), None, "{raw}");
    }
}
#[test]
fn error_repr_quotes_and_controls() {
    for (raw, repr) in [
        ("a'b", "\"a'b\""),
        ("\u{1c}1", "'\\x1c1'"),
        ("\u{a0}", "'\\xa0'"),
    ] {
        let e =
            Settings::from_lookup(|k| (k == "FACEBOOK_ADS_LIMIT").then(|| raw.into())).unwrap_err();
        assert!(e.ends_with(repr), "{e}");
    }
}
#[test]
fn output_path_normalization_matches_pathlib() {
    for (input, expected) in [("", "."), ("./a//b/", "a/b")] {
        let settings =
            Settings::from_lookup(|k| (k == "FACEBOOK_ADS_OUTPUT_FILE").then(|| input.into()))
                .unwrap();
        assert_eq!(settings.output_file, std::path::PathBuf::from(expected));
    }
}
