use std::collections::HashMap;

use app::support::pihps::{CommodityId, ParseError, ParsedPrice, parse_grid, suspects};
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
fn a_lone_typo_that_reverts_flags_only_itself() {
    let prices = [
        price(9, date(2026, 11, 24), 170_000),
        price(9, date(2026, 11, 25), 17_000),
        price(9, date(2026, 11, 26), 170_000),
    ];
    let trusted = HashMap::from([(9, 170_000)]);

    let suspects = suspects(&prices, &trusted, &HashMap::new(), 3.0);

    assert_eq!(suspects.len(), 1);
    assert_eq!(
        (suspects[0].date, suspects[0].trusted, suspects[0].price_rupiah),
        (date(2026, 11, 25), 170_000, 17_000)
    );
}

#[laravel::test]
fn a_real_chili_spike_is_not_suspect() {
    let prices = [
        price(12, date(2026, 8, 17), 28_400),
        price(12, date(2026, 8, 18), 56_600),
        price(16, date(2026, 8, 18), 95_000),
    ];
    let trusted = HashMap::from([(16, 62_500)]);

    assert_eq!(suspects(&prices, &trusted, &HashMap::new(), 3.0), []);
}

#[laravel::test]
fn the_first_trusted_price_comes_from_the_batch_when_none_is_stored() {
    let prices = [
        price(1, date(2026, 11, 24), 150_500),
        price(1, date(2026, 11, 23), 15_050),
        price(16, date(2026, 11, 23), 25_000),
    ];
    let trusted = HashMap::from([(16, 75_000)]);

    let suspects = suspects(&prices, &trusted, &HashMap::new(), 3.0);

    let flagged: Vec<_> = suspects
        .iter()
        .map(|suspect| (suspect.commodity_id, suspect.date))
        .collect();
    assert_eq!(flagged, [(1, date(2026, 11, 24)), (16, date(2026, 11, 23))]);
}

#[laravel::test]
fn a_lasting_3x_shift_flags_nothing() {
    let prices = [
        price(9, date(2026, 11, 24), 10_000),
        price(9, date(2026, 11, 25), 30_000),
        price(9, date(2026, 11, 26), 30_000),
    ];

    assert_eq!(suspects(&prices, &HashMap::new(), &HashMap::new(), 3.0), []);
}

#[laravel::test]
fn a_typo_as_the_first_price_does_not_flag_the_prices_after_it() {
    let prices = [
        price(9, date(2026, 11, 23), 17_000),
        price(9, date(2026, 11, 24), 170_000),
        price(9, date(2026, 11, 25), 171_000),
        price(9, date(2026, 11, 26), 170_000),
    ];

    assert_eq!(suspects(&prices, &HashMap::new(), &HashMap::new(), 3.0), []);
}

#[laravel::test]
fn the_latest_far_off_price_is_flagged_until_the_next_day_confirms_it() {
    let today = [
        price(9, date(2026, 11, 24), 10_000),
        price(9, date(2026, 11, 25), 30_000),
    ];
    let tomorrow = [
        price(9, date(2026, 11, 24), 10_000),
        price(9, date(2026, 11, 25), 30_000),
        price(9, date(2026, 11, 26), 30_500),
    ];

    let provisional = suspects(&today, &HashMap::new(), &HashMap::new(), 3.0);
    assert_eq!(
        provisional.iter().map(|suspect| suspect.date).collect::<Vec<_>>(),
        [date(2026, 11, 25)]
    );
    assert_eq!(suspects(&tomorrow, &HashMap::new(), &HashMap::new(), 3.0), []);
}

#[laravel::test]
fn a_stored_price_after_the_batch_decides_its_last_price() {
    let prices = [price(9, date(2026, 8, 29), 10_000), price(9, date(2026, 8, 30), 30_000)];

    let persisted = suspects(&prices, &HashMap::new(), &HashMap::from([(9, 31_000)]), 3.0);
    let reverted = suspects(&prices, &HashMap::new(), &HashMap::from([(9, 10_500)]), 3.0);

    assert_eq!(persisted, []);
    assert_eq!(reverted.len(), 1);
    assert_eq!((reverted[0].date, reverted[0].trusted), (date(2026, 8, 30), 10_000));
}
