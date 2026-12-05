// Project: facebook-ads-scraper
// File: src/lib.rs
// Description: Configuration, streaming Graph API client and JSON model.
// Author: Jan Alexandr Kopřiva
// Based on facebook-ad-library-scraper by Max Woolf (@minimaxir)
// License: AGPL-3.0-or-later

use reqwest::Client;
use serde::Serialize;
use serde_json::Value;
use std::{collections::VecDeque, path::PathBuf, time::Duration};

const MAX_RETRIES: u32 = 4;
#[derive(Clone, Debug)]
pub struct Settings {
    pub access_token: String,
    pub ad_account_id: String,
    pub limit: i64,
    pub output_file: PathBuf,
    pub log_level: String,
    pub timeout: i64,
    pub api_version: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            access_token: String::new(),
            ad_account_id: String::new(),
            limit: 100,
            output_file: "processed-ads.json".into(),
            log_level: "INFO".into(),
            timeout: 30,
            api_version: "v20.0".into(),
        }
    }
}
impl Settings {
    pub fn from_env() -> Result<Self, String> {
        Self::from_lookup(|k| std::env::var(k).ok())
    }
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let integer = |key, default| -> Result<i64, String> {
            match get(key) {
                None => Ok(default),
                Some(s) if s.is_empty() => Ok(default),
                Some(s) => parse_integer(&s)
                    .ok_or_else(|| format!("{key} must be an integer, got {}", python_repr(&s))),
            }
        };
        Ok(Self {
            access_token: get("FACEBOOK_ACCESS_TOKEN").unwrap_or_default(),
            ad_account_id: get("FACEBOOK_AD_ACCOUNT_ID").unwrap_or_default(),
            limit: integer("FACEBOOK_ADS_LIMIT", 100)?,
            output_file: normalize_output(&PathBuf::from(
                get("FACEBOOK_ADS_OUTPUT_FILE").unwrap_or_else(|| "processed-ads.json".into()),
            )),
            log_level: get("FACEBOOK_ADS_LOG_LEVEL").unwrap_or_else(|| "INFO".into()),
            timeout: integer("FACEBOOK_ADS_TIMEOUT", 30)?,
            ..Self::default()
        })
    }
    pub fn validate(&self) -> Result<(), String> {
        let error = if self.access_token.is_empty() {
            Some("FACEBOOK_ACCESS_TOKEN environment variable is required")
        } else if self.ad_account_id.is_empty() {
            Some("FACEBOOK_AD_ACCOUNT_ID environment variable is required")
        } else if !self.ad_account_id.starts_with("act_") {
            Some("FACEBOOK_AD_ACCOUNT_ID must start with 'act_'")
        } else if self.limit <= 0 {
            Some("FACEBOOK_ADS_LIMIT must be a positive integer")
        } else if self.timeout <= 0 {
            Some("FACEBOOK_ADS_TIMEOUT must be a positive integer")
        } else {
            None
        };
        if let Some(e) = error {
            return Err(e.into());
        }
        if !["DEBUG", "INFO", "WARNING", "ERROR", "CRITICAL"]
            .contains(&self.log_level.to_uppercase().as_str())
        {
            return Err(format!(
                "FACEBOOK_ADS_LOG_LEVEL must be one of DEBUG/INFO/WARNING/ERROR/CRITICAL, got {}",
                python_repr(&self.log_level)
            ));
        }
        Ok(())
    }
}
pub fn normalize_output(path: &std::path::Path) -> PathBuf {
    let normalized: PathBuf = path
        .components()
        .filter(|c| *c != std::path::Component::CurDir)
        .collect();
    if normalized.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        normalized
    }
}
/// Python accepts Unicode decimal digits, but not other numeric characters.
pub fn parse_integer(raw: &str) -> Option<i64> {
    use unicode_general_category::{get_general_category, GeneralCategory::DecimalNumber};
    let mut normalized = String::new();
    for c in raw.trim().chars() {
        if get_general_category(c) == DecimalNumber {
            let mut start = c as u32;
            while start > 0
                && char::from_u32(start - 1)
                    .is_some_and(|p| get_general_category(p) == DecimalNumber)
            {
                start -= 1;
            }
            normalized.push(char::from(b'0' + ((c as u32 - start) % 10) as u8));
        } else {
            normalized.push(c);
        }
    }
    let digits = normalized.strip_prefix(['+', '-']).unwrap_or(&normalized);
    if digits.is_empty()
        || !digits.as_bytes().iter().enumerate().all(|(i, b)| {
            b.is_ascii_digit()
                || (*b == b'_'
                    && i > 0
                    && i + 1 < digits.len()
                    && digits.as_bytes()[i - 1].is_ascii_digit()
                    && digits.as_bytes()[i + 1].is_ascii_digit())
        })
    {
        return None;
    }
    normalized.replace('_', "").parse().ok()
}
fn python_repr(s: &str) -> String {
    use unicode_general_category::{get_general_category, GeneralCategory::*};
    let quote = if s.contains('\'') && !s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if c != ' '
                && matches!(
                    get_general_category(c),
                    Control
                        | Format
                        | Surrogate
                        | PrivateUse
                        | Unassigned
                        | SpaceSeparator
                        | LineSeparator
                        | ParagraphSeparator
                ) =>
            {
                let n = c as u32;
                if n <= 0xff {
                    out.push_str(&format!("\\x{n:02x}"));
                } else if n <= 0xffff {
                    out.push_str(&format!("\\u{n:04x}"));
                } else {
                    out.push_str(&format!("\\U{n:08x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}
fn python_number(n: &serde_json::Number) -> String {
    let raw = n.to_string();
    if !raw.contains(['.', 'e', 'E']) {
        return raw;
    }
    let Some(value) = n.as_f64().filter(|v| v.is_finite()) else {
        return raw;
    };
    let abs = value.abs();
    if abs != 0.0 && !(1e-4..1e16).contains(&abs) {
        let scientific = format!("{value:e}");
        let (mantissa, exponent) = scientific.split_once('e').expect("scientific notation");
        let exponent: i32 = exponent.parse().expect("formatted exponent");
        format!("{mantissa}e{exponent:+03}")
    } else {
        let fixed = value.to_string();
        if fixed.contains('.') {
            fixed
        } else {
            format!("{fixed}.0")
        }
    }
}
fn python_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}
fn decode_response(bytes: &[u8], content_type: &str) -> String {
    let lower = content_type.to_ascii_lowercase();
    if let Some(label) = lower
        .split(';')
        .find_map(|part| part.trim().strip_prefix("charset="))
    {
        if let Some(encoding) =
            encoding_rs::Encoding::for_label(label.trim_matches(['\'', '"']).as_bytes())
        {
            return encoding.decode_without_bom_handling(bytes).0.into_owned();
        }
    }
    // Requests treats declared JSON as UTF-8; without an encoding it detects JSON Unicode formats.
    if lower
        .split(';')
        .next()
        .is_some_and(|ct| ct.contains("application/json"))
    {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    if lower.starts_with("text/") {
        return bytes.iter().map(|b| char::from(*b)).collect();
    }
    let utf32 = if bytes.starts_with(&[0, 0, 0xfe, 0xff])
        || bytes.get(..4).is_some_and(|b| b[..3] == [0, 0, 0])
    {
        Some(true)
    } else if bytes.starts_with(&[0xff, 0xfe, 0, 0])
        || bytes.get(..4).is_some_and(|b| b[1..] == [0, 0, 0])
    {
        Some(false)
    } else {
        None
    };
    if let Some(big) = utf32 {
        let skip = usize::from(
            bytes.starts_with(&[0, 0, 0xfe, 0xff]) || bytes.starts_with(&[0xff, 0xfe, 0, 0]),
        ) * 4;
        return bytes[skip..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| {
                let b = [b[0], b[1], b[2], b[3]];
                char::from_u32(if big {
                    u32::from_be_bytes(b)
                } else {
                    u32::from_le_bytes(b)
                })
                .unwrap_or('\u{fffd}')
            })
            .collect();
    }
    if bytes.starts_with(&[0xff, 0xfe]) || bytes.get(..4).is_some_and(|b| b[1] == 0 && b[3] == 0) {
        return encoding_rs::UTF_16LE.decode(bytes).0.into_owned();
    }
    if bytes.starts_with(&[0xfe, 0xff]) || bytes.get(..4).is_some_and(|b| b[0] == 0 && b[2] == 0) {
        return encoding_rs::UTF_16BE.decode(bytes).0.into_owned();
    }
    String::from_utf8_lossy(bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes)).into_owned()
}
fn python_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "None".into(),
        Value::Bool(b) => if *b { "True" } else { "False" }.into(),
        Value::Array(a) => format!(
            "[{}]",
            a.iter()
                .map(python_value_repr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::Object(o) => format!(
            "{{{}}}",
            o.iter()
                .map(|(k, v)| format!("{}: {}", python_repr(k), python_value_repr(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Value::Number(n) => python_number(n),
    }
}
fn python_value_repr(v: &Value) -> String {
    if let Value::String(s) = v {
        python_repr(s)
    } else {
        python_str(v)
    }
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct AdData {
    pub ad_id: String,
    pub ad_name: String,
    pub adset_id: String,
    pub adset_name: String,
    pub campaign_id: String,
    pub campaign_name: String,
    pub creative_id: String,
    pub creative_name: String,
}
impl AdData {
    pub fn from_api(ad: &Value) -> Self {
        let field = |v: &Value, k| v.get(k).map(python_str).unwrap_or_default();
        Self {
            ad_id: field(ad, "id"),
            ad_name: field(ad, "name"),
            adset_id: field(&ad["adset"], "id"),
            adset_name: field(&ad["adset"], "name"),
            campaign_id: field(&ad["campaign"], "id"),
            campaign_name: field(&ad["campaign"], "name"),
            creative_id: field(&ad["creative"], "id"),
            creative_name: field(&ad["creative"], "name"),
        }
    }
    pub fn to_dict(&self) -> Value {
        serde_json::to_value(self).expect("string fields are serializable")
    }
}
pub fn scrub_token(message: &str) -> String {
    let mut out = String::new();
    let mut rest = message;
    while let Some(i) = rest.find(['?', '&']) {
        out.push_str(&rest[..=i]);
        rest = &rest[i + 1..];
        if rest
            .get(..13)
            .is_some_and(|s| s.eq_ignore_ascii_case("access_token="))
        {
            out.push_str("access_token=REDACTED");
            rest = &rest[13..];
            let end = rest
                .find(|c: char| c == '&' || c.is_whitespace())
                .unwrap_or(rest.len());
            rest = &rest[end..];
        }
    }
    out.push_str(rest);
    out
}
pub fn log(level: &str, configured: &str, message: &str) {
    let rank = |s: &str| match s {
        "DEBUG" => 10,
        "INFO" => 20,
        "WARNING" => 30,
        "ERROR" => 40,
        "CRITICAL" => 50,
        _ => 20,
    };
    if rank(level) >= rank(&configured.to_uppercase()) {
        println!(
            "{} [{level}] facebook_ads_scraper: {message}",
            chrono::Local::now().format("%H:%M:%S")
        );
    }
}
#[derive(Debug, Clone)]
pub struct FacebookAdsError(pub String);
impl std::fmt::Display for FacebookAdsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for FacebookAdsError {}
pub struct FacebookAdsClient {
    pub settings: Settings,
    http: Client,
    runtime: Option<tokio::runtime::Runtime>,
    endpoint: String,
    logging: bool,
    retry_delay: Duration,
}
impl Drop for FacebookAdsClient {
    fn drop(&mut self) {
        // Runtime destruction must be safe when a synchronous client is dropped in async code.
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}
impl FacebookAdsClient {
    pub const FIELDS: &'static str = "id,name,adset{id,name},campaign{id,name},creative{id,name}";
    pub fn new(settings: Settings) -> Result<Self, FacebookAdsError> {
        let endpoint = format!(
            "https://graph.facebook.com/{}/{}/ads",
            settings.api_version, settings.ad_account_id
        );
        Self::with_endpoint(settings, endpoint)
    }
    /// Explicit endpoint injection supports offline tests and private API gateways.
    pub fn with_endpoint(settings: Settings, endpoint: String) -> Result<Self, FacebookAdsError> {
        // Instant's range is platform-specific, so also cap at what fits in u64 nanoseconds.
        if settings.timeout <= 0
            || settings.timeout as u64 > u64::MAX / 1_000_000_000
            || std::time::Instant::now()
                .checked_add(Duration::from_secs(settings.timeout as u64))
                .is_none()
        {
            return Err(FacebookAdsError("settings.timeout must be positive".into()));
        }
        if settings.access_token.is_empty() {
            return Err(FacebookAdsError("settings.access_token is required".into()));
        }
        let http = Client::builder()
            .user_agent("python-requests/2.31.0")
            .connect_timeout(Duration::from_secs(settings.timeout.max(1) as u64))
            .read_timeout(Duration::from_secs(settings.timeout.max(1) as u64))
            .redirect(reqwest::redirect::Policy::limited(30))
            .build()
            .map_err(|e| FacebookAdsError(e.to_string()))?;
        // A local runtime preserves the synchronous API and read-inactivity timeout.
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| FacebookAdsError(e.to_string()))?;
        Ok(Self {
            settings,
            http,
            runtime: Some(runtime),
            endpoint,
            logging: false,
            retry_delay: Duration::from_secs(2),
        })
    }
    /// Base delay for rate-limit retries; it doubles on each of the `MAX_RETRIES` attempts.
    pub fn set_retry_delay(&mut self, delay: Duration) {
        self.retry_delay = delay;
    }
    pub fn enable_logging(&mut self) {
        self.logging = true;
    }
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }
    fn safe(&self, s: &str) -> String {
        scrub_token(s).replace(&self.settings.access_token, "REDACTED")
    }
    fn info(&self, s: &str) {
        if self.logging {
            log("INFO", &self.settings.log_level, &self.safe(s));
        }
    }
    pub fn iter_ads(&self, limit: Option<i64>) -> AdsIter<'_> {
        AdsIter {
            client: self,
            next: Some(self.endpoint.clone()),
            first: true,
            page: VecDeque::new(),
            fetched: 0,
            limit,
            done: limit.is_some_and(|l| l <= 0),
        }
    }
    /// Ads fetched before the first error, plus that error, so a failed page does not discard earlier ones.
    pub fn fetch_partial(&self, limit: Option<i64>) -> (Vec<Value>, Option<FacebookAdsError>) {
        let mut ads = Vec::new();
        for ad in self.iter_ads(limit) {
            match ad {
                Ok(ad) => ads.push(ad),
                Err(e) => return (ads, Some(e)),
            }
        }
        (ads, None)
    }
    pub fn fetch_all(&self, limit: Option<i64>) -> Result<Vec<Value>, FacebookAdsError> {
        self.iter_ads(limit).collect()
    }
}
pub struct AdsIter<'a> {
    client: &'a FacebookAdsClient,
    next: Option<String>,
    first: bool,
    page: VecDeque<Value>,
    fetched: i64,
    limit: Option<i64>,
    done: bool,
}
impl Iterator for AdsIter<'_> {
    type Item = Result<Value, FacebookAdsError>;
    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        loop {
            if let Some(ad) = self.page.pop_front() {
                self.fetched = self.fetched.saturating_add(1);
                if self.limit.is_some_and(|l| self.fetched >= l) {
                    self.done = true;
                }
                return Some(Ok(ad));
            }
            let Some(url) = self.next.take() else {
                self.client
                    .info(&format!("Fetched {} ads in total", self.fetched));
                self.done = true;
                return None;
            };
            let result = (|| -> Result<(), FacebookAdsError> {
                let c = self.client;
                if tokio::runtime::Handle::try_current().is_ok() {
                    return Err(FacebookAdsError("Synchronous client must run outside an async runtime; use a blocking worker".into()));
                }
                if !self.first {
                    let parsed = reqwest::Url::parse(&url)
                        .map_err(|_| FacebookAdsError("Invalid pagination URL".into()))?;
                    let origin = reqwest::Url::parse(&c.endpoint)
                        .map_err(|_| FacebookAdsError("Invalid endpoint URL".into()))?;
                    if parsed.origin() != origin.origin() {
                        return Err(FacebookAdsError(
                            "Refusing pagination URL on a different origin".into(),
                        ));
                    }
                }
                let first = std::mem::take(&mut self.first);
                let mut attempt = 0;
                let (status, final_url, parsed, text) = loop {
                    let mut request = c
                        .http
                        .get(&url)
                        .bearer_auth(&c.settings.access_token)
                        .header("Accept", "application/json")
                        .header("Connection", "keep-alive");
                    if first {
                        request = request.query(&[
                            ("fields", FacebookAdsClient::FIELDS.to_string()),
                            ("limit", c.settings.limit.to_string()),
                        ]);
                    }
                    let request = request
                        .build()
                        .map_err(|e| FacebookAdsError(c.safe(&format!("Request failed: {e}"))))?;
                    c.info(&format!(
                        "GET {} (fetched so far: {})",
                        request.url(),
                        self.fetched
                    ));
                    let response = c
                        .runtime
                        .as_ref()
                        .expect("runtime exists until client drop")
                        .block_on(async { c.http.execute(request).await })
                        .map_err(|e| FacebookAdsError(c.safe(&format!("Request failed: {e}"))))?;
                    let status = response.status().as_u16();
                    let final_url = response.url().to_string();
                    let content_type = response
                        .headers()
                        .get(reqwest::header::CONTENT_TYPE)
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or("")
                        .to_owned();
                    let bytes = c
                        .runtime
                        .as_ref()
                        .expect("runtime exists until client drop")
                        .block_on(async { response.bytes().await })
                        .map_err(|e| FacebookAdsError(c.safe(&format!("Request failed: {e}"))))?;
                    let text = decode_response(&bytes, &content_type);
                    let parsed = serde_json::from_str::<Value>(&text);
                    // HTTP 429 or Graph rate-limit codes (4, 17, 32, 613) are transient.
                    let rate_limited = status == 429
                        || (status >= 400
                            && parsed
                                .as_ref()
                                .ok()
                                .and_then(|v| v.pointer("/error/code"))
                                .and_then(Value::as_i64)
                                .is_some_and(|code| [4, 17, 32, 613].contains(&code)));
                    if rate_limited && attempt < MAX_RETRIES {
                        c.info(&format!("Rate limited (HTTP {status}), retrying"));
                        std::thread::sleep(c.retry_delay * 2u32.pow(attempt));
                        attempt += 1;
                        continue;
                    }
                    break (status, final_url, parsed, text);
                };
                if status >= 400 {
                    let message = match &parsed {
                        Ok(v) => v
                            .get("error")
                            .and_then(|e| e.get("message"))
                            .filter(|v| python_truthy(v))
                            .map(python_str)
                            .unwrap_or_else(|| python_str(v)),
                        Err(_) => text.chars().take(500).collect(),
                    };
                    return Err(FacebookAdsError(c.safe(&format!(
                        "Graph API returned HTTP {status} for {final_url}: {message}"
                    ))));
                }
                let data = parsed.map_err(|e| {
                    FacebookAdsError(c.safe(&format!("Invalid JSON response: {e}")))
                })?;
                if !data.is_object() || data.get("data").is_some_and(|d| !d.is_array()) {
                    return Err(FacebookAdsError(
                        "Invalid JSON response: expected an object with a data array".into(),
                    ));
                }
                self.page = data
                    .get("data")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default()
                    .into();
                self.next = data
                    .get("paging")
                    .and_then(|v| v.get("next"))
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned);
                Ok(())
            })();
            if let Err(e) = result {
                self.done = true;
                return Some(Err(e));
            }
        }
    }
}
pub fn write_json(ads: &[AdData], path: &std::path::Path) -> Result<(), String> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut bytes = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    ads.serialize(&mut serde_json::Serializer::with_formatter(
        &mut bytes, formatter,
    ))
    .map_err(|e| e.to_string())?;
    let mut temp = path.as_os_str().to_owned();
    temp.push(".tmp");
    let temp = PathBuf::from(temp);
    std::fs::write(&temp, bytes)
        .and_then(|()| std::fs::rename(&temp, path))
        .map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            e.to_string()
        })
}
