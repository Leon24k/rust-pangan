use std::collections::HashMap;

use laravel::time::civil::Date;
use serde_json::{Map, Value};

pub type CommodityId = i64;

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

/// A price that moved more than the allowed fraction since the series' previous trading day.
#[derive(Clone, Debug, PartialEq)]
pub struct Anomaly {
    pub commodity_id: CommodityId,
    pub date: Date,
    pub previous: i64,
    pub current: i64,
    pub change: f64,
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

/// Flags each price that moved more than `max_daily_change` (0.5 = 50%) from the series'
/// previous trading day, taken from earlier dates in `prices` or else from `previous`.
pub fn validate(
    prices: &[ParsedPrice],
    previous: &HashMap<CommodityId, i64>,
    max_daily_change: f64,
) -> Result<(), Vec<Anomaly>> {
    let mut series: Vec<&ParsedPrice> = prices.iter().collect();
    series.sort_by_key(|price| (price.commodity_id, price.date));

    let mut anomalies = Vec::new();
    let mut last: Option<(CommodityId, i64)> = None;

    for price in series {
        let before = match last {
            Some((commodity_id, value)) if commodity_id == price.commodity_id => Some(value),
            _ => previous.get(&price.commodity_id).copied(),
        };

        if let Some(before) = before {
            let change = (price.price_rupiah - before).abs() as f64 / before as f64;

            if change > max_daily_change {
                anomalies.push(Anomaly {
                    commodity_id: price.commodity_id,
                    date: price.date,
                    previous: before,
                    current: price.price_rupiah,
                    change,
                });
            }
        }

        last = Some((price.commodity_id, price.price_rupiah));
    }

    if anomalies.is_empty() { Ok(()) } else { Err(anomalies) }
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
