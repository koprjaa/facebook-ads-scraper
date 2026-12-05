// Project: facebook-ads-scraper
// File: tests/models.rs
// Description: Model compatibility and malformed nesting regression tests.
// Author: Jan Alexandr Kopřiva
// Based on facebook-ad-library-scraper by Max Woolf (@minimaxir)
// License: AGPL-3.0-or-later
use facebook_ads_scraper::AdData;
use serde_json::json;
#[test]
fn from_api_full() {
    let a = AdData::from_api(
        &json!({"id":"1","name":"Hero ad","adset":{"id":"10","name":"EU Prospecting"},"campaign":{"id":"100","name":"Q2 Prospecting"},"creative":{"id":"1000","name":"Video v3"}}),
    );
    assert_eq!(
        [
            a.ad_id,
            a.ad_name,
            a.adset_id,
            a.adset_name,
            a.campaign_id,
            a.campaign_name,
            a.creative_id,
            a.creative_name
        ],
        [
            "1",
            "Hero ad",
            "10",
            "EU Prospecting",
            "100",
            "Q2 Prospecting",
            "1000",
            "Video v3"
        ]
    );
}
#[test]
fn from_api_missing_nested() {
    let a = AdData::from_api(&json!({"id":"1","name":"Orphan"}));
    assert_eq!(a.ad_id, "1");
    assert_eq!(a.adset_id, "");
    assert_eq!(a.campaign_name, "");
    assert_eq!(a.creative_id, "");
}
#[test]
fn from_api_fully_empty() {
    assert!(AdData::from_api(&json!({}))
        .to_dict()
        .as_object()
        .unwrap()
        .values()
        .all(|v| v == ""));
}
#[test]
fn to_dict_round_trip() {
    let a = AdData::from_api(&json!({"id":"1","campaign":{"name":"Q2"}})).to_dict();
    assert_eq!(a["ad_id"], "1");
    assert_eq!(a["campaign_name"], "Q2");
    assert_eq!(a.as_object().unwrap().len(), 8);
}
#[test]
fn null_nested_and_python_coercion() {
    let a = AdData::from_api(&json!({"id":null,"name":false,"adset":null,"creative":{"id":123}}));
    assert_eq!(a.ad_id, "None");
    assert_eq!(a.ad_name, "False");
    assert_eq!(a.adset_id, "");
    assert_eq!(a.creative_id, "123");
}

#[test]
fn python_repr_nested_strings() {
    let a = AdData::from_api(&json!({"name":["it's", "\u{0}", "\u{1b}", "\u{a0}"]}));
    assert_eq!(a.ad_name, "[\"it's\", '\\x00', '\\x1b', '\\xa0']");
}
#[test]
fn python_float_formatting_and_large_integer_precision() {
    for (raw, expected) in [
        ("1e-7", "1e-07"),
        ("1e-5", "1e-05"),
        ("1e16", "1e+16"),
        ("1.0", "1.0"),
        ("-0.0", "-0.0"),
        ("0.0001", "0.0001"),
        (
            "123456789012345678901234567890",
            "123456789012345678901234567890",
        ),
    ] {
        let value = serde_json::from_str(&format!("{{\"id\":{raw}}}")).unwrap();
        assert_eq!(AdData::from_api(&value).ad_id, expected);
    }
}
#[test]
fn malformed_top_level_and_nested_values_do_not_panic() {
    for raw in [
        json!(null),
        json!([]),
        json!(1),
        json!({"adset":false,"campaign":[],"creative":"bad"}),
    ] {
        assert_eq!(AdData::from_api(&raw).adset_id, "");
    }
}
