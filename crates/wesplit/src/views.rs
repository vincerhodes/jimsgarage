use serde::Serialize;
use shared::html::escape_html;

use crate::{settlement::Settlement, Expense, PEOPLE};

fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn shell(body: &str) -> String {
    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>WeSplit</title>
<meta name="description" content="Holiday expense splitting for China">
<link rel="stylesheet" href="/assets/app.css">
</head>
<body>
{body}
<script src="/assets/app.js" defer></script>
</body>
</html>"#
    )
}

pub fn login_page() -> String {
    let options: String = PEOPLE
        .iter()
        .map(|person| format!(r#"<option value="{person}">{}</option>"#, capitalize(person)))
        .collect();
    shell(&format!(
        r#"<div class="login-wrap">
  <div class="login-card">
    <div class="login-hero">
      <div class="login-emoji">&#9986;&#65039;</div>
      <h1 class="brand brand-lg">WeSplit</h1>
      <p class="login-sub">Enter the shared password, then choose your name</p>
    </div>
    <form id="login-form" class="form-stack">
      <div>
        <label class="label" for="login-password">Entry password</label>
        <input id="login-password" type="password" name="password" required autocomplete="current-password" class="input" placeholder="Shared app password">
      </div>
      <div>
        <label class="label" for="login-username">Who are you?</label>
        <select id="login-username" name="username" required class="input">
          <option value="">Select your name...</option>
          {options}
        </select>
      </div>
      <div id="login-error" class="error-box" hidden></div>
      <button type="submit" class="btn-primary">Sign in</button>
    </form>
  </div>
</div>"#
    ))
}

fn header(user: &str) -> String {
    format!(
        r#"<header class="site-header">
  <div class="header-inner">
    <div class="header-brand">
      <h1 class="brand">WeSplit</h1>
      <a href="https://jimsgarage.dev" class="back-link">&larr; jimsgarage.dev</a>
    </div>
    <div class="header-user">
      <span class="user-name">{name}</span>
      <form id="logout-form" action="/api/logout" method="post">
        <button type="submit" class="icon-btn" title="Log out" aria-label="Log out">&#9099;</button>
      </form>
    </div>
  </div>
</header>"#,
        name = escape_html(&capitalize(user))
    )
}

fn bottom_nav(active: &str) -> String {
    let item = |href: &str, key: &str, icon: &str, label: &str| {
        let class = if active == key {
            "nav-item active"
        } else {
            "nav-item"
        };
        format!(r#"<a href="{href}" class="{class}"><span class="nav-icon">{icon}</span><span>{label}</span></a>"#)
    };
    format!(
        r#"<nav class="bottom-nav">{home}{expenses}{settle}</nav>"#,
        home = item("/", "home", "&#8962;", "Home"),
        expenses = item("/expenses", "expenses", "&#129534;", "Expenses"),
        settle = item("/settle", "settle", "&#8646;", "Settle Up"),
    )
}

fn expense_card(expense: &Expense) -> String {
    let per_person = if expense.split_with.is_empty() {
        0.0
    } else {
        expense.amount / expense.split_with.len() as f64
    };
    let split_names = expense
        .split_with
        .iter()
        .map(|person| capitalize(person))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        r#"<div class="card expense-card">
  <div class="expense-main">
    <p class="expense-desc">{description}</p>
    <div class="expense-tags">
      <span class="tag-paid">{paid_by} paid</span>
      <span class="tag-split">&divide; {split_names}</span>
    </div>
    <p class="expense-meta">{date} &middot; &yen;{per_person:.2} each</p>
  </div>
  <div class="expense-side">
    <p class="expense-amount">&yen;{amount:.2}</p>
    <div class="expense-actions">
      <button type="button" class="icon-btn edit-btn" data-id="{id}" title="Edit expense" aria-label="Edit expense">&#9998;</button>
      <button type="button" class="icon-btn delete-btn" data-id="{id}" title="Delete expense" aria-label="Delete expense">&#128465;</button>
    </div>
  </div>
</div>"#,
        description = escape_html(&expense.description),
        paid_by = escape_html(&capitalize(&expense.paid_by)),
        split_names = escape_html(&split_names),
        date = expense.date.format("%-d %b"),
        per_person = per_person,
        amount = expense.amount,
        id = escape_html(&expense.id),
    )
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EditExpense<'a> {
    id: &'a str,
    description: &'a str,
    amount: f64,
    paid_by: &'a str,
    split_with: &'a [String],
    date: String,
}

fn edit_data_json(expenses: &[Expense]) -> String {
    let data: Vec<EditExpense> = expenses
        .iter()
        .map(|expense| EditExpense {
            id: &expense.id,
            description: &expense.description,
            amount: expense.amount,
            paid_by: &expense.paid_by,
            split_with: &expense.split_with,
            date: expense.date.format("%Y-%m-%d").to_string(),
        })
        .collect();
    serde_json::to_string(&data)
        .unwrap_or_else(|_| "[]".to_string())
        .replace('<', "\\u003c")
}

fn expense_modal(user: &str) -> String {
    let payer_options: String = PEOPLE
        .iter()
        .map(|person| {
            let selected = if *person == user { " selected" } else { "" };
            format!(r#"<option value="{person}"{selected}>{}</option>"#, capitalize(person))
        })
        .collect();
    let split_options: String = PEOPLE
        .iter()
        .map(|person| {
            format!(
                r#"<label class="split-option"><input type="checkbox" name="splitWith" value="{person}"><span>{}</span></label>"#,
                capitalize(person)
            )
        })
        .collect();
    format!(
        r#"<div id="expense-modal" class="modal-backdrop" hidden>
  <div class="modal-sheet">
    <div class="modal-head">
      <h2 id="modal-title" class="modal-title">Add Expense</h2>
      <button type="button" id="modal-close" class="icon-btn" aria-label="Close">&#10005;</button>
    </div>
    <form id="expense-form" class="form-stack">
      <input type="hidden" name="id" value="">
      <div>
        <label class="label">Description</label>
        <input type="text" name="description" required placeholder="e.g. Dinner at hutong" class="input">
      </div>
      <div class="form-grid">
        <div>
          <label class="label">Amount (&yen;)</label>
          <div class="amount-wrap">
            <span class="amount-prefix">&yen;</span>
            <input type="number" name="amount" required min="0.01" step="0.01" placeholder="0.00" class="input input-amount">
          </div>
        </div>
        <div>
          <label class="label">Date</label>
          <input type="date" name="date" required class="input">
        </div>
      </div>
      <div>
        <label class="label">Paid by</label>
        <select name="paidBy" class="input">{payer_options}</select>
      </div>
      <div>
        <div class="split-head">
          <label class="label label-inline">Split with</label>
          <div class="split-tools">
            <button type="button" id="split-all" class="link-btn">Select all</button>
            <span class="split-dot">&middot;</span>
            <button type="button" id="split-none" class="link-btn muted">Unselect all</button>
          </div>
        </div>
        <div class="split-grid">{split_options}</div>
      </div>
      <div id="form-error" class="error-box" hidden></div>
      <button type="submit" id="form-submit" class="btn-primary">Add Expense</button>
    </form>
  </div>
</div>"#
    )
}

pub fn expenses_page(user: &str, expenses: &[Expense]) -> String {
    let total: f64 = expenses.iter().map(|expense| expense.amount).sum();
    let total_card = if expenses.is_empty() {
        String::new()
    } else {
        format!(
            r#"<div class="total-card">
  <div>
    <p class="total-label">Total group spend</p>
    <p class="total-amount">&yen;{total:.2}</p>
  </div>
  <p class="total-count">{count} expense{plural}</p>
</div>"#,
            total = total,
            count = expenses.len(),
            plural = if expenses.len() != 1 { "s" } else { "" },
        )
    };
    let list = if expenses.is_empty() {
        r#"<div class="empty-state">
  <p class="empty-emoji">&#129534;</p>
  <p class="empty-title">No expenses yet</p>
  <p class="empty-sub">Tap + to add the first one</p>
</div>"#
        .to_string()
    } else {
        let cards: String = expenses.iter().map(expense_card).collect();
        format!(r#"<div class="card-list">{cards}</div>"#)
    };
    shell(&format!(
        r#"{header}
<main class="page-main">
{total_card}
{list}
</main>
{modal}
<button id="add-btn" class="fab" aria-label="Add expense">+</button>
{nav}
<script type="application/json" id="expenses-data">{data}</script>"#,
        header = header(user),
        total_card = total_card,
        list = list,
        modal = expense_modal(user),
        nav = bottom_nav("expenses"),
        data = edit_data_json(expenses),
    ))
}

pub fn settle_page(user: &str, settlement: &Settlement) -> String {
    let balance_card = settlement
        .summary
        .iter()
        .find(|summary| summary.person == user)
        .map(|summary| {
            let (class, headline) = if summary.net >= 0.0 {
                (
                    "balance-card credit",
                    format!(
                        "{} is owed &yen;{:.2}",
                        escape_html(&capitalize(user)),
                        summary.net
                    ),
                )
            } else {
                (
                    "balance-card debit",
                    format!(
                        "{} owes &yen;{:.2}",
                        escape_html(&capitalize(user)),
                        summary.net.abs()
                    ),
                )
            };
            format!(
                r#"<div class="{class}">
  <p class="balance-label">Your balance</p>
  <p class="balance-amount">{headline}</p>
  <p class="balance-meta">Paid &yen;{paid:.2} &middot; Share &yen;{owed:.2}</p>
</div>"#,
                class = class,
                headline = headline,
                paid = summary.paid,
                owed = summary.owed,
            )
        })
        .unwrap_or_default();

    let transfers = if settlement.transfers.is_empty() {
        r#"<div class="card settled-card">
  <p class="settled-emoji">&#9989;</p>
  <p class="settled-title">All settled up!</p>
</div>"#
        .to_string()
    } else {
        let rows: String = settlement
            .transfers
            .iter()
            .map(|transfer| {
                let mine = transfer.from == user || transfer.to == user;
                let from_class = if transfer.from == user {
                    "transfer-name debtor"
                } else {
                    "transfer-name"
                };
                let to_class = if transfer.to == user {
                    "transfer-name creditor"
                } else {
                    "transfer-name"
                };
                format!(
                    r#"<div class="card transfer-card{mine}">
  <div class="transfer-route">
    <span class="{from_class}">{from}</span>
    <span class="transfer-arrow">&rarr;</span>
    <span class="{to_class}">{to}</span>
  </div>
  <span class="transfer-amount">&yen;{amount:.2}</span>
</div>"#,
                    mine = if mine { " mine" } else { "" },
                    from_class = from_class,
                    from = escape_html(&capitalize(&transfer.from)),
                    to_class = to_class,
                    to = escape_html(&capitalize(&transfer.to)),
                    amount = transfer.amount,
                )
            })
            .collect();
        format!(r#"<div class="transfer-list">{rows}</div>"#)
    };

    let summary_rows: String = settlement
        .summary
        .iter()
        .map(|summary| {
            let net_class = if summary.net >= 0.0 {
                "cell-num net credit-text"
            } else {
                "cell-num net debit-text"
            };
            let net_display = if summary.net >= 0.0 {
                format!("+&yen;{:.2}", summary.net)
            } else {
                format!("&yen;{:.2}", summary.net)
            };
            format!(
                r#"<tr{row_class}>
  <td class="cell-person">{person}</td>
  <td class="cell-num">&yen;{paid:.2}</td>
  <td class="cell-num">&yen;{owed:.2}</td>
  <td class="{net_class}">{net_display}</td>
</tr>"#,
                row_class = if summary.person == user {
                    r#" class="row-me""#
                } else {
                    ""
                },
                person = escape_html(&capitalize(&summary.person)),
                paid = summary.paid,
                owed = summary.owed,
                net_class = net_class,
                net_display = net_display,
            )
        })
        .collect();

    shell(&format!(
        r#"{header}
<main class="page-main stack">
{balance_card}
<section>
  <h2 class="section-title">Payments needed</h2>
  {transfers}
</section>
<section>
  <h2 class="section-title">Summary</h2>
  <div class="card table-card">
    <table class="summary-table">
      <thead>
        <tr>
          <th class="cell-person">Person</th>
          <th class="cell-num">Paid</th>
          <th class="cell-num">Share</th>
          <th class="cell-num">Net</th>
        </tr>
      </thead>
      <tbody>
{summary_rows}
      </tbody>
    </table>
  </div>
</section>
</main>
{nav}"#,
        header = header(user),
        balance_card = balance_card,
        transfers = transfers,
        summary_rows = summary_rows,
        nav = bottom_nav("settle"),
    ))
}
