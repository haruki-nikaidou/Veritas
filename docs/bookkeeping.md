# Bookkeeping

Veritas Bookkeeping is the family's books, behind Veritas's login. Each
member keeps their own accounts and transactions, grouped by the bank or
broker that holds them. Bills everyone shares, such as rent or electricity,
can be made public. Bills, subscriptions and the payouts of term and notice
deposits show up before they are due. Totals and statistics are converted
to one base currency.

## How it works

```mermaid
flowchart LR
    B[Browser] --> W[Bookkeeping<br/>web app, its own host]
    W -- gRPC api --> A[app-server]
    A --> P[(PostgreSQL)]
    C[AI assistants and agents] -- MCP, scripts --> A
```

The web app is one more program beside the
[dashboard](deployment.md), on a host of its own, sharing the dashboard's
login. Everything else runs in `app-server`. The `grpc` worker serves the
web app. The `cron` worker records the recurring payments and the
investment payouts marked *Record automatically*, once an hour.

## Permissions

No built-in role holds these. Put them in a role of your own in the admin
console. The first administrator (root) holds everything.

| Permission | Lets a member |
|---|---|
| `bookkeeping.base` | Open Bookkeeping, keep accounts, institutions, investments, transactions and recurring payments of their own, add and edit categories, and see every member's public transactions and payments. Without it every page answers 403. |
| `bookkeeping.spend_control` | Switch to *Everyone's books*, then see and change every member's accounts, institutions, investments, transactions and recurring payments. Also: open an account or add an institution for another member, delete categories, and manage the currencies on the Settings page. Needs `bookkeeping.base` too. |

To give `bookkeeping.spend_control` without root, add it to the role "Spend
control" after `permissions sync`:

```sh
manage-tool bookkeeping seed-role
```

It creates the role when it is missing; [`manage-tool ai-agent
seed-role`](ai-agent.md#permissions) fills the same role. It prints
`created`, `permission attached` or `already present`, and is safe to run
again. Grant the role in the admin console like any other.

## Setting up

1. Run the [deploy commands](deployment.md#on-every-deploy). `migrate up`
   creates the tables, and `permissions sync` stores the two permissions.
2. Serve the web app from its own host, a sibling of the dashboard's
   (`books.example.com` beside `id.example.com`). It reads the session
   cookie the dashboard sets, the same way the
   [torrent manager](torrent-manager.md#the-web-app) does, and it needs the
   same two settings, neither of which has a default:
   - `SESSION_COOKIE_DOMAIN`, in the environment of **both** web apps: the
     parent domain (`example.com`).
   - Its origin in `app_origins` of `@base/site_metadata`, beside the other
     apps' origins. `config set` replaces the whole setting, so read it
     first and send back what should stay.
3. Its environment is the dashboard's: `EDGE_SECRET`, `GRPC_API_URL`,
   `GRPC_EDGE_URL`, `SESSION_COOKIE_DOMAIN`, and adapter-bun's `ORIGIN`,
   `HOST`, `PORT` and `ADDRESS_HEADER`
   ([reference](https://github.com/suitsu31-club/Airi/blob/main/typescript/dashboard/README.md#environment)).
   The Nix flake builds it as the package `bookkeeping`.
4. Sign in as a member holding `bookkeeping.spend_control` and add the
   first currency on the Settings page. It becomes the base. Until a
   currency exists, nobody can open an account.

## Currencies

Every account is held in one currency, and that never changes. The currency
is listed by its ISO 4217 code, and amounts keep as many decimals as it has
(none for JPY, two for USD).

One currency is the base: account totals, statistics and the balance of
*Everyone's books* are shown in it. Every other currency has a rate: what one
unit of it is worth in the base (`150` for USD with a JPY base). Rates are
entered by hand on the Settings page. Veritas never fetches them, and
converts with today's rate, also for past months.

*Make base* turns another currency into the base and recalculates every
rate, so totals keep their meaning. A currency can be deleted only when no
account is held in it. The base can be deleted only when it is the last
currency.

## Accounts and transactions

An account is a wallet, bank account, credit card, e-money, investment or
other. Its opening balance is what it held before its first transaction
here and may be negative (a card's debt). Its balance is the opening
balance, plus incomes and transfers in, minus expenses and transfers out.

A transaction is one of three kinds:

- An **expense** or an **income** in one account, with an optional category
  of the same kind, a payee and a note.
- A **transfer** between two accounts of the same member: paying off a
  card, or changing money. Between currencies it also records the amount
  received. A transfer has no category and is never public.

An account with transactions can't be deleted. Archive it instead: it keeps
its transactions but is no longer offered for new ones. Deleting an account
with no transactions also deletes its recurring payments, its investment
terms and its share links.

### Institutions

An **institution** is where a member holds accounts: a bank, a broker, an
exchange. It groups that member's accounts on the Accounts page, under its
name and their total in the base currency, and has no balance of its own. A
bank account held in several currencies is one account per currency at the
same institution, and changing money between them is a transfer.

An account is at one institution or at none, chosen when adding or editing
it. Its name is unique at its institution, so two banks can each have an
account named "USD"; the accounts at no institution count as one more
group. Outside the Accounts page an account is shown as
*Institution · Name*.

Deleting an institution keeps its accounts, at no institution. It is refused
while one of them has the name of an account that is at none already:
rename one first. An institution whose accounts are all archived is not
listed until archived accounts are shown.

### Public transactions

A **public** expense or income is shown to every member holding
`bookkeeping.base`, with its owner's name, payee, amount, category and date.
Other members never see which account it came from, and only its owner (or a
spend-control holder) can change it. Use it for what the family pays
together: rent, electricity, the internet.

### Share links

*Share* on an account or a transaction makes a link (`/s/…`) that shows it,
read-only, to any signed-in member holding `bookkeeping.base`. A shared
account shows its transactions too. A link expires after 1, 7 or 30 days, or
never, and its owner can revoke it at any time. An expired or revoked link
says it doesn't exist.

## Investments

*Add investment* on the Accounts page opens a deposit or a bond that pays
interest on what it holds. An investment is an account of kind *Investment*,
which holds the principal, plus its terms. It is one of:

- a **term deposit**, or a **bond** held to maturity: everything is paid
  out on the maturity date;
- a **notice deposit**: no maturity. Money comes back after a notice, a
  set number of days later, and not before a minimum holding period ends.

The page asks for the kind, a name, the institution, and where the
principal comes from: a **funding account** of the same currency, from
which it is transferred on the opening date, or none, for a deposit that
already exists: the principal is then the new account's opening balance. It
also takes the annual rate, the opening date, the maturity date or the
notice and holding days, the account payouts go to (same currency), and an
income category for the interest. A member opens investments for
themself.

The account's page shows the terms, the **book value** (the balance) and an
**estimated value**: the balance plus the interest earned so far. Interest
is always an estimate, simple interest at the annual rate over 365 days a
year, rounded down. Statistics and totals count the book value.

- **Give notice** (notice deposits) asks for the notice date and an amount.
  Leave the amount empty to withdraw everything; an amount takes part of
  the deposit and leaves the rest. A new notice replaces a pending one, and
  *Cancel notice* withdraws it.
- **Record payout** records what came back: the interest, filled in with
  the estimate and to be replaced by what the institution paid, as an
  income of the investment's account, then a transfer of the principal paid
  out and the interest to the payout account. A payout of everything closes
  the investment and archives its account. A partial one leaves the rest,
  with no notice pending. A term deposit broken early is recorded the same
  way, before its maturity.

A term deposit or a bond with a payout account may be set to **Record
automatically at maturity**. The `cron` worker then records the payout on
the maturity date (in UTC), dated that day, with the estimated interest;
correct the interest transaction if the institution paid something else.
Notice deposits are always recorded by hand.

An account of kind *Investment* without terms stays what it was: an account
kept by hand.

The Home page's *Add transaction* leaves investment accounts out of an
expense's accounts, and the form of a bill or a subscription leaves them out
of the accounts to pay from. To book an expense on one, such as a fee, add it
from the account's own page or the Transactions page. An income or a transfer
offers every account, wherever it is added.

## Categories

Categories are shared by the family, in two trees, one for expenses and one
for incomes, each two levels deep: a category and its subcategories. Each has
an icon from the [Tabler](https://tabler.io/icons) set, picked from a short
list or found by searching; the web app serves the icons itself. Any member
can add and edit categories. Deleting one takes
`bookkeeping.spend_control`, and a category with subcategories can't be
deleted. Its transactions and payments become uncategorized.

## Scheduled

The Scheduled page has a tab, each with its own address, for each kind of
payment that comes due: **Bills**, **Subscriptions** and **Investments**.
The Investments tab lists the maturities of term deposits and bonds and
the withdrawals of notice deposits, soonest first, each with the principal
it pays out and the estimated interest; *Record* is the investment's
[Record payout](#investments).

### Recurring payments

A recurring payment is a **bill** (electricity, a card's monthly statement)
or a **subscription** (Netflix, Spotify). A subscription may name its
platform, and the list then shows the platform's icon. *Add bill* and *Add
subscription* on their tabs, and *Edit* on a payment, each open a page of
their own; saving returns to the list. A payment has:

- the account it is paid from, and an amount, unless *Amount varies* is on
  (a card statement, a utility bill);
- either an expense category, or *Pays off another account*: then paying it
  is a transfer to another account of the same member and currency;
- a schedule: every *N* days, weeks, months or years from its next due date,
  optionally until an end date. A monthly payment due on the 31st falls on
  the last day of shorter months, and returns to the 31st after them.
- *Public*: every member sees it, and the transactions it records are
  public.

**Upcoming** on Home lists what is due in the next 30 days, overdue
included: the member's own bills, subscriptions and investment payouts, and
every member's public bills and subscriptions. *Record* asks
for the amount (when it varies) and the date paid, records the transaction,
and moves the payment to its next due date. *Skip* moves it on without a
transaction. Deleting a payment keeps the transactions it recorded.

A payment with a fixed amount may be set to **Record automatically**. The
`cron` worker then records each occurrence on its due date (in UTC), dated
that day. After downtime it catches up on every occurrence it missed, and
when several `cron` processes run, each occurrence is still recorded only
once.

## Everyone's books

A member holding `bookkeeping.spend_control` sees a checkbox item,
*Everyone's books*, in the menu under their name. The browser remembers it.
With it on, every page covers every member's accounts, institutions,
investments, transactions, payments and statistics, each row naming its
owner, and every one of them can be changed. *Add account* and *Add
institution* then take the username of the member to add it for. With it
off, the member sees their own books like anyone else.

## Statistics

The Statistics page sums the member's incomes and expenses (or everyone's,
with *Everyone's books* on) over up to 36 months: by month, by category (with
subcategories counted in their parent), and by currency. The totals by month
and by category are in the base currency at today's rates. Transfers are not
counted.

## AI

Bookkeeping offers AI one toolset, `bookkeeping`, to members holding
`bookkeeping.base`. Through the [MCP server](mcp.md#tools) its tools are
`bookkeeping_accounts`, `bookkeeping_categories`,
`bookkeeping_transactions`, `bookkeeping_upcoming` and
`bookkeeping_add_transaction`. An agent's scripts reach the same operations
under the global `bookkeeping`. They read the member's own books and the
public transactions and payments, and add expenses and incomes. An account
is listed with its institution's name. They never switch to everyone's
books, and can't record transfers, open investments or record payouts.

## When it does not work

| Symptom | Cause |
|---|---|
| Bookkeeping redirects to sign-in again and again | `SESSION_COOKIE_DOMAIN` is unset on one of the web apps, or is not a parent domain of both hosts. |
| Sign-in ends with an error instead of returning to Bookkeeping | Its origin is not in `app_origins`. |
| "You don't have access to Bookkeeping." (403) | The member does not hold `bookkeeping.base`. |
| *Add account* offers no currency | No currency exists yet: a spend-control holder adds one on the Settings page. |
| No Settings page, no *Everyone's books* in the member menu | The member does not hold `bookkeeping.spend_control`. |
| "That payment is not due on that date" | Someone, or the `cron` worker, already recorded or skipped that occurrence. Reload the page. |
| A payment marked *Record automatically* stays due | No process runs the `cron` worker (`APP_MODE` `cron` or `all`). |
| "That payout is not due on that date" | Someone, or the `cron` worker, already recorded that payout, or the notice it belonged to was changed or cancelled. Reload the page. |
| A deposit marked *Record automatically at maturity* stays due | No process runs the `cron` worker, or its payout account was deleted: record the payout by hand and choose an account. |
| An institution can't be deleted: "One of its accounts has the same name…" | Its accounts would join those at no institution, where the name is taken. Rename one of the two accounts. |
| `seed-role` fails | `permissions sync` has not run yet, or a role named "Spend control" exists that is not an organization custom role. |
