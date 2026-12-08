//! Everything the app remembers: debts, income, living costs, assets, settings.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DebtKind {
    CreditCard,
    StudentLoan,
    CarLoan,
    Mortgage,
    PersonalLoan,
    Medical,
    Utility,
    Other,
}

impl DebtKind {
    pub const ALL: [DebtKind; 8] = [
        DebtKind::CreditCard,
        DebtKind::StudentLoan,
        DebtKind::CarLoan,
        DebtKind::Mortgage,
        DebtKind::PersonalLoan,
        DebtKind::Medical,
        DebtKind::Utility,
        DebtKind::Other,
    ];
    pub fn label(self) -> &'static str {
        match self {
            DebtKind::CreditCard => "Credit card",
            DebtKind::StudentLoan => "Student loan",
            DebtKind::CarLoan => "Car loan",
            DebtKind::Mortgage => "Mortgage",
            DebtKind::PersonalLoan => "Personal loan",
            DebtKind::Medical => "Medical bill",
            DebtKind::Utility => "Utility / bill",
            DebtKind::Other => "Other",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Debt {
    pub id: u64,
    pub name: String,
    pub kind: DebtKind,
    pub balance: f64,
    /// Yearly interest rate in percent (APR).
    pub apr: f64,
    pub min_payment: f64,
    /// Day of the month the payment is due (1-31).
    pub due_day: u32,
    /// Position in "my own order" plans (lower goes first).
    pub priority: u32,
}

impl Debt {
    pub fn monthly_interest(&self) -> f64 {
        self.balance * self.apr / 100.0 / 12.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Frequency {
    Weekly,
    EveryTwoWeeks,
    TwiceAMonth,
    Monthly,
    Yearly,
}

impl Frequency {
    pub const ALL: [Frequency; 5] = [
        Frequency::Weekly,
        Frequency::EveryTwoWeeks,
        Frequency::TwiceAMonth,
        Frequency::Monthly,
        Frequency::Yearly,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Frequency::Weekly => "Every week",
            Frequency::EveryTwoWeeks => "Every 2 weeks",
            Frequency::TwiceAMonth => "Twice a month",
            Frequency::Monthly => "Every month",
            Frequency::Yearly => "Every year",
        }
    }
    pub fn per_month(self) -> f64 {
        match self {
            Frequency::Weekly => 52.0 / 12.0,
            Frequency::EveryTwoWeeks => 26.0 / 12.0,
            Frequency::TwiceAMonth => 2.0,
            Frequency::Monthly => 1.0,
            Frequency::Yearly => 1.0 / 12.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Income {
    pub id: u64,
    pub name: String,
    pub amount: f64,
    pub frequency: Frequency,
}

impl Income {
    pub fn monthly(&self) -> f64 {
        self.amount * self.frequency.per_month()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Expense {
    pub id: u64,
    pub name: String,
    /// Amount per month.
    pub amount: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssetKind {
    Cash,
    Savings,
    Retirement,
    Investments,
    Home,
    Vehicle,
    Valuables,
    Other,
}

impl AssetKind {
    pub const ALL: [AssetKind; 8] = [
        AssetKind::Cash,
        AssetKind::Savings,
        AssetKind::Retirement,
        AssetKind::Investments,
        AssetKind::Home,
        AssetKind::Vehicle,
        AssetKind::Valuables,
        AssetKind::Other,
    ];
    pub fn label(self) -> &'static str {
        match self {
            AssetKind::Cash => "Cash & checking",
            AssetKind::Savings => "Savings",
            AssetKind::Retirement => "Retirement",
            AssetKind::Investments => "Investments",
            AssetKind::Home => "Home / property",
            AssetKind::Vehicle => "Vehicle",
            AssetKind::Valuables => "Valuables",
            AssetKind::Other => "Other",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Asset {
    pub id: u64,
    pub name: String,
    pub kind: AssetKind,
    pub value: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Strategy {
    /// Highest interest rate first.
    Avalanche,
    /// Smallest balance first.
    Snowball,
    /// The debt costing the most interest dollars each month first.
    InterestCost,
    /// Largest balance first.
    LargestBalance,
    /// The person's own order.
    Custom,
}

impl Strategy {
    pub const ALL: [Strategy; 5] = [
        Strategy::Avalanche,
        Strategy::Snowball,
        Strategy::InterestCost,
        Strategy::LargestBalance,
        Strategy::Custom,
    ];
    pub fn title(self) -> &'static str {
        match self {
            Strategy::Avalanche => "Highest interest rate first",
            Strategy::Snowball => "Smallest balance first",
            Strategy::InterestCost => "Biggest interest cost first",
            Strategy::LargestBalance => "Largest balance first",
            Strategy::Custom => "My own order",
        }
    }
    pub fn blurb(self) -> &'static str {
        match self {
            Strategy::Avalanche => "Saves the most money overall. Extra money goes to the debt with the highest rate.",
            Strategy::Snowball => "Quick wins. Clear small debts fast and feel the progress early.",
            Strategy::InterestCost => "Targets whichever debt charges you the most dollars of interest each month.",
            Strategy::LargestBalance => "Tackle the biggest weight on your shoulders first.",
            Strategy::Custom => "You choose the order. Use the arrows to arrange your debts.",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub strategy: Strategy,
    /// Extra money per month put toward debt on top of the minimums.
    pub extra_payment: f64,
    pub remind_days_before: u32,
    pub desktop_notifications: bool,
    /// Date (YYYY-MM-DD) of the last time reminders were sent, so they come once a day.
    #[serde(default)]
    pub last_notified: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Paid {
    pub debt_id: u64,
    pub year: i32,
    pub month: u32,
    /// Amount taken off the balance when it was marked paid (so it can be undone).
    #[serde(default)]
    pub amount: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Data {
    pub debts: Vec<Debt>,
    pub incomes: Vec<Income>,
    pub expenses: Vec<Expense>,
    pub assets: Vec<Asset>,
    pub settings: Settings,
    #[serde(default)]
    pub paid: Vec<Paid>,
    pub next_id: u64,
    /// True while the example data is still in place.
    #[serde(default)]
    pub is_sample: bool,
}

impl Data {
    pub fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id
    }

    pub fn total_debt(&self) -> f64 {
        self.debts.iter().map(|d| d.balance).sum()
    }
    pub fn total_min_payments(&self) -> f64 {
        self.debts
            .iter()
            .filter(|d| d.balance > 0.0)
            .map(|d| d.min_payment.min(d.balance))
            .sum()
    }
    pub fn monthly_income(&self) -> f64 {
        self.incomes.iter().map(|i| i.monthly()).sum()
    }
    pub fn monthly_expenses(&self) -> f64 {
        self.expenses.iter().map(|e| e.amount).sum()
    }
    pub fn total_assets(&self) -> f64 {
        self.assets.iter().map(|a| a.value).sum()
    }
    pub fn net_worth(&self) -> f64 {
        self.total_assets() - self.total_debt()
    }
    /// What's left each month after living costs, minimum payments and the extra payment.
    pub fn left_over(&self) -> f64 {
        self.monthly_income() - self.monthly_expenses() - self.total_min_payments() - self.settings.extra_payment
    }
    pub fn is_paid(&self, debt_id: u64, year: i32, month: u32) -> bool {
        self.paid.iter().any(|p| p.debt_id == debt_id && p.year == year && p.month == month)
    }

    pub fn empty() -> Self {
        Data {
            debts: vec![],
            incomes: vec![],
            expenses: vec![],
            assets: vec![],
            settings: Settings {
                strategy: Strategy::Avalanche,
                extra_payment: 0.0,
                remind_days_before: 3,
                desktop_notifications: true,
                last_notified: String::new(),
            },
            paid: vec![],
            next_id: 0,
            is_sample: false,
        }
    }

    pub fn sample() -> Self {
        let mut d = Data::empty();
        d.is_sample = true;
        d.settings.extra_payment = 250.0;
        let debts = [
            ("Rewards Visa", DebtKind::CreditCard, 4_850.0, 24.99, 145.0, 12),
            ("Store card", DebtKind::CreditCard, 1_120.0, 29.49, 40.0, 20),
            ("Car loan", DebtKind::CarLoan, 11_400.0, 6.9, 320.0, 5),
            ("Student loan", DebtKind::StudentLoan, 18_250.0, 4.5, 210.0, 15),
            ("Hospital bill", DebtKind::Medical, 860.0, 0.0, 60.0, 28),
            ("Personal loan", DebtKind::PersonalLoan, 3_300.0, 13.5, 115.0, 9),
        ];
        for (i, (name, kind, balance, apr, min, due)) in debts.into_iter().enumerate() {
            let id = d.new_id();
            d.debts.push(Debt {
                id,
                name: name.into(),
                kind,
                balance,
                apr,
                min_payment: min,
                due_day: due,
                priority: i as u32,
            });
        }
        for (name, amount, frequency) in [
            ("Main job paycheck", 1_850.0, Frequency::EveryTwoWeeks),
            ("Weekend side gig", 320.0, Frequency::Monthly),
        ] {
            let id = d.new_id();
            d.incomes.push(Income { id, name: name.into(), amount, frequency });
        }
        for (name, amount) in [
            ("Rent", 1_350.0),
            ("Groceries", 450.0),
            ("Phone & internet", 120.0),
            ("Gas & transport", 180.0),
            ("Insurance", 140.0),
            ("Fun & personal", 150.0),
        ] {
            let id = d.new_id();
            d.expenses.push(Expense { id, name: name.into(), amount });
        }
        for (name, kind, value) in [
            ("Checking account", AssetKind::Cash, 1_250.0),
            ("Emergency fund", AssetKind::Savings, 2_400.0),
            ("401(k)", AssetKind::Retirement, 9_800.0),
            ("Car (resale value)", AssetKind::Vehicle, 14_500.0),
        ] {
            let id = d.new_id();
            d.assets.push(Asset { id, name: name.into(), kind, value });
        }
        d
    }
}

pub fn data_path() -> Option<PathBuf> {
    dirs::data_dir().map(|p| p.join("SteadyBudget").join("data.json"))
}

pub fn load() -> Data {
    if let Some(path) = data_path() {
        if let Ok(text) = std::fs::read_to_string(&path) {
            if let Ok(data) = serde_json::from_str::<Data>(&text) {
                return data;
            }
        }
    }
    Data::sample()
}

pub fn save_text(text: &str) {
    if let Some(path) = data_path() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
}
