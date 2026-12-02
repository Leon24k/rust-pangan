use std::collections::HashMap;

use laravel::time::civil::Date;
use serde_json::{Map, Value};

pub type CommodityId = i64;

/// PIHPS dates are Jakarta dates (WIB, UTC+7 all year)...
pub const PIHPS_TIME_ZONE: &str = "Asia/Jakarta";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedPrice {
    pub commodity_id: CommodityId,
    pub date: Date,
    pub price_rupiah: i64,
}

/// A shape the parser doesn't recognize, which means PIHPS changed its response...
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("the PIHPS response is not JSON: {0}")]
    NotJson(String),
    #[error("the PIHPS response has no `data` array")]
    MissingData,
    #[error("PIHPS row {row} has no `{field}`")]
    MissingField { row: usize, field: &'static str },
    #[error("PIHPS row `{name}` has level {level}, but only levels 1 and 2 are known")]
    UnexpectedLevel { name: String, level: i64 },
    #[error("PIHPS commodity `{0}` is not in the commodities table")]
    UnknownCommodity(String),
    #[error("PIHPS column `{0}` is not a dd/mm/yyyy date")]
    BadDateKey(String),
    #[error("PIHPS price for `{commodity}` on {date} is `{value}`, which is neither `-` nor a rupiah amount")]
    BadValue {
        commodity: String,
        date: Date,
        value: String,
    },
    #[error("PIHPS price for `{commodity}` on {date} is zero")]
    ZeroValue { commodity: String, date: Date },
    #[error("the PIHPS response has no commodity rows")]
    NoCommodityRows,
}

/// A price at least the suspect ratio above or below its series' last trusted price that the next
/// price reverts, such as a 10x typo; it's stored but treated as missing.
#[derive(Clone, Debug, PartialEq)]
pub struct Suspect {
    pub commodity_id: CommodityId,
    pub date: Date,
    pub trusted: i64,
    pub price_rupiah: i64,
}

const CATEGORY_LEVEL: i64 = 1;
const COMMODITY_LEVEL: i64 = 2;
const ROW_FIELDS: [&str; 3] = ["no", "name", "level"];

/// Parses a `GetGridDataDaerah` body into commodity prices, skipping `-` (no report).
pub fn parse_grid(body: &str, commodities: &HashMap<String, CommodityId>) -> Result<Vec<ParsedPrice>, ParseError> {
    let response: Value = serde_json::from_str(body).map_err(|error| ParseError::NotJson(error.to_string()))?;
    let rows = response["data"].as_array().ok_or(ParseError::MissingData)?;

    let mut prices = Vec::new();
    let mut commodity_rows = 0;

    for (index, row) in rows.iter().enumerate() {
        let row_number = index + 1;
        let fields = row.as_object().ok_or(ParseError::MissingField {
            row: row_number,
            field: "name",
        })?;
        let name = fields
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .ok_or(ParseError::MissingField {
                row: row_number,
                field: "name",
            })?;
        let level = fields
            .get("level")
            .and_then(Value::as_i64)
            .ok_or(ParseError::MissingField {
                row: row_number,
                field: "level",
            })?;

        match level {
            CATEGORY_LEVEL => continue,
            COMMODITY_LEVEL => {}
            level => {
                return Err(ParseError::UnexpectedLevel {
                    name: name.to_owned(),
                    level,
                });
            }
        }

        let commodity_id = *commodities
            .get(name)
            .ok_or_else(|| ParseError::UnknownCommodity(name.to_owned()))?;

        commodity_rows += 1;
        prices.extend(row_prices(fields, name, commodity_id)?);
    }

    if commodity_rows == 0 {
        return Err(ParseError::NoCommodityRows);
    }

    Ok(prices)
}

/// Flags each price that is `ratio` times (3.0 = 3x) or more above or below the series' last
/// trusted price when the next price comes back within `ratio` of that trusted price. When the
/// next price stays at the new level, the move is real and becomes the trusted price. A series'
/// latest price has no next yet, so it's flagged provisionally and the next import decides it.
///
/// The trusted price before `prices` comes from `trusted`, and the price after them from `next`.
pub fn suspects(
    prices: &[ParsedPrice],
    trusted: &HashMap<CommodityId, i64>,
    next: &HashMap<CommodityId, i64>,
    ratio: f64,
) -> Vec<Suspect> {
    let mut sorted: Vec<&ParsedPrice> = prices.iter().collect();
    sorted.sort_by_key(|price| (price.commodity_id, price.date));

    let mut suspects = Vec::new();

    for series in sorted.chunk_by(|a, b| a.commodity_id == b.commodity_id) {
        let commodity_id = series[0].commodity_id;
        let mut last_trusted = trusted.get(&commodity_id).copied();

        for (index, price) in series.iter().enumerate() {
            let Some(before) = last_trusted.filter(|&before| is_far(before, price.price_rupiah, ratio)) else {
                last_trusted = Some(price.price_rupiah);
                continue;
            };

            let following = series
                .get(index + 1)
                .map(|price| price.price_rupiah)
                .or_else(|| next.get(&commodity_id).copied());

            match following {
                Some(following) if is_far(before, following, ratio) => last_trusted = Some(price.price_rupiah),
                _ => suspects.push(Suspect {
                    commodity_id,
                    date: price.date,
                    trusted: before,
                    price_rupiah: price.price_rupiah,
                }),
            }
        }
    }

    suspects
}

fn is_far(from: i64, to: i64, ratio: f64) -> bool {
    from.max(to) as f64 / from.min(to) as f64 >= ratio
}

fn row_prices(
    fields: &Map<String, Value>,
    name: &str,
    commodity_id: CommodityId,
) -> Result<Vec<ParsedPrice>, ParseError> {
    let mut prices = Vec::new();

    for (key, value) in fields {
        if ROW_FIELDS.contains(&key.as_str()) {
            continue;
        }

        let date = parse_date(key).ok_or_else(|| ParseError::BadDateKey(key.clone()))?;

        if let Some(price_rupiah) = parse_rupiah(value, name, date)? {
            prices.push(ParsedPrice {
                commodity_id,
                date,
                price_rupiah,
            });
        }
    }

    Ok(prices)
}

fn parse_date(key: &str) -> Option<Date> {
    let mut parts = key.split('/');
    let (day, month, year) = (parts.next()?, parts.next()?, parts.next()?);

    if parts.next().is_some() || day.len() != 2 || month.len() != 2 || year.len() != 4 {
        return None;
    }

    if ![day, month, year].iter().all(|part| is_digits(part)) {
        return None;
    }

    Date::new(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?).ok()
}

fn parse_rupiah(value: &Value, commodity: &str, date: Date) -> Result<Option<i64>, ParseError> {
    let bad_value = || ParseError::BadValue {
        commodity: commodity.to_owned(),
        date,
        value: value.as_str().map_or_else(|| value.to_string(), str::to_owned),
    };

    let text = value.as_str().ok_or_else(bad_value)?;

    if text == "-" {
        return Ok(None);
    }

    let mut groups = text.split(',');
    let leading = groups.next().unwrap_or_default();
    let is_grouped = (1..=3).contains(&leading.len())
        && is_digits(leading)
        && groups.all(|group| group.len() == 3 && is_digits(group));

    if !is_grouped {
        return Err(bad_value());
    }

    let amount: i64 = text.replace(',', "").parse().map_err(|_| bad_value())?;

    if amount == 0 {
        return Err(ParseError::ZeroValue {
            commodity: commodity.to_owned(),
            date,
        });
    }

    Ok(Some(amount))
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}
