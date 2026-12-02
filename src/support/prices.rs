use std::collections::HashMap;

use laravel::time::civil::Date;
use serde::Serialize;

/// A week of trading days, since PIHPS markets report on weekdays.
pub const WEEK: usize = 5;

/// One trading day in a series, with `None` when the commodity had no reported price that day.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Point {
    pub date: Date,
    pub price_rupiah: Option<i64>,
}

/// One region, commodity, and market type's prices over the region's trading days (the dates
/// that region reported any price), oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Series {
    points: Vec<Point>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Change {
    pub from: i64,
    pub to: i64,
    pub pct: f64,
}

impl Series {
    pub fn new(mut points: Vec<Point>) -> Self {
        points.sort_by_key(|point| point.date);

        Self { points }
    }

    /// Lays a commodity's prices over the region's trading days, leaving the days it wasn't
    /// reported empty.
    pub fn over(trading_days: &[Date], prices: &HashMap<Date, i64>) -> Self {
        Self::new(
            trading_days
                .iter()
                .map(|&date| Point {
                    date,
                    price_rupiah: prices.get(&date).copied(),
                })
                .collect(),
        )
    }

    pub fn points(&self) -> &[Point] {
        &self.points
    }
}

/// Compares the latest price with the price `trading_days` trading days before it, or `None`
/// when either end has no price.
pub fn change_over(series: &Series, trading_days: usize) -> Option<Change> {
    let points = series.points();
    let latest = points.iter().rposition(|point| point.price_rupiah.is_some())?;
    let to = points[latest].price_rupiah?;
    let from = points[latest.checked_sub(trading_days)?].price_rupiah?;

    Some(Change {
        from,
        to,
        pct: (to - from) as f64 / from as f64 * 100.0,
    })
}

#[cfg(test)]
mod tests {
    use laravel::time::civil::date;

    use super::*;

    fn series(prices: &[Option<i64>]) -> Series {
        Series::new(
            prices
                .iter()
                .zip(1..)
                .map(|(&price_rupiah, day)| Point {
                    date: date(2026, 11, day),
                    price_rupiah,
                })
                .collect(),
        )
    }

    #[test]
    fn compares_the_latest_price_with_the_one_n_trading_days_earlier() {
        let series = series(&[Some(40_000), Some(41_000), Some(42_000), Some(50_000)]);

        let change = change_over(&series, 3).unwrap();

        assert_eq!((change.from, change.to), (40_000, 50_000));
        assert!((change.pct - 25.0).abs() < 1e-9);
    }

    #[test]
    fn a_missing_end_has_no_change() {
        let earlier_missing = series(&[None, Some(41_000), Some(42_000), Some(50_000)]);
        let too_short = series(&[Some(41_000), Some(50_000)]);
        let never_reported = series(&[None, None, None]);

        assert_eq!(change_over(&earlier_missing, 3), None);
        assert_eq!(change_over(&too_short, 3), None);
        assert_eq!(change_over(&never_reported, 1), None);
        assert_eq!(change_over(&Series::default(), 1), None);
    }

    #[test]
    fn counts_back_from_the_latest_reported_day_across_gaps() {
        let series = series(&[Some(40_000), None, None, Some(44_000), None]);

        let change = change_over(&series, 3).unwrap();

        assert_eq!((change.from, change.to), (40_000, 44_000));
        assert!((change.pct - 10.0).abs() < 1e-9);
    }

    #[test]
    fn lays_prices_over_trading_days_with_gaps_for_unreported_days() {
        let days = [date(2026, 11, 23), date(2026, 11, 24), date(2026, 11, 27)];
        let prices = HashMap::from([(date(2026, 11, 23), 15_000), (date(2026, 11, 27), 15_500)]);

        let series = Series::over(&days, &prices);

        let prices: Vec<_> = series.points().iter().map(|point| point.price_rupiah).collect();
        assert_eq!(prices, [Some(15_000), None, Some(15_500)]);
    }
}
