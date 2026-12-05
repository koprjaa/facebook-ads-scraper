# facebook-ads-scraper

Export ads from your own Facebook ad account to a JSON file.

[![CI](https://github.com/koprjaa/facebook-ads-scraper/actions/workflows/ci.yml/badge.svg)](https://github.com/koprjaa/facebook-ads-scraper/actions/workflows/ci.yml)
[![License: AGPL-3.0-or-later](https://img.shields.io/badge/license-AGPL--3.0--or--later-blue.svg)](LICENSE)

Rust port of [facebook-ad-library-scraper](https://github.com/minimaxir/facebook-ad-library-scraper) by Max Woolf (MIT).

It reads from the Graph Marketing API, so it only sees ads of an account your token belongs to. It does not search the public Ads Library. Each record has the ad, ad set, campaign and creative IDs and names.

## Install

Needs the Rust toolchain.

```sh
cargo install --path .
```

Set two environment variables. The token needs the `ads_read` permission.

- `FACEBOOK_ACCESS_TOKEN`: your Graph API token
- `FACEBOOK_AD_ACCOUNT_ID`: account ID starting with `act_`

## Use

```sh
fb-ads-scraper
fb-ads-scraper --output out/ads.json --limit 1000 --page-size 100
```

The default output file is `processed-ads.json`, with one record per ad:

```json
[
    {
        "ad_id": "23851234567890123",
        "ad_name": "Winter sale carousel",
        "adset_id": "23851234567890456",
        "adset_name": "CZ 25-44 lookalike",
        "campaign_id": "23851234567890789",
        "campaign_name": "Winter sale 2026",
        "creative_id": "23851234567890999",
        "creative_name": "Carousel v2"
    }
]
```

Run `fb-ads-scraper --help` for all options.

## License

AGPL-3.0-or-later. The original Python project by Max Woolf is MIT; its notice is in [LICENSE-UPSTREAM-MIT](LICENSE-UPSTREAM-MIT).
