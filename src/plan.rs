//! Month-by-month payoff simulation for a chosen focus (strategy).

use crate::model::{Debt, Strategy};

pub const MAX_MONTHS: usize = 600;

#[derive(Clone, Debug, Default)]
pub struct Month {
    /// Balance of each debt (same order as `PlanResult::ids`) at the end of the month.
    pub balances: Vec<f64>,
    /// Payment made to each debt this month.
    pub payments: Vec<f64>,
    pub interest: f64,
}

#[derive(Clone, Debug, Default)]
pub struct PlanResult {
    pub ids: Vec<u64>,
    pub months: Vec<Month>,
    /// Month index (1-based) each debt is paid off, None if never within the limit.
    pub payoff_month: Vec<Option<usize>>,
    /// Debt indexes in the order they get the extra money.
    pub order: Vec<usize>,
    pub total_interest: f64,
    pub total_paid: f64,
    /// True when every debt reaches zero.
    pub finished: bool,
}

impl PlanResult {
    pub fn months_to_free(&self) -> Option<usize> {
        if self.finished { Some(self.months.len()) } else { None }
    }
    pub fn total_balance_series(&self, start: f64) -> Vec<[f64; 2]> {
        let mut v = vec![[0.0, start]];
        for (i, m) in self.months.iter().enumerate() {
            v.push([(i + 1) as f64, m.balances.iter().sum()]);
        }
        v
    }
}

/// Order of debts that receive extra money, by focus.
pub fn focus_order(debts: &[Debt], strategy: Strategy) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..debts.len()).collect();
    let cmp_f = |a: f64, b: f64| a.partial_cmp(&b).unwrap_or(std::cmp::Ordering::Equal);
    match strategy {
        Strategy::Avalanche => idx.sort_by(|&a, &b| {
            cmp_f(debts[b].apr, debts[a].apr).then(cmp_f(debts[a].balance, debts[b].balance))
        }),
        Strategy::Snowball => idx.sort_by(|&a, &b| {
            cmp_f(debts[a].balance, debts[b].balance).then(cmp_f(debts[b].apr, debts[a].apr))
        }),
        Strategy::InterestCost => idx.sort_by(|&a, &b| {
            cmp_f(debts[b].monthly_interest(), debts[a].monthly_interest())
                .then(cmp_f(debts[b].apr, debts[a].apr))
        }),
        Strategy::LargestBalance => idx.sort_by(|&a, &b| cmp_f(debts[b].balance, debts[a].balance)),
        Strategy::Custom => idx.sort_by_key(|&a| debts[a].priority),
    }
    idx
}

/// Simulate paying the debts.
///
/// * `extra` – money per month on top of the minimums.
/// * `rollover` – when a debt is paid off, its minimum keeps going to the next target
///   (that's how snowball/avalanche plans work). Without it, this is "minimums only".
pub fn simulate(debts: &[Debt], strategy: Strategy, extra: f64, rollover: bool) -> PlanResult {
    let n = debts.len();
    let order = focus_order(debts, strategy);
    let mut bal: Vec<f64> = debts.iter().map(|d| d.balance.max(0.0)).collect();
    let mut res = PlanResult {
        ids: debts.iter().map(|d| d.id).collect(),
        payoff_month: vec![None; n],
        order: order.clone(),
        ..Default::default()
    };
    for i in 0..n {
        if bal[i] <= 0.005 {
            res.payoff_month[i] = Some(0);
        }
    }
    let budget: f64 = debts.iter().map(|d| d.min_payment.max(0.0)).sum::<f64>() + extra.max(0.0);

    for m in 0..MAX_MONTHS {
        if bal.iter().all(|b| *b <= 0.005) {
            break;
        }
        let mut month = Month { balances: vec![0.0; n], payments: vec![0.0; n], interest: 0.0 };
        // Interest accrues.
        for i in 0..n {
            if bal[i] > 0.0 {
                let int = bal[i] * debts[i].apr.max(0.0) / 100.0 / 12.0;
                bal[i] += int;
                month.interest += int;
            }
        }
        // Minimum payments.
        let mut spent = 0.0;
        for i in 0..n {
            if bal[i] > 0.0 {
                let p = debts[i].min_payment.max(0.0).min(bal[i]);
                bal[i] -= p;
                month.payments[i] += p;
                spent += p;
            }
        }
        // Extra (and rolled-over minimums) go to targets in focus order.
        let mut pool = if rollover { (budget - spent).max(0.0) } else { extra.max(0.0) };
        for &i in &order {
            if pool <= 0.005 {
                break;
            }
            if bal[i] > 0.0 {
                let p = pool.min(bal[i]);
                bal[i] -= p;
                month.payments[i] += p;
                pool -= p;
            }
        }
        for i in 0..n {
            if bal[i] < 0.005 {
                bal[i] = 0.0;
                if res.payoff_month[i].is_none() {
                    res.payoff_month[i] = Some(m + 1);
                }
            }
        }
        month.balances = bal.clone();
        res.total_interest += month.interest;
        res.total_paid += month.payments.iter().sum::<f64>();
        res.months.push(month);
    }
    res.finished = bal.iter().all(|b| *b <= 0.005);
    res
}
