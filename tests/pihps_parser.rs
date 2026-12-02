use std::collections::HashMap;

use app::support::pihps::{CommodityId, ParseError, ParsedPrice, parse_grid, validate};
use laravel::time::civil::{Date, date};

const GRID: &str = include_str!("fixtures/pihps/grid_jakarta_pusat.json");
const COMMODITIES: &str = include_str!("fixtures/pihps/commodities.json");

fn commodities() -> HashMap<String, CommodityId> {
    let response: serde_json::Value = serde_json::from_str(COMMODITIES).unwrap();

    response["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| {
            let id = item["id"].as_str()?.strip_prefix("com_")?.parse().ok()?;

            Some((item["name"].as_str()?.trim().to_owned(), id))
        })
        .collect()
}

fn price(commodity_id: CommodityId, date: Date, price_rupiah: i64) -> ParsedPrice {
    ParsedPrice {
        commodity_id,
        date,
        price_rupiah,
    }
}

fn parse(body: &str) -> Result<Vec<ParsedPrice>, ParseError> {
    parse_grid(body, &commodities())
}

#[laravel::test]
fn the_real_grid_parses_every_reported_commodity_price() {
    let prices = parse(GRID).unwrap();

    assert_eq!(prices.len(), 147);
    assert!(prices.contains(&price(1, date(2026, 11, 23), 15_050)));
    assert!(prices.iter().all(|price| price.date != date(2026, 12, 2)));
}

#[laravel::test]
fn names_with_trailing_spaces_match_their_trimmed_commodity() {
    let prices = parse(GRID).unwrap();

    assert_eq!(commodities()["Cabai Merah Keriting"], 14);
    assert_eq!(prices.iter().filter(|price| price.commodity_id == 14).count(), 7);
}

#[laravel::test]
fn unrecognized_responses_fail_loudly() {
    let row = |fields: &str| format!(r#"{{"data":[{{{fields}}}]}}"#);
    let cases = [
        ("<html>maintenance</html>".to_owned(), "NotJson"),
        (r#"{"rows":[]}"#.to_owned(), "MissingData"),
        (row(r#""level":2,"23/11/2026":"15,050""#), "MissingField name"),
        (
            row(r#""name":"Beras Kualitas Bawah I","23/11/2026":"15,050""#),
            "MissingField level",
        ),
        (
            row(r#""name":"Beras Organik","level":2,"23/11/2026":"15,050""#),
            "UnknownCommodity",
        ),
        (
            row(r#""name":"Beras Kualitas Bawah I","level":2,"2026-11-23":"15,050""#),
            "BadDateKey",
        ),
        (
            row(r#""name":"Beras Kualitas Bawah I","level":2,"23/11/2026":"15.050""#),
            "BadValue",
        ),
        (
            row(r#""name":"Beras Kualitas Bawah I","level":2,"23/11/2026":"0""#),
            "ZeroValue",
        ),
        (
            row(r#""name":"Beras","level":1,"23/11/2026":"17,000""#),
            "NoCommodityRows",
        ),
    ];

    for (body, expected) in cases {
        let error = parse(&body).unwrap_err();
        let actual = match &error {
            ParseError::NotJson(_) => "NotJson",
            ParseError::MissingData => "MissingData",
            ParseError::MissingField { field: "name", .. } => "MissingField name",
            ParseError::MissingField { field: "level", .. } => "MissingField level",
            ParseError::UnknownCommodity(_) => "UnknownCommodity",
            ParseError::BadDateKey(_) => "BadDateKey",
            ParseError::BadValue { .. } => "BadValue",
            ParseError::ZeroValue { .. } => "ZeroValue",
            ParseError::NoCommodityRows => "NoCommodityRows",
            other => panic!("unexpected error for {body}: {other}"),
        };

        assert_eq!(actual, expected, "{body} failed with: {error}");
    }
}

#[laravel::test]
fn ordinary_price_moves_pass_validation() {
    let prices = [
        price(16, date(2026, 11, 23), 60_000),
        price(16, date(2026, 11, 24), 75_000),
        price(16, date(2026, 11, 25), 50_000),
    ];
    let previous = HashMap::from([(16, 55_000)]);

    assert!(validate(&prices, &previous, 0.5).is_ok());
}

#[laravel::test]
fn a_jump_over_the_limit_is_an_anomaly() {
    let prices = [
        price(16, date(2026, 11, 24), 95_000),
        price(16, date(2026, 11, 23), 60_000),
        price(1, date(2026, 11, 23), 15_050),
    ];
    let previous = HashMap::from([(1, 9_000)]);

    let anomalies = validate(&prices, &previous, 0.5).unwrap_err();

    assert_eq!(anomalies.len(), 2);
    assert_eq!((anomalies[0].commodity_id, anomalies[0].previous), (1, 9_000));
    assert_eq!(
        (anomalies[1].commodity_id, anomalies[1].date, anomalies[1].current),
        (16, date(2026, 11, 24), 95_000)
    );
}
