# Plan: Money

LifeOS gets a place for money that answers four questions, one stage at a time:

| Stage | Question | What you can do when it is built | PRs |
| --- | --- | --- | --- |
| A | What do I have? | See your net worth, and let your accounts measure a savings Goal | M1, M2, M3 |
| B | Where does it go? | Import a bank file, and see each month by Category and by Life Aspiration | M4, M5, M6 |
| C | How long does it last? | See the months you could live on what is at hand, and your year of money in the annual review | M7 |
| D | What is coming? | See your subscriptions and bills, and what they cost each month | M8, M9 |

You can stop after any stage and keep something whole. A tenth PR, monthly limits, waits until you have three months of spending to base a limit on.

Nothing is built yet. PPV Pro has no part for money in [the research](research/ppv-pro.md), so every rule here is a LifeOS decision.

## What works today

Before stage A, you can already track one savings number:

1. Make a Number Tracker, "Savings", with your currency as its unit.
2. Name it in the Goal "Six months of savings", with 12000 as the number to reach.
3. Make a Routine without a Goal, "Update balances", on day 1 of every month.

The first two steps were run on 2026-12-26 against a temporary database. The Goal gave a latest value of `8200.5` and a number to reach of `12000`. This is enough for one number. It has no accounts, no debts, no total, and no thousands separators, and it uses one of your eight active Trackers. Stage A adds those.

## Decisions to check

Each has a default, so the work can start without an answer. The first three are costly to change later.

| Question | Default | Why | Change it when |
| --- | --- | --- | --- |
| Which comes first, balances or spending? | Balances | A balance takes a minute a month. Spending needs an import or daily typing before it says anything | You mainly want to know where the money goes. Then build M1, M2, M4, M5, M6, and M3 after them |
| One currency or several? | One, chosen with your first account | Adding up several needs exchange rates for each day | You have accounts in two currencies now |
| Do transactions change a balance? | No. You state a balance, and transactions explain it | An app that computes balances is wrong after the first missing transaction, and then you have to reconcile it | You want a live balance between two updates |
| Where is it in the app? | A fifth zone, **Money**, ⌘5 | No current zone asks about money. M2 begins with a prototype of this and one other place, and you pick | You prefer the other one |
| Which bank file comes first? | CSV | Not known yet. M5 needs the column names of one file from your bank | Your bank gives only PDF or OFX |

## Words

These go into [`GLOSSARY.md`](../GLOSSARY.md) with the PR that builds them.

- **Account**: a place where you have money or owe it, such as "Checking" or "Car loan". Its kind is At hand, Invested, Property, or Debt, and never changes. You can close an Account. It keeps its history.
- **Balance**: what an Account holds on one day, as you state it. An Account has at most one per day, for today or a past day. The Balance of a Debt is what you still owe.
- **Net worth**: the latest Balance of every Account on or before a day, with Debts taken away. It is computed on every read.
- **Transaction**: money that went into or out of one Account on one day. It is spending, income, or a transfer between your own Accounts.
- **Category**: what spending was for, such as "Groceries". A Transaction has one or none. A Category can name the Life Aspiration that it serves.
- **Bill**: a payment that comes back, such as rent or a subscription, with its amount, how often it comes, and its next day.

A Category is not a Topic. A Transaction can have only one Category, so that the parts of a month add up to its total. A record can have five Topics, which would count the same money five times.

## The data

```rust
/// Whole minor units, such as cents. Never a float.
struct Money { minor: i64, currency: Currency }

enum AccountKind { AtHand, Invested, Property, Debt }
struct Balance { account: AccountId, on: NaiveDate, amount: Money }

enum Purpose { Spending { category: Option<CategoryId> }, Income, Transfer }
struct Transaction {
    id: TransactionId, account: AccountId, on: NaiveDate,
    /// Below zero when money went out. Never zero.
    amount: Money, text: String, purpose: Purpose,
}

enum GoalMeasure {
    Tracker { tracker: TrackerId, reach: Option<Decimal> },
    Save { accounts: AccountSet, reach: Money },
    PayOff { debt: AccountId },
}
```

- `Money` is a new type. `Decimal` holds two decimal places, and some currencies have none or three.
- `AccountKind` alone says whether an Account counts as at hand and whether it is taken away from the net worth. No second flag has to agree with it.
- A refund is spending with an amount above zero, so it lowers its Category.
- A transfer counts as neither spending nor income. Without it, paying a credit card would count each purchase twice.
- `Account`, `Transaction`, `Category`, and `Bill` are separate aggregates that name each other by id. A Balance belongs to its Account.

## Order and dependencies

The default landing order is M1, M2, M3, M4, M5, M6, M7, M8, M9.

| PR | Waits for |
| --- | --- |
| M1 Accounts | Nothing |
| M2 Money screen | M1 |
| M3 Goal measure | M2 |
| M4 Transactions | M1 |
| M5 Import | M4 |
| M6 Month | M2, M5 |
| M7 Look back | M2, M4 |
| M8 Bills | M1 |
| M9 Coming up | M2, M8 |
| M10 Limits, later | M6 |

After M1, three PRs can start from `main` at the same time: M2, M4, and M8. M4 and M8 both edit `money.proto` and the CLI's coverage table, and both add a migration. Rebase the second one and renumber its migration before it merges.

Sizes compare with work that is already in this repository. **M** is about the size of "a Goal can count toward a number" (616a573, 578 lines added). **L** is about twice that.

## Rules for every PR

Each PR has these boxes beside its own. They are listed once here.

- [ ] A new call has a command in `crates/cli/tests/cli/coverage.rs` and a row in `failures.rs`.
- [ ] `GLOSSARY.md`, `README.md`, `CHANGELOG.md`, and `skills/lifeos/` say what changed. A changed screen is in `docs/design.md`.
- [ ] Unit: `cargo test -p domain` and `swift test --package-path mac` pass.
- [ ] Live: `cargo test -p server` and `cargo test -p cli` pass against Postgres. A Mac change passes `scripts/mac-e2e.sh`.
- [ ] Perf: `scripts/perf.sh compare` before and after the change lists nothing that got worse. A new call has no earlier figure, so its box below has a limit of its own.
- [ ] Nothing is tried on the installed app. Use the development or a temporary database.
- [ ] No real bank data is in the repository, which is public. Files for tests are made up.
- [ ] The agent skill treats amounts as private, as it does a reflection. `README.md` leaves the money commands out of the list that runs without asking.

## Stage A: what do I have?

### M1. Accounts and balances, on the server and in `lifeos`

Size L. Depends on nothing.

- [ ] **Files.** `crates/domain/src/{money,account}.rs`, `repository.rs`, and `ids.rs`. `crates/server/src/{app,db,grpc}/accounts.rs` and the next migration. `proto/lifeos/v1/money.proto`, with a new `MoneyService`. `crates/cli/src/account.rs`. `skills/lifeos/references/money.md`. An ADR, "Balances are stated, not computed".
- [ ] **Change.** You can create, rename, close, and reopen an Account, record and clear a Balance, and read the net worth of any day. Closing an Account records a Balance of 0 that day, so that the net worth stops counting it.
- [ ] **Result.** `lifeos account create "Checking" --kind at-hand --currency EUR`, `lifeos account record <id> 8200.50`, and `lifeos money show` with each Account, the day of its Balance, and the net worth.
- [ ] **Unit.** Amounts are exact in currencies with 0, 2, and 3 decimal places. More places than the currency has are refused, not rounded. A Balance on a future day is refused.
- [ ] **Live.** In `crates/server/tests/accounts.rs`, accounts of 5,000 at hand and 20,000 invested and a debt of 9,000 give 16,000. The net worth of a day before the last Balance uses the Balance before it. A repeated create lands once. A second currency is refused with a message that says why.
- [ ] **Perf.** In a new `crates/server/tests/money_perf.rs`, `GetNetWorth` p95 with 12 Accounts and ten years of monthly Balances is at most 5 ms.

### M2. The Money screen

Size L. Depends on M1. **You review it before it merges.**

- [ ] **Prototype.** Two HTML versions with the same sample data: a fifth zone, and a tab in Cycles beside Trackers. Build the one you pick.
- [ ] **Files.** `mac/Sources/LifeOSDomain/Money.swift`, `mac/Sources/LifeOSServer/`, `mac/Sources/LifeOSUI/MoneyScreen.swift`, `AppStore.swift`, `Commands.swift`, `mac/Sources/AppDriving/Seed.swift`, and a new `mac/Sources/AppScenario/Money.swift`.
- [ ] **Change.** The screen shows the net worth and its line over the last 12 months, then the Accounts by kind. **Update balances** opens every open Account in one form, with the cursor in the first field and Tab to the next. **Hide amounts** covers every amount, because LifeOS stays open all day.
- [ ] **Result.** Updating five balances takes one form and one Return. A Balance older than 35 days shows its date in `attention`.
- [ ] **Unit.** The 12 points of the line, a month without a Balance, and what each amount shows while hidden.
- [ ] **Live.** The `money` scenario starts with no Account, adds three, updates all of them from the keyboard, and reads the new net worth from the screen and from the server. ⌘Z takes back the update. The empty, offline, and dark and light screens are photographed, and `zoom` covers the form.
- [ ] **Perf.** The app opens the Money screen no slower than Trackers in the same `scripts/perf.sh` run.

### M3. Accounts measure a Goal

Size M. Depends on M2, which brings the Accounts and **Hide amounts** to the Mac. **You review it before it merges.**

- [ ] **Files.** `crates/domain/src/goal.rs`, the `alignment` files of the server, `proto/lifeos/v1/alignment.proto`, `crates/cli/src/goal.rs`, `mac/Sources/LifeOSDomain/{Alignment,LifeData}.swift`, `Dialogs.swift`, `raycast/src/goal.tsx`, and the next migration.
- [ ] **Change.** `GoalMeasure` becomes the enum above. A Goal is measured by a Tracker, by Accounts with an amount to reach, or by a Debt to pay off. The JSON fields for a Tracker stay as they are.
- [ ] **Result.** The Goal's card in Day says "Savings, 8,200 of 12,000 EUR" or "Car loan, 4,200 EUR left". **Hide amounts** turns the first into "Savings, 68%".
- [ ] **Unit.** A Debt cannot be saved toward, and only a Debt can be paid off. A Goal has one measure at most.
- [ ] **Live.** `crates/server/tests/goal_progress.rs` records a Balance and reads the new progress. Goals that already have a Tracker answer exactly as before the migration. The `goals` scenario sets each measure in the form.
- [ ] **Perf.** `GetAspirationDashboard` stays within the limit in `alignment_perf.rs`.

**Stop here if** a monthly look at balances is all you want.

## Stage B: where does it go?

### M4. Transactions and Categories, on the server and in `lifeos`

Size L. Depends on M1.

- [ ] **Files.** `crates/domain/src/{transaction,category}.rs`, the matching `app`, `db`, and `grpc` files, `money.proto`, `crates/cli/src/{transaction,category}.rs`, and the next migration.
- [ ] **Change.** You can add, correct, and remove a Transaction, define Categories, and read one month added up. Removing is allowed, unlike for most of LifeOS, because a mistyped amount is not a part of your life worth keeping.
- [ ] **Result.** `lifeos spend 12.50 "Lunch" --category Food` adds to the Account you used last. `lifeos money month 2027-01` gives spending by Category and by Life Aspiration, income, and what is left.
- [ ] **Unit.** A refund lowers its Category. A transfer changes no total. The Categories and "No Category" add up to the total.
- [ ] **Live.** A month with a salary, five purchases, a refund, and a credit card payment gives the totals worked out by hand in the test. The last day of a month is in that month.
- [ ] **Perf.** `GetMoneyMonth` p95 with 20,000 Transactions is at most 10 ms. Search does not read Transactions, because it reads every text it covers and would slow down for all the others.

### M5. Import a bank file

Size M. Depends on M4, and on the column names of a file from your bank.

- [ ] **Files.** `crates/domain/src/statement.rs`, `crates/cli/src/import.rs`, one new call, the next migration for the remembered columns, and made-up files in `crates/cli/tests/`.
- [ ] **Change.** `lifeos transaction import checking.csv --account <id>` shows what it would add. `--apply` adds it. LifeOS remembers which column is which for each Account. A row gets the Category that you last gave the same text.
- [ ] **Result.** You download a file once a month, and only rows with a new text need a Category.
- [ ] **Unit.** Dates and amounts in the formats `1,234.56` and `1.234,56`, one amount column or two, and a file that is not UTF-8. A row that cannot be read is named with its line number, and then nothing is added.
- [ ] **Live.** The same file twice adds nothing the second time. Two files that overlap by a week add each row once. Two equal coffees on one day stay two. An entry by hand with the same amount within three days is listed as a possible double, and is not merged.
- [ ] **Perf.** An import of 1,000 rows takes less than 2 seconds.

### M6. The month on the Mac

Size L. Depends on M2 and M5. **You review it before it merges.**

- [ ] **Files.** `MoneyScreen.swift`, `mac/Sources/LifeOSDomain/Money.swift`, `Commands.swift`, and the `money` scenario.
- [ ] **Change.** A **Month** tab shows spending by Life Aspiration in its hue, then by Category, beside the month before. Spending that serves no Life Aspiration is neutral and in one group. A list below it has every Transaction, with those without a Category first. **Add spending** is in the palette. You can drop a bank file on the screen.
- [ ] **Result.** The screen answers "is my money going where I say my life is going?"
- [ ] **Unit.** The groups add up to the total. A month with no spending, and the current month compared with the same days of the month before.
- [ ] **Live.** The scenario drops a file, gives three rows a Category from the keyboard, and sees the totals change on the screen and on the server.
- [ ] **Perf.** The Month tab with 20,000 Transactions stored opens no slower than Week in the same run.

**Stop here if** the last two imports felt like a chore. The stages after this one are worth less without spending that is up to date.

## Stage C: how long does it last?

### M7. Months of money, and the year

Size M. Depends on M2 and M4.

- [ ] **Files.** `crates/domain/src/{money,annual_review}.rs`, `crates/server/src/app/annual_reviews.rs`, `money.proto`, `cycles.proto`, `MoneyScreen.swift`, and `YearScreens.swift`.
- [ ] **Change.** Months of money is what is at hand, divided by the average spending of up to three whole months before this one. The annual review shows the net worth at the start and the end of the year, what you earned, spent, and kept, and the five largest Categories.
- [ ] **Result.** "7.5 months at hand, from the spending of 3 months". With no whole month of spending, it is not shown.
- [ ] **Unit.** It rounds down to half a month. Invested money and Property do not count. A month with no spending is left out and not counted as zero.
- [ ] **Live.** A test checks the figure against numbers worked out by hand. The year's figures equal the sum of its twelve months.
- [ ] **Perf.** `GetAnnualReview` stays within the limit in `cycles_perf.rs`, with 20,000 Transactions added to its data.

The weekly review keeps its five steps, and LifeOS gets no monthly review, because DuoCycles replaced it. If you want a reminder, make the Routine "Update balances" on day 1 of every month.

## Stage D: what is coming?

### M8. Bills, on the server and in `lifeos`

Size M. Depends on M1.

- [ ] **Files.** `crates/domain/src/bill.rs`, the matching server files, `money.proto`, `crates/cli/src/bill.rs`, and the next migration.
- [ ] **Change.** A Bill has a name, an amount, a next day, and how often it comes: every week, month, three months, or year. You can end one, and it keeps its history.
- [ ] **Result.** `lifeos bill list` gives what is due in the next 30 days, and what all Bills cost in an average month.
- [ ] **Unit.** A Bill on day 31 comes on the last day of a shorter month, as a Routine does, and on day 31 again after it. A yearly Bill counts as a twelfth.
- [ ] **Live.** A test moves the day over the end of a month and of a leap February, and reads the next days.
- [ ] **Perf.** `ListBills` p95 with 100 Bills is at most 5 ms.

A Bill puts nothing on your day. When you have to pay by hand, a monthly Routine such as "Pay rent every 1st" does that already.

### M9. Coming up, on the Mac

Size M. Depends on M2 and M8. **You review it before it merges.**

- [ ] **Files.** `MoneyScreen.swift`, `mac/Sources/LifeOSDomain/Money.swift`, and the `money` scenario.
- [ ] **Change.** The Money screen gets **Coming up**: the Bills of the next 30 days by date, and the monthly cost of all of them.
- [ ] **Result.** Every subscription is in one list, the most expensive per year first when you choose that order.
- [ ] **Unit.** Both orders, and the 30 days over the end of a year.
- [ ] **Live.** The scenario adds a monthly and a yearly Bill, ends one, and sees the monthly cost change.
- [ ] **Perf.** The Money screen opens within the limit of M2 with 100 Bills.

## Later, only if it earns its place

**M10. Monthly limits.** A Category gets an amount per month, and Month shows what is left of it. Build it when you have three months of spending and can name a Category that you want to hold down. Depends on M6.

These wait for a reason to do them: adding spending from Raycast, a second currency, and finding Bills in your Transactions.

## Left out on purpose

| Not done | Why |
| --- | --- |
| Logging in to your bank | It needs a paid service between LifeOS and the bank, and gives it access to your account. The server is not reachable from outside this Mac, and a file once a month is enough |
| Paying or moving money | LifeOS records your life. A mistake here would cost real money |
| Prices of shares, and tax | Prices need an outside service every day. State the Balance of the Account instead |
| Double-entry bookkeeping | It is for proving that books are right. You want to see where you stand |
| Splitting a Transaction over several Categories | Add two Transactions by hand when it matters |
| A fixed limit for everything from the start | Without months of real spending, a limit is a guess |

## Risks

- **Your habit.** Whether you keep an import up to date for months is not known. That is why stage A needs none, and why stage B has a stop.
- **Your data on this Mac.** The database and its backups are plain files, with no encryption by LifeOS. FileVault protects them when the Mac is off. Check that it is on before M1 is released.
- **AI agents.** An agent that may run `lifeos` can read your amounts, and what it reads goes to the company that runs it.
- **The limits in milliseconds.** They are taken from similar calls and are not measured. M1 and M4 measure the first real figures.
