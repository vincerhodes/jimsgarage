use serde::Serialize;

use crate::{Expense, PEOPLE};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Transfer {
    pub from: String,
    pub to: String,
    pub amount: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct PersonSummary {
    pub person: String,
    pub paid: f64,
    pub owed: f64,
    pub net: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Settlement {
    pub transfers: Vec<Transfer>,
    pub summary: Vec<PersonSummary>,
}

pub fn calculate_settlement(expenses: &[Expense]) -> Settlement {
    let index_of = |name: &str| PEOPLE.iter().position(|p| *p == name);

    let mut paid = [0.0_f64; PEOPLE.len()];
    let mut owed = [0.0_f64; PEOPLE.len()];

    for expense in expenses {
        if expense.split_with.is_empty() {
            continue;
        }
        let share = expense.amount / expense.split_with.len() as f64;
        if let Some(index) = index_of(&expense.paid_by) {
            paid[index] += expense.amount;
        }
        for person in &expense.split_with {
            if let Some(index) = index_of(person) {
                owed[index] += share;
            }
        }
    }

    let mut balance = [0.0_f64; PEOPLE.len()];
    let summary = PEOPLE
        .iter()
        .enumerate()
        .map(|(index, person)| {
            balance[index] = paid[index] - owed[index];
            PersonSummary {
                person: person.to_string(),
                paid: paid[index],
                owed: owed[index],
                net: balance[index],
            }
        })
        .collect();

    let mut transfers = Vec::new();
    for _ in 0..20 {
        let mut max_creditor = 0;
        let mut max_debtor = 0;
        for index in 0..PEOPLE.len() {
            if balance[index] > balance[max_creditor] {
                max_creditor = index;
            }
            if balance[index] < balance[max_debtor] {
                max_debtor = index;
            }
        }
        if balance[max_creditor] < 0.01 || balance[max_debtor] > -0.01 {
            break;
        }
        let amount = balance[max_creditor].min(-balance[max_debtor]);
        let rounded = (amount * 100.0).round() / 100.0;
        if rounded <= 0.0 {
            break;
        }
        transfers.push(Transfer {
            from: PEOPLE[max_debtor].to_string(),
            to: PEOPLE[max_creditor].to_string(),
            amount: rounded,
        });
        balance[max_debtor] += amount;
        balance[max_creditor] -= amount;
    }

    Settlement { transfers, summary }
}
