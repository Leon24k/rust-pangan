use laravel::time::civil::Date;

use crate::support::prices::Change;

const MONTHS: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];

/// `63500` → `Rp63.500`.
pub fn rupiah(amount: i64) -> String {
    let digits = amount.unsigned_abs().to_string();
    let mut grouped = String::new();

    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push('.');
        }
        grouped.push(digit);
    }

    let sign = if amount < 0 { "-" } else { "" };

    format!("{sign}Rp{grouped}")
}

/// `18.04` → `18%` and `2.35` → `2,4%`, without a sign; whole numbers drop the decimal.
pub fn percent(pct: f64) -> String {
    let rounded = (pct.abs() * 10.0).round() / 10.0;

    if rounded.fract() == 0.0 {
        format!("{rounded:.0}%")
    } else {
        format!("{rounded:.1}%").replace('.', ",")
    }
}

/// `2026-12-02` → `2 Desember 2026`.
pub fn date(date: Date) -> String {
    format!("{} {} {}", date.day(), MONTHS[date.month() as usize - 1], date.year())
}

/// `naik 18%, Rp63.500 -> Rp74.900`, or `tetap Rp15.050`.
pub fn movement(change: &Change) -> String {
    let verb = match change.to.cmp(&change.from) {
        std::cmp::Ordering::Greater => "naik",
        std::cmp::Ordering::Less => "turun",
        std::cmp::Ordering::Equal => return format!("tetap {}", rupiah(change.to)),
    };

    format!(
        "{verb} {}, {} -> {}",
        percent(change.pct),
        rupiah(change.from),
        rupiah(change.to)
    )
}

#[cfg(test)]
mod tests {
    use laravel::time::civil::date as civil_date;

    use super::*;

    #[test]
    fn rupiah_groups_thousands_with_dots() {
        assert_eq!(rupiah(63_500), "Rp63.500");
        assert_eq!(rupiah(1_250_000), "Rp1.250.000");
        assert_eq!(rupiah(950), "Rp950");
    }

    #[test]
    fn percent_keeps_one_decimal_only_when_needed() {
        assert_eq!(percent(18.04), "18%");
        assert_eq!(percent(-2.35), "2,4%");
        assert_eq!(percent(0.0), "0%");
    }

    #[test]
    fn dates_spell_out_the_month() {
        assert_eq!(date(civil_date(2026, 12, 2)), "2 Desember 2026");
    }
}
