use crate::models::{Direction, RuleState};
use crate::support::prices::Change;

/// What an alert rule does with the latest price change over its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transition {
    /// Alert the owner; the rule becomes triggered.
    Fire,
    /// The move has faded; the rule is armed again.
    Rearm,
    Stay,
}

/// An armed rule fires once the price has moved `threshold_pct` or more in its direction. A
/// triggered rule rearms only once the move falls below half the threshold, so a price that
/// hovers around the threshold alerts once rather than every day.
pub fn evaluate(direction: Direction, threshold_pct: f64, state: RuleState, change: Option<Change>) -> Transition {
    let Some(change) = change else {
        return Transition::Stay;
    };

    let moved = match direction {
        Direction::Up => change.pct,
        Direction::Down => -change.pct,
    };

    match state {
        RuleState::Armed if moved >= threshold_pct => Transition::Fire,
        RuleState::Triggered if moved < threshold_pct / 2.0 => Transition::Rearm,
        _ => Transition::Stay,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn change(pct: f64) -> Option<Change> {
        let from = 100_000;

        Some(Change {
            from,
            to: from + (pct * 1_000.0) as i64,
            pct,
        })
    }

    #[test]
    fn an_armed_rule_fires_once_the_move_reaches_the_threshold() {
        assert_eq!(
            evaluate(Direction::Up, 15.0, RuleState::Armed, change(15.0)),
            Transition::Fire
        );
        assert_eq!(
            evaluate(Direction::Up, 15.0, RuleState::Armed, change(18.2)),
            Transition::Fire
        );
        assert_eq!(
            evaluate(Direction::Down, 10.0, RuleState::Armed, change(-12.0)),
            Transition::Fire
        );
    }

    #[test]
    fn an_armed_rule_stays_below_the_threshold_or_in_the_other_direction() {
        assert_eq!(
            evaluate(Direction::Up, 15.0, RuleState::Armed, change(14.9)),
            Transition::Stay
        );
        assert_eq!(
            evaluate(Direction::Up, 15.0, RuleState::Armed, change(-30.0)),
            Transition::Stay
        );
        assert_eq!(
            evaluate(Direction::Down, 10.0, RuleState::Armed, change(25.0)),
            Transition::Stay
        );
    }

    #[test]
    fn a_triggered_rule_does_not_fire_again_while_the_price_stays_high() {
        for pct in [15.0, 18.0, 40.0, 7.5] {
            assert_eq!(
                evaluate(Direction::Up, 15.0, RuleState::Triggered, change(pct)),
                Transition::Stay
            );
        }
    }

    #[test]
    fn a_triggered_rule_rearms_once_the_move_falls_below_half_the_threshold() {
        assert_eq!(
            evaluate(Direction::Up, 15.0, RuleState::Triggered, change(7.4)),
            Transition::Rearm
        );
        assert_eq!(
            evaluate(Direction::Up, 15.0, RuleState::Triggered, change(-3.0)),
            Transition::Rearm
        );
        assert_eq!(
            evaluate(Direction::Down, 10.0, RuleState::Triggered, change(-4.0)),
            Transition::Rearm
        );
        assert_eq!(
            evaluate(Direction::Down, 10.0, RuleState::Triggered, change(-6.0)),
            Transition::Stay
        );
    }

    #[test]
    fn a_missing_change_changes_nothing() {
        assert_eq!(evaluate(Direction::Up, 15.0, RuleState::Armed, None), Transition::Stay);
        assert_eq!(
            evaluate(Direction::Down, 15.0, RuleState::Triggered, None),
            Transition::Stay
        );
    }
}
