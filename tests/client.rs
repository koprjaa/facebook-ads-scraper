// Project: facebook-ads-scraper
// File: tests/client.rs
// Description: Offline HTTP compatibility and security regression tests.
// Author: Jan Alexandr Kopřiva
// Based on facebook-ad-library-scraper by Max Woolf (@minimaxir)
// License: AGPL-3.0-or-later
use facebook_ads_scraper::{scrub_token, FacebookAdsClient, Settings};
use httpmock::prelude::*;
use serde_json::json;
fn settings() -> Settings {
    Settings {
        access_token: "local-placeholder".into(),
        ad_account_id: "act_1".into(),
        limit: 2,
        timeout: 1,
        ..Settings::default()
    }
}
fn client(s: &MockServer) -> FacebookAdsClient {
    FacebookAdsClient::with_endpoint(settings(), s.url("/ads")).unwrap()
}
#[test]
fn scrub_token_query_param() {
    let s = scrub_token("https://example.invalid/?access_token=secret&limit=100");
    assert!(!s.contains("secret"));
    assert!(s.contains("access_token=REDACTED"));
}
#[test]
fn scrub_token_preserves_other_params() {
    assert_eq!(
        scrub_token("?limit=100&access_token=secret&fields=id"),
        "?limit=100&access_token=REDACTED&fields=id"
    );
}
#[test]
fn scrub_token_no_token_in_input() {
    assert_eq!(scrub_token("?limit=100"), "?limit=100");
}
#[test]
fn scrub_token_handles_token_as_first_param() {
    assert_eq!(
        scrub_token("?access_token=secret&limit=100"),
        "?access_token=REDACTED&limit=100"
    );
}
#[test]
fn iter_ads_single_page() {
    let s = MockServer::start();
    let m = s.mock(|w, t| {
        w.method(GET)
            .path("/ads")
            .query_param("fields", FacebookAdsClient::FIELDS)
            .query_param("limit", "2");
        t.json_body(json!({"data":[{"id":"1"},{"id":"2"}]}));
    });
    let ads = client(&s)
        .iter_ads(None)
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(ads.len(), 2);
    assert_eq!(ads[0]["id"], "1");
    m.assert();
}
#[test]
fn iter_ads_paginates() {
    let s = MockServer::start();
    let a=s.mock(|w,t|{w.path("/ads");t.json_body(json!({"data":[{"id":"1"},{"id":"2"}],"paging":{"next":s.url("/next?after=cursor123")}}));});
    let b = s.mock(|w, t| {
        w.path("/next")
            .query_param("after", "cursor123")
            .query_param_missing("fields")
            .query_param_missing("limit");
        t.json_body(json!({"data":[{"id":"3"}]}));
    });
    let ads = client(&s).fetch_all(None).unwrap();
    assert_eq!(
        ads.iter()
            .map(|v| v["id"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["1", "2", "3"]
    );
    a.assert();
    b.assert();
}
#[test]
fn iter_ads_respects_global_limit() {
    let s = MockServer::start();
    s.mock(|w, t| {
        w.path("/ads");
        t.json_body(json!({"data":[{"id":"1"},{"id":"2"}],"paging":{"next":s.url("/next")}}));
    });
    let b = s.mock(|w, t| {
        w.path("/next");
        t.json_body(json!({"data":[{"id":"3"},{"id":"4"}],"paging":{"next":s.url("/never")}}));
    });
    assert_eq!(client(&s).fetch_all(Some(3)).unwrap().len(), 3);
    b.assert();
}
#[test]
fn api_error_raises_without_token_in_message() {
    let s = MockServer::start();
    s.mock(|_,t|{t.status(400).json_body(json!({"error":{"message":"Invalid access token local-placeholder ?access_token=another"}}));});
    let e = client(&s).fetch_all(None).unwrap_err().to_string();
    assert!(e.contains("HTTP 400"));
    assert!(e.contains("Invalid access token"));
    assert!(!e.contains("local-placeholder"));
    assert!(!e.contains("another"));
}
#[test]
fn network_failure_raises() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let c = FacebookAdsClient::with_endpoint(settings(), format!("http://{addr}/ads")).unwrap();
    assert!(c
        .fetch_all(None)
        .unwrap_err()
        .to_string()
        .contains("Request failed:"));
}
#[test]
fn empty_access_token_rejected() {
    assert!(FacebookAdsClient::new(Settings::default())
        .err()
        .unwrap()
        .to_string()
        .contains("access_token"));
}
#[test]
fn bearer_header_is_set() {
    let s = MockServer::start();
    let m = s.mock(|w, t| {
        w.header("authorization", "Bearer local-placeholder")
            .header("accept", "application/json")
            .header("user-agent", "python-requests/2.31.0")
            .query_param_missing("access_token");
        t.json_body(json!({"data":[]}));
    });
    client(&s).fetch_all(None).unwrap();
    m.assert();
}
#[test]
fn fetch_all_is_list() {
    let s = MockServer::start();
    s.mock(|_, t| {
        t.json_body(json!({"data":[{},{}]}));
    });
    let result: Vec<_> = client(&s).fetch_all(None).unwrap();
    assert_eq!(result.len(), 2);
}
#[test]
fn empty_page_still_paginates() {
    let s = MockServer::start();
    s.mock(|w, t| {
        w.path("/ads");
        t.json_body(json!({"paging":{"next":s.url("/next")}}));
    });
    s.mock(|w, t| {
        w.path("/next");
        t.json_body(json!({"data":[{}]}));
    });
    assert_eq!(client(&s).fetch_all(None).unwrap().len(), 1);
}
#[test]
fn nonpositive_cap_returns_no_ads() {
    let s = MockServer::start();
    s.mock(|_, t| {
        t.json_body(json!({"data":[{},{}]}));
    });
    for n in [0, -1] {
        assert!(client(&s).fetch_all(Some(n)).unwrap().is_empty());
    }
}
#[test]
fn invalid_json_and_shape() {
    for body in ["not json", "[]", "{\"data\":null}"] {
        let s = MockServer::start();
        s.mock(|_, t| {
            t.body(body);
        });
        assert!(client(&s)
            .fetch_all(None)
            .unwrap_err()
            .to_string()
            .contains("Invalid JSON response:"));
    }
}
#[test]
fn non_json_error_is_truncated() {
    let s = MockServer::start();
    s.mock(|_, t| {
        t.status(503).body("x".repeat(600));
    });
    let e = client(&s).fetch_all(None).unwrap_err().to_string();
    assert!(e.ends_with(&"x".repeat(500)));
    assert!(!e.ends_with(&"x".repeat(501)));
}
#[test]
fn timeout_is_enforced() {
    let s = MockServer::start();
    s.mock(|_, t| {
        t.delay(std::time::Duration::from_secs(2))
            .json_body(json!({"data":[]}));
    });
    assert!(client(&s).fetch_all(None).is_err());
}
#[test]
fn foreign_pagination_origin_rejected() {
    let s = MockServer::start();
    s.mock(|_, t| {
        t.json_body(json!({"data":[],"paging":{"next":"https://example.invalid/ads"}}));
    });
    assert!(client(&s)
        .fetch_all(None)
        .unwrap_err()
        .to_string()
        .contains("different origin"));
}
#[test]
fn logging_child() {
    if let Ok(endpoint) = std::env::var("SCRAPER_TEST_ENDPOINT") {
        let mut c = FacebookAdsClient::with_endpoint(settings(), endpoint).unwrap();
        c.enable_logging();
        c.fetch_all(None).unwrap();
    }
}
#[test]
fn pagination_logs_redact_tokens() {
    let s = MockServer::start();
    s.mock(|w, t| {
        w.path("/ads");
        t.json_body(
            json!({"data":[],"paging":{"next":s.url("/next?access_token=local-placeholder")}}),
        );
    });
    s.mock(|w, t| {
        w.path("/next");
        t.json_body(json!({"data":[]}));
    });
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "logging_child", "--nocapture"])
        .env("SCRAPER_TEST_ENDPOINT", s.url("/ads"))
        .output()
        .unwrap();
    assert!(output.status.success());
    let log = String::from_utf8_lossy(&output.stdout);
    assert!(log.contains("access_token=REDACTED"));
    assert!(!log.contains("local-placeholder"));
    assert!(log.contains("Fetched 0 ads in total"));
}
#[test]
#[cfg_attr(windows, ignore = "reqwest buffers the whole body on Windows")]
fn slow_continuous_response_does_not_hit_total_timeout() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        let (mut socket, _) = listener.accept().unwrap();
        socket.set_nodelay(true).unwrap();
        socket
            .set_read_timeout(Some(std::time::Duration::from_secs(5)))
            .unwrap();
        let mut request = [0; 4096];
        assert!(socket.read(&mut request).unwrap() > 0);
        socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n").unwrap();
        for chunk in b"{\"data\":[]}".chunks(3) {
            std::thread::sleep(std::time::Duration::from_millis(400));
            socket.write_all(chunk).unwrap();
        }
        // Windows resets a socket closed with unread input, which would cut the
        // body short. Half-close and drain so the client sees a clean EOF.
        socket.shutdown(std::net::Shutdown::Write).unwrap();
        let _ = std::io::copy(&mut socket, &mut std::io::sink());
    });
    let c = FacebookAdsClient::with_endpoint(settings(), format!("http://{address}/ads")).unwrap();
    assert!(c.fetch_all(None).unwrap().is_empty());
    server.join().unwrap();
}

#[test]
fn pagination_validation_happens_after_yielding_current_page() {
    for next in ["broken", "https://example.invalid/ads"] {
        let s = MockServer::start();
        s.mock(|_, t| {
            t.json_body(json!({"data":[{"id":"1"}],"paging":{"next":next}}));
        });
        let c = client(&s);
        assert_eq!(c.fetch_all(Some(1)).unwrap(), vec![json!({"id":"1"})]);
        let mut iter = c.iter_ads(None);
        assert_eq!(iter.next().unwrap().unwrap()["id"], "1");
        assert!(iter.next().unwrap().is_err());
        assert!(iter.next().is_none());
    }
}
#[test]
fn false_error_messages_fall_back_to_full_body() {
    for value in [
        json!(false),
        json!(0),
        json!(""),
        json!(null),
        json!([]),
        json!({}),
    ] {
        let s = MockServer::start();
        s.mock(|_, t| {
            t.status(400).json_body(json!({"error":{"message":value}}));
        });
        let error = client(&s).fetch_all(None).unwrap_err().to_string();
        assert!(error.contains("{'error': {'message':"), "{error}");
    }
}
#[test]
fn unicode_response_encodings() {
    let text = "{\"data\":[{\"name\":\"ž🦀\"}]}";
    let mut bodies = vec![
        format!("\u{feff}{text}").into_bytes(),
        text.as_bytes().to_vec(),
    ];
    for big in [false, true] {
        let mut body = if big {
            vec![0xfe, 0xff]
        } else {
            vec![0xff, 0xfe]
        };
        for c in text.encode_utf16() {
            body.extend(if big {
                c.to_be_bytes()
            } else {
                c.to_le_bytes()
            });
        }
        bodies.push(body);
        let mut body = if big {
            vec![0, 0, 0xfe, 0xff]
        } else {
            vec![0xff, 0xfe, 0, 0]
        };
        for c in text.chars() {
            body.extend(if big {
                (c as u32).to_be_bytes()
            } else {
                (c as u32).to_le_bytes()
            });
        }
        bodies.push(body);
    }
    for body in bodies {
        let s = MockServer::start();
        s.mock(|_, t| {
            t.body(body.clone());
        });
        assert_eq!(client(&s).fetch_all(None).unwrap()[0]["name"], "ž🦀");
    }
}
#[test]
fn declared_json_bom_is_rejected_like_requests() {
    let s = MockServer::start();
    s.mock(|_, t| {
        t.header("Content-Type", "application/json")
            .body("\u{feff}{\"data\":[]}");
    });
    assert!(client(&s).fetch_all(None).is_err());
}
#[test]
fn large_json_integers_are_not_rounded() {
    let s = MockServer::start();
    s.mock(|_, t| {
        t.body("{\"data\":[{\"id\":123456789012345678901234567890}]}");
    });
    let ads = client(&s).fetch_all(None).unwrap();
    assert_eq!(ads[0]["id"].to_string(), "123456789012345678901234567890");
}
#[test]
fn async_context_returns_error_and_drops_without_panic() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    runtime.block_on(async {
        let c =
            FacebookAdsClient::with_endpoint(settings(), "http://127.0.0.1:1/ads".into()).unwrap();
        assert!(c
            .fetch_all(None)
            .unwrap_err()
            .to_string()
            .contains("blocking worker"));
    });
}
#[test]
fn invalid_library_timeout_is_rejected() {
    for timeout in [0, -1, i64::MAX] {
        assert!(FacebookAdsClient::with_endpoint(
            Settings {
                timeout,
                ..settings()
            },
            "http://127.0.0.1:1/ads".into()
        )
        .is_err());
    }
}

#[test]
fn gzip_response_is_decoded() {
    let s = MockServer::start();
    s.mock(|_, t| {
        t.header("Content-Encoding", "gzip")
            .header("Content-Type", "application/json")
            .body(include_bytes!("fixtures/page.json.gz"));
    });
    assert_eq!(client(&s).fetch_all(None).unwrap()[0]["id"], "compressed");
}

fn fast(s: &MockServer) -> FacebookAdsClient {
    let mut c = client(s);
    c.set_retry_delay(std::time::Duration::from_millis(1));
    c
}
#[test]
fn rate_limit_is_retried_then_reported() {
    for (status, body) in [
        (429, json!({})),
        (
            400,
            json!({"error":{"code":17,"message":"User request limit reached"}}),
        ),
    ] {
        let s = MockServer::start();
        let m = s.mock(|_, t| {
            t.status(status).json_body(body.clone());
        });
        assert!(fast(&s).fetch_all(None).is_err());
        assert_eq!(m.calls(), 5);
    }
}
#[test]
fn other_client_errors_are_not_retried() {
    let s = MockServer::start();
    let m = s.mock(|_, t| {
        t.status(400)
            .json_body(json!({"error":{"code":190,"message":"bad token"}}));
    });
    assert!(fast(&s).fetch_all(None).is_err());
    assert_eq!(m.calls(), 1);
}
#[test]
fn rate_limit_recovers() {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = std::thread::spawn(move || {
        for reply in [
            "HTTP/1.1 429 Too Many Requests\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 21\r\nConnection: close\r\n\r\n{\"data\":[{\"id\":\"1\"}]}",
        ] {
            let (mut socket, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let _ = socket.read(&mut request).unwrap();
            socket.write_all(reply.as_bytes()).unwrap();
            socket.shutdown(std::net::Shutdown::Write).unwrap();
            let _ = std::io::copy(&mut socket, &mut std::io::sink());
        }
    });
    let mut c =
        FacebookAdsClient::with_endpoint(settings(), format!("http://{address}/ads")).unwrap();
    c.set_retry_delay(std::time::Duration::from_millis(1));
    assert_eq!(c.fetch_all(None).unwrap().len(), 1);
    server.join().unwrap();
}
#[test]
fn fetch_partial_keeps_ads_before_the_error() {
    let s = MockServer::start();
    s.mock(|_, t| {
        t.json_body(json!({"data":[{"id":"1"}],"paging":{"next":"broken"}}));
    });
    let (ads, error) = client(&s).fetch_partial(None);
    assert_eq!(ads, vec![json!({"id":"1"})]);
    assert!(error.is_some());
}
