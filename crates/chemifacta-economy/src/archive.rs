//! Economy archive JSON (W4). Schema 3 is written; schema 2 (pre-W4: every
//! entry as booked, the whole replay log) is read, and written only by
//! `Economy::new_legacy_archive` for fixtures, byte for byte as before.
//!
//! Schema 3 (`docs/planet/W4-economy.md`):
//! - `ledger_keys`: `[category, description, region(, destination)]` of
//!   ledger rows; `ledger_days`: distinct days of detail rows, each a flat
//!   `[key, |amount|, key, |amount|, ...]` list (the sign follows the
//!   category). Both are shared by the state and the snapshot.
//! - a ledger is `{shared?, summaries?, opening?, days?}`: summary rows as
//!   flat `[key, day delta, last - first day, count, |amount|, balance
//!   delta]` sextets; detail rows as `[day delta, day pattern]` pairs from
//!   the balance `opening`, balances recomputed and checked on load.
//! - `base`: the verified snapshot. Fields equal to the current state are
//!   listed in `same`; its orders are indices into the current orders or
//!   explicit; its ledger shares the current leading summary rows (`shared`).
//! - `commands`: the log after `base`; a run of ledger posts is
//!   `[first row, count]` into the current ledger, whose detail rows keep
//!   every entry since the snapshot.
//! - orders (W4.1): an order's assay session omits its inspection
//!   `definition` when it is exactly (byte for byte) the one regenerated
//!   from the order's definition; loading regenerates it. Sessions written
//!   with the definition (schema 3 before W4.1, or one that differs) load
//!   as written. Schema 2 always writes and requires the definition.
use std::{
    collections::{BTreeMap, HashMap},
    fmt,
    sync::Arc,
};

use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{
        self, IgnoredAny, MapAccess, SeqAccess, Visitor,
        value::{MapAccessDeserializer, SeqAccessDeserializer},
    },
    ser::Error as _,
};

use crate::{
    ChallengeSession, Command, EconomyConfig, EconomyError, LEGACY_SCHEMA, LedgerCategory,
    LedgerEntry, LedgerRegion, LedgerSummary, MAX_MONEY, Order, OrderDefinition, OrderGenerator,
    OrderState, PendingSale, SCHEMA, SNAPSHOT_INTERVAL_DAYS, SaveData, State,
    chunked::Chunked,
    export::ExportState,
    ledger::{self, DETAIL_DAYS, Ledger},
    loan::Loan,
    market::{CityMarket, MarketState},
    require, snapshot_day,
};

type Key = (LedgerCategory, String, LedgerRegion);

fn invalid(message: &str) -> EconomyError {
    EconomyError::Invalid(message.into())
}

// ---------------------------------------------------------------- writing

pub(crate) fn serialize<S: Serializer>(data: &SaveData, serializer: S) -> Result<S::Ok, S::Error> {
    if data.schema_version == LEGACY_SCHEMA {
        return LegacyOut {
            schema_version: data.schema_version,
            seed: data.seed,
            config: &data.config,
            definitions: &data.definitions,
            state: StateOut::new(&data.state, Rows(&data.state.ledger), false),
            commands: Seq(&data.commands),
        }
        .serialize(serializer);
    }
    let mut dict = Dictionary::default();
    let ledger = dict
        .columns(&data.state.ledger, 0)
        .map_err(S::Error::custom)?;
    let base = match &data.base {
        Some(base) => Some(BaseOut::new(base, &data.state, &mut dict).map_err(S::Error::custom)?),
        None => None,
    };
    let commands = commands_out(data).map_err(S::Error::custom)?;
    CurrentOut {
        schema_version: data.schema_version,
        seed: data.seed,
        config: &data.config,
        definitions: &data.definitions,
        ledger_keys: dict.keys.iter().map(|k| KeyOut(*k)).collect(),
        ledger_days: dict.days,
        state: StateOut::new(&data.state, ledger, true),
        base,
        commands,
    }
    .serialize(serializer)
}

/// Pre-W4 field order and forms (`SaveData` and `State` of 7d2e1dc).
#[derive(Serialize)]
struct LegacyOut<'a> {
    schema_version: u32,
    seed: u64,
    config: &'a EconomyConfig,
    definitions: &'a [OrderDefinition],
    state: StateOut<'a, Rows<'a>>,
    commands: Seq<'a, Command>,
}

#[derive(Serialize)]
struct CurrentOut<'a> {
    schema_version: u32,
    seed: u64,
    config: &'a EconomyConfig,
    definitions: &'a [OrderDefinition],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ledger_keys: Vec<KeyOut<'a>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ledger_days: Vec<Vec<u64>>,
    state: StateOut<'a, Columns>,
    #[serde(skip_serializing_if = "Option::is_none")]
    base: Option<BaseOut<'a>>,
    commands: Vec<CommandOut<'a>>,
}

#[derive(Serialize)]
struct StateOut<'a, L: Serialize> {
    day: u64,
    funds: u64,
    gross_income: u64,
    gross_expenses: u64,
    ledger: L,
    orders: OrdersOut<'a>,
    generator: &'a OrderGenerator,
    pending_sales: &'a [PendingSale],
    #[serde(skip_serializing_if = "Option::is_none")]
    market: Option<&'a MarketState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exports: Option<&'a ExportState>,
    #[serde(skip_serializing_if = "<[Loan]>::is_empty")]
    loans: &'a [Loan],
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    cities: &'a BTreeMap<u32, CityMarket>,
}

impl<'a, L: Serialize> StateOut<'a, L> {
    fn new(state: &'a State, ledger: L, compact: bool) -> Self {
        Self {
            day: state.day,
            funds: state.funds,
            gross_income: state.gross_income,
            gross_expenses: state.gross_expenses,
            ledger,
            orders: OrdersOut {
                orders: &state.orders,
                compact,
            },
            generator: &state.generator,
            pending_sales: &state.pending_sales,
            market: state.market.as_ref(),
            exports: state.exports.as_ref(),
            loans: &state.loans,
            cities: &state.cities,
        }
    }
}

struct Seq<'a, T>(&'a Chunked<T>);

impl<T: Clone + Serialize> Serialize for Seq<'_, T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.iter())
    }
}

struct Rows<'a>(&'a Ledger);

impl Serialize for Rows<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.iter())
    }
}

struct KeyOut<'a>((LedgerCategory, &'a str, LedgerRegion));

impl Serialize for KeyOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (category, description, region) = self.0;
        match region.destination {
            None => (category, description, region.region).serialize(serializer),
            Some(to) => (category, description, region.region, to).serialize(serializer),
        }
    }
}

/// A saved ledger (state or snapshot).
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Columns {
    /// Snapshot only: leading summary rows equal to the current ledger's.
    #[serde(default, skip_serializing_if = "is_zero")]
    shared: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    summaries: Vec<i64>,
    #[serde(default, skip_serializing_if = "is_zero")]
    opening: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    days: Vec<u64>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

const SUMMARY_WIDTH: usize = 6;

#[derive(Default)]
struct Dictionary<'a> {
    keys: Vec<(LedgerCategory, &'a str, LedgerRegion)>,
    key_index: HashMap<(LedgerCategory, &'a str, LedgerRegion), u64>,
    days: Vec<Vec<u64>>,
    day_index: HashMap<Vec<u64>, u64>,
}

fn signed(n: u64) -> Result<i64, String> {
    i64::try_from(n).map_err(|_| "ledger value exceeds the archive range".to_string())
}

impl<'a> Dictionary<'a> {
    fn key(&mut self, entry: &'a LedgerEntry) -> u64 {
        let key = (entry.category, entry.description.as_str(), entry.region);
        let next = self.keys.len() as u64;
        *self.key_index.entry(key).or_insert_with(|| {
            self.keys.push(key);
            next
        })
    }

    fn day(&mut self, pattern: Vec<u64>) -> u64 {
        let next = self.days.len() as u64;
        if let Some(&i) = self.day_index.get(&pattern) {
            return i;
        }
        self.days.push(pattern.clone());
        self.day_index.insert(pattern, next);
        next
    }

    /// Summary rows after the first `shared` ones, then all detail rows.
    fn columns(&mut self, ledger: &'a Ledger, shared: usize) -> Result<Columns, String> {
        let mut columns = Columns {
            shared: shared as u64,
            ..Columns::default()
        };
        let (mut day, mut balance) = match shared.checked_sub(1) {
            Some(last) => {
                let row = ledger.summaries().get(last).expect("shared row");
                (row.day, row.balance)
            }
            None => (0, 0),
        };
        for row in ledger.summaries().iter().skip(shared) {
            let s = row.summary.ok_or("summary row without a period")?;
            let key = self.key(row);
            columns.summaries.extend([
                signed(key)?,
                signed(row.day)? - signed(day)?,
                signed(s.last_day - s.first_day)?,
                signed(s.count)?,
                signed(row.amount.unsigned_abs())?,
                signed(row.balance)? - signed(balance)?,
            ]);
            (day, balance) = (row.day, row.balance);
        }
        let details = ledger.details();
        let Some(first) = details.first() else {
            return Ok(columns);
        };
        columns.opening = first
            .balance
            .checked_add_signed(-first.amount)
            .ok_or("ledger running balance")?;
        let mut balance = columns.opening;
        let mut day = 0;
        let mut pattern = Vec::new();
        let mut current = first.day;
        for row in details.iter() {
            if row.day != current {
                let index = self.day(std::mem::take(&mut pattern));
                columns.days.extend([current - day, index]);
                day = current;
                current = row.day;
            }
            // Balances are recomputed on load: never write a broken chain.
            balance = balance
                .checked_add_signed(row.amount)
                .filter(|b| *b == row.balance)
                .ok_or("ledger running balance")?;
            let key = self.key(row);
            pattern.extend([key, row.amount.unsigned_abs()]);
        }
        let index = self.day(pattern);
        columns.days.extend([current - day, index]);
        Ok(columns)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Field {
    Generator,
    PendingSales,
    Market,
    Exports,
    Loans,
    Cities,
}

#[derive(Serialize)]
struct BaseOut<'a> {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    same: Vec<Field>,
    day: u64,
    funds: u64,
    gross_income: u64,
    gross_expenses: u64,
    ledger: Columns,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    orders: Vec<OrderOut<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    generator: Option<&'a OrderGenerator>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pending_sales: Option<&'a [PendingSale]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    market: Option<&'a MarketState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exports: Option<&'a ExportState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    loans: Option<&'a [Loan]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cities: Option<&'a BTreeMap<u32, CityMarket>>,
}

/// A field of the snapshot: the default (omitted), equal to the current
/// one (listed in `same`), or written.
fn field<'a, T: PartialEq + ?Sized>(
    base: &'a T,
    current: &T,
    default: bool,
    name: Field,
    same: &mut Vec<Field>,
) -> Option<&'a T> {
    if default {
        None
    } else if base == current {
        same.push(name);
        None
    } else {
        Some(base)
    }
}

impl<'a> BaseOut<'a> {
    fn new(base: &'a State, current: &'a State, dict: &mut Dictionary<'a>) -> Result<Self, String> {
        let shared = base
            .ledger
            .summaries()
            .iter()
            .zip(current.ledger.summaries().iter())
            .take_while(|(a, b)| a == b)
            .count();
        let ledger = dict.columns(&base.ledger, shared)?;
        let mut same = Vec::new();
        let generator = Some(&base.generator).filter(|g| **g != current.generator);
        if generator.is_none() {
            same.push(Field::Generator);
        }
        let pending_sales = field(
            base.pending_sales.as_slice(),
            current.pending_sales.as_slice(),
            base.pending_sales.is_empty(),
            Field::PendingSales,
            &mut same,
        );
        let market = field(
            &base.market,
            &current.market,
            base.market.is_none(),
            Field::Market,
            &mut same,
        )
        .and_then(Option::as_ref);
        let exports = field(
            &base.exports,
            &current.exports,
            base.exports.is_none(),
            Field::Exports,
            &mut same,
        )
        .and_then(Option::as_ref);
        let loans = field(
            base.loans.as_slice(),
            current.loans.as_slice(),
            base.loans.is_empty(),
            Field::Loans,
            &mut same,
        );
        let cities = field(
            &base.cities,
            &current.cities,
            base.cities.is_empty(),
            Field::Cities,
            &mut same,
        );
        let orders = base
            .orders
            .iter()
            .map(|order| {
                match current
                    .orders
                    .iter()
                    .position(|o| o.definition.id == order.definition.id && o == order)
                {
                    Some(i) => OrderOut::Index(i as u64),
                    None => OrderOut::Order(order),
                }
            })
            .collect();
        Ok(Self {
            same,
            day: base.day,
            funds: base.funds,
            gross_income: base.gross_income,
            gross_expenses: base.gross_expenses,
            ledger,
            orders,
            generator,
            pending_sales,
            market,
            exports,
            loans,
            cities,
        })
    }
}

enum OrderOut<'a> {
    Index(u64),
    Order(&'a Order),
}

impl Serialize for OrderOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Index(i) => i.serialize(serializer),
            Self::Order(order) => CompactOrder(order).serialize(serializer),
        }
    }
}

/// The orders of a state: as stored (schema 2) or with regenerable session
/// definitions omitted (schema 3).
struct OrdersOut<'a> {
    orders: &'a [Order],
    compact: bool,
}

impl Serialize for OrdersOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.compact {
            serializer.collect_seq(self.orders.iter().map(CompactOrder))
        } else {
            serializer.collect_seq(self.orders)
        }
    }
}

/// An order whose session omits its inspection definition when that is
/// exactly the one regenerated from the order's definition (W4.1).
struct CompactOrder<'a>(&'a Order);

impl Serialize for CompactOrder<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Out<'a> {
            definition: &'a OrderDefinition,
            state: &'a OrderState,
            accepted_day: Option<u64>,
            deadline_day: Option<u64>,
            session: serde_json::Value,
        }
        let order = self.0;
        match compact_session(order).map_err(S::Error::custom)? {
            Some(session) => Out {
                definition: &order.definition,
                state: &order.state,
                accepted_day: order.accepted_day,
                deadline_day: order.deadline_day,
                session,
            }
            .serialize(serializer),
            None => order.serialize(serializer),
        }
    }
}

/// The session without its definition, if the definition is regenerable.
/// Compared as canonical JSON text (sorted keys, shortest round-trip
/// numbers), so it holds only when the bytes are the same: -0.0 is not 0.0.
fn compact_session(order: &Order) -> Result<Option<serde_json::Value>, String> {
    let mut session = serde_json::to_value(&order.session).map_err(|e| e.to_string())?;
    let map = session
        .as_object_mut()
        .ok_or("an order's session is not an object")?;
    let Some(stored) = map.get("definition") else {
        return Err("an order's session without its definition".into());
    };
    let Ok(regenerated) = order.definition.inspection_definition() else {
        return Ok(None);
    };
    let regenerated = serde_json::to_value(regenerated).map_err(|e| e.to_string())?;
    let text = |v: &serde_json::Value| serde_json::to_string(v).map_err(|e| e.to_string());
    if text(stored)? != text(&regenerated)? {
        return Ok(None);
    }
    map.remove("definition");
    Ok(Some(session))
}

enum CommandOut<'a> {
    Command(&'a Command),
    Posts(u64, u64),
}

impl Serialize for CommandOut<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Command(command) => command.serialize(serializer),
            Self::Posts(first, count) => (first, count).serialize(serializer),
        }
    }
}

fn post_matches(command: &Command, row: &LedgerEntry) -> bool {
    let Command::Post {
        category,
        amount,
        description,
        income,
        region,
    } = command
    else {
        return false;
    };
    row.summary.is_none()
        && row.category == *category
        && row.amount.unsigned_abs() == *amount
        && (row.amount > 0) == *income
        && row.description == *description
        && row.region == *region
}

/// Runs of ledger posts as row ranges of the current ledger. Every post
/// since the snapshot booked one detail row, consecutive posts consecutive
/// rows; the earliest equal rows from the snapshot day on are used (a post
/// is rebuilt from its row, so any equal row gives the same command).
fn commands_out(data: &SaveData) -> Result<Vec<CommandOut<'_>>, String> {
    let ledger = &data.state.ledger;
    let start_day = data.base.as_ref().map_or(1, |b| b.day);
    let mut pointer = ledger.summaries().len()
        + ledger
            .details()
            .iter()
            .take_while(|r| r.day < start_day)
            .count();
    let commands: Vec<&Command> = data.commands.iter().collect();
    let mut out = Vec::with_capacity(commands.len());
    let mut i = 0;
    while i < commands.len() {
        if !matches!(commands[i], Command::Post { .. }) {
            out.push(CommandOut::Command(commands[i]));
            i += 1;
            continue;
        }
        let end = (i..commands.len())
            .find(|&j| !matches!(commands[j], Command::Post { .. }))
            .unwrap_or(commands.len());
        let run = &commands[i..end];
        let found = (pointer..=ledger.len().saturating_sub(run.len())).find(|&p| {
            run.iter()
                .enumerate()
                .all(|(k, c)| ledger.get(p + k).is_some_and(|row| post_matches(c, row)))
        });
        match found {
            Some(p) => {
                out.push(CommandOut::Posts(p as u64, run.len() as u64));
                pointer = p + run.len();
                i = end;
            }
            None => return Err("ledger post without its ledger row".into()),
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- reading

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WireIn {
    schema_version: u32,
    seed: u64,
    config: EconomyConfig,
    definitions: Vec<OrderDefinition>,
    #[serde(default)]
    ledger_keys: Option<Vec<KeyIn>>,
    #[serde(default)]
    ledger_days: Option<Vec<Vec<u64>>>,
    state: StateIn,
    #[serde(default)]
    base: Option<BaseIn>,
    commands: Vec<CommandIn>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StateIn {
    day: u64,
    funds: u64,
    gross_income: u64,
    gross_expenses: u64,
    ledger: LedgerIn,
    orders: Vec<OrderWire>,
    generator: OrderGenerator,
    pending_sales: Vec<PendingSale>,
    #[serde(default)]
    market: Option<MarketState>,
    #[serde(default)]
    exports: Option<ExportState>,
    #[serde(default)]
    loans: Vec<Loan>,
    #[serde(default)]
    cities: BTreeMap<u32, CityMarket>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BaseIn {
    #[serde(default)]
    same: Vec<Field>,
    day: u64,
    funds: u64,
    gross_income: u64,
    gross_expenses: u64,
    ledger: Columns,
    #[serde(default)]
    orders: Vec<OrderIn>,
    #[serde(default)]
    generator: Option<OrderGenerator>,
    #[serde(default)]
    pending_sales: Option<Vec<PendingSale>>,
    #[serde(default)]
    market: Option<MarketState>,
    #[serde(default)]
    exports: Option<ExportState>,
    #[serde(default)]
    loans: Option<Vec<Loan>>,
    #[serde(default)]
    cities: Option<BTreeMap<u32, CityMarket>>,
}

/// Schema 2 rows (a list) or schema 3 columns (an object).
enum LedgerIn {
    Rows(Vec<LedgerEntry>),
    Columns(Columns),
}

impl<'de> Deserialize<'de> for LedgerIn {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = LedgerIn;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("ledger rows or ledger columns")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<LedgerIn, A::Error> {
                Vec::deserialize(SeqAccessDeserializer::new(seq)).map(LedgerIn::Rows)
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<LedgerIn, A::Error> {
                Columns::deserialize(MapAccessDeserializer::new(map)).map(LedgerIn::Columns)
            }
        }
        deserializer.deserialize_any(V)
    }
}

/// A command (an object) or a run of ledger posts `[first row, count]`.
enum CommandIn {
    Command(Command),
    Posts(u64, u64),
}

impl<'de> Deserialize<'de> for CommandIn {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = CommandIn;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a command or a run of ledger posts")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<CommandIn, A::Error> {
                <(u64, u64)>::deserialize(SeqAccessDeserializer::new(seq))
                    .map(|(first, count)| CommandIn::Posts(first, count))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<CommandIn, A::Error> {
                Command::deserialize(MapAccessDeserializer::new(map)).map(CommandIn::Command)
            }
        }
        deserializer.deserialize_any(V)
    }
}

/// An order as read, and whether its session's definition was omitted
/// (regenerated here; schema 3 only).
struct OrderWire {
    order: Order,
    omitted: bool,
}

impl<'de> Deserialize<'de> for OrderWire {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Raw {
            definition: OrderDefinition,
            state: OrderState,
            accepted_day: Option<u64>,
            deadline_day: Option<u64>,
            session: serde_json::Value,
        }
        let raw = Raw::deserialize(deserializer)?;
        let mut session = raw.session;
        let map = session
            .as_object_mut()
            .ok_or_else(|| de::Error::custom("an order's session must be an object"))?;
        let omitted = !map.contains_key("definition");
        if omitted {
            let definition = raw
                .definition
                .inspection_definition()
                .map_err(de::Error::custom)?;
            map.insert(
                "definition".into(),
                serde_json::to_value(definition).map_err(de::Error::custom)?,
            );
        }
        // The session's own load checks run on the completed session.
        let session = ChallengeSession::deserialize(session).map_err(de::Error::custom)?;
        Ok(Self {
            order: Order {
                definition: raw.definition,
                state: raw.state,
                accepted_day: raw.accepted_day,
                deadline_day: raw.deadline_day,
                session,
            },
            omitted,
        })
    }
}

fn orders(wires: Vec<OrderWire>, may_omit: bool) -> Result<Vec<Order>, EconomyError> {
    require(
        may_omit || wires.iter().all(|w| !w.omitted),
        "schema 2 order sessions must hold their definitions",
    )?;
    Ok(wires.into_iter().map(|w| w.order).collect())
}

/// A snapshot order: an index into the current orders, or written out.
enum OrderIn {
    Index(u64),
    Order(Box<OrderWire>),
}

impl<'de> Deserialize<'de> for OrderIn {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = OrderIn;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an order index or an order")
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> Result<OrderIn, E> {
                Ok(OrderIn::Index(v))
            }
            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<OrderIn, A::Error> {
                OrderWire::deserialize(MapAccessDeserializer::new(map))
                    .map(|o| OrderIn::Order(Box::new(o)))
            }
        }
        deserializer.deserialize_any(V)
    }
}

struct KeyIn(Key);

impl<'de> Deserialize<'de> for KeyIn {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = KeyIn;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("[category, description, region(, destination)]")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<KeyIn, A::Error> {
                let missing = || de::Error::custom("incomplete ledger key");
                let category: LedgerCategory = seq.next_element()?.ok_or_else(missing)?;
                let description: String = seq.next_element()?.ok_or_else(missing)?;
                let region: u32 = seq.next_element()?.ok_or_else(missing)?;
                let destination: Option<u32> = seq.next_element()?;
                if seq.next_element::<IgnoredAny>()?.is_some() {
                    return Err(de::Error::custom("ledger key has extra values"));
                }
                Ok(KeyIn((
                    category,
                    description,
                    LedgerRegion {
                        region,
                        destination,
                    },
                )))
            }
        }
        deserializer.deserialize_seq(V)
    }
}

pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<SaveData, D::Error> {
    let wire = WireIn::deserialize(deserializer)?;
    decode(wire).map_err(de::Error::custom)
}

fn decode(wire: WireIn) -> Result<SaveData, EconomyError> {
    match wire.schema_version {
        LEGACY_SCHEMA => decode_legacy(wire),
        SCHEMA => decode_current(wire),
        _ => Err(invalid("unsupported economy save schema")),
    }
}

fn state(input: StateIn, ledger: Ledger, may_omit: bool) -> Result<State, EconomyError> {
    Ok(State {
        day: input.day,
        funds: input.funds,
        gross_income: input.gross_income,
        gross_expenses: input.gross_expenses,
        ledger,
        orders: orders(input.orders, may_omit)?,
        generator: input.generator,
        pending_sales: input.pending_sales,
        market: input.market,
        exports: input.exports,
        loans: input.loans,
        cities: input.cities,
    })
}

fn decode_legacy(mut wire: WireIn) -> Result<SaveData, EconomyError> {
    require(
        wire.ledger_keys.is_none() && wire.ledger_days.is_none() && wire.base.is_none(),
        "schema 2 economy archive with schema 3 fields",
    )?;
    let ledger = match std::mem::replace(&mut wire.state.ledger, LedgerIn::Rows(vec![])) {
        LedgerIn::Rows(rows) => {
            require(
                rows.iter().all(|r| r.summary.is_none()),
                "schema 2 economy archive with summary rows",
            )?;
            Ledger::from_parts(vec![], rows)
        }
        LedgerIn::Columns(_) => return Err(invalid("schema 2 ledger must list its rows")),
    };
    let commands = wire
        .commands
        .into_iter()
        .map(|c| match c {
            CommandIn::Command(c) => Ok(c),
            CommandIn::Posts(..) => Err(invalid("schema 2 archive with a run of posts")),
        })
        .collect::<Result<Chunked<_>, _>>()?;
    Ok(SaveData {
        schema_version: LEGACY_SCHEMA,
        seed: wire.seed,
        config: wire.config,
        definitions: wire.definitions,
        base: None,
        state: state(wire.state, ledger, false)?,
        commands,
    })
}

struct Dictionaries {
    keys: Vec<Key>,
    days: Vec<Vec<u64>>,
}

impl Dictionaries {
    fn new(keys: Vec<KeyIn>, days: Vec<Vec<u64>>) -> Result<Self, EconomyError> {
        let keys: Vec<Key> = keys.into_iter().map(|k| k.0).collect();
        for (_, description, region) in &keys {
            region.validate()?;
            require(!description.trim().is_empty(), "empty ledger description")?;
        }
        for pattern in &days {
            require(
                !pattern.is_empty()
                    && pattern.len().is_multiple_of(2)
                    && pattern
                        .chunks(2)
                        .all(|p| (p[0] as usize) < keys.len() && p[1] > 0 && p[1] <= MAX_MONEY),
                "invalid ledger day pattern",
            )?;
        }
        Ok(Self { keys, days })
    }

    fn key(&self, index: i64) -> Result<&Key, EconomyError> {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.keys.get(i))
            .ok_or_else(|| invalid("unknown ledger key"))
    }

    fn row(&self, key: &Key, day: u64, magnitude: u64, balance: u64) -> LedgerEntry {
        let (category, description, region) = key;
        LedgerEntry {
            day,
            category: *category,
            description: description.clone(),
            amount: if category.income() {
                magnitude as i64
            } else {
                -(magnitude as i64)
            },
            balance,
            region: *region,
            summary: None,
        }
    }

    /// `shared` leading summary rows come from `current` (snapshot only).
    fn ledger(&self, columns: &Columns, current: Option<&Ledger>) -> Result<Ledger, EconomyError> {
        let shared = usize::try_from(columns.shared).map_err(|_| invalid("ledger rows"))?;
        let mut summaries: Vec<LedgerEntry> = match current {
            Some(current) => {
                require(
                    shared <= current.summaries().len(),
                    "snapshot shares unknown ledger rows",
                )?;
                current.summaries().iter().take(shared).cloned().collect()
            }
            None => {
                require(shared == 0, "only a snapshot shares ledger rows")?;
                vec![]
            }
        };
        require(
            columns.summaries.len().is_multiple_of(SUMMARY_WIDTH),
            "invalid ledger summary columns",
        )?;
        let (mut day, mut balance) = summaries.last().map_or((0, 0), |r| (r.day, r.balance));
        for s in columns.summaries.chunks(SUMMARY_WIDTH) {
            let key = self.key(s[0])?;
            day = day
                .checked_add_signed(s[1])
                .filter(|d| *d > 0)
                .ok_or_else(|| invalid("invalid ledger summary day"))?;
            balance = balance
                .checked_add_signed(s[5])
                .filter(|b| *b <= MAX_MONEY)
                .ok_or_else(|| invalid("invalid ledger summary balance"))?;
            let (Ok(span), Ok(count), Ok(magnitude)) = (
                u64::try_from(s[2]),
                u64::try_from(s[3]),
                u64::try_from(s[4]),
            ) else {
                return Err(invalid("invalid ledger summary row"));
            };
            let first_day = day
                .checked_sub(span)
                .filter(|d| *d > 0)
                .ok_or_else(|| invalid("invalid ledger summary period"))?;
            require(magnitude > 0 && count > 0, "invalid ledger summary row")?;
            let mut row = self.row(key, day, magnitude, balance);
            row.summary = Some(LedgerSummary {
                first_day,
                last_day: day,
                count,
            });
            summaries.push(row);
        }
        // Detail rows cover at most DETAIL_DAYS days: check before expanding.
        require(
            columns.days.len().is_multiple_of(2) && columns.days.len() / 2 <= DETAIL_DAYS as usize,
            "invalid ledger detail columns",
        )?;
        require(
            !columns.days.is_empty() || columns.opening == 0,
            "ledger opening balance without rows",
        )?;
        let mut details = Vec::new();
        let mut balance = columns.opening;
        let mut day = 0_u64;
        for pair in columns.days.chunks(2) {
            day = day
                .checked_add(pair[0])
                .filter(|_| pair[0] > 0)
                .ok_or_else(|| invalid("invalid ledger detail day"))?;
            let pattern = usize::try_from(pair[1])
                .ok()
                .and_then(|i| self.days.get(i))
                .ok_or_else(|| invalid("unknown ledger day pattern"))?;
            for p in pattern.chunks(2) {
                let key = &self.keys[p[0] as usize];
                let mut row = self.row(key, day, p[1], 0);
                balance = balance
                    .checked_add_signed(row.amount)
                    .filter(|b| *b <= MAX_MONEY)
                    .ok_or_else(|| invalid("invalid ledger running balance"))?;
                row.balance = balance;
                details.push(row);
            }
        }
        Ok(Ledger::from_parts(summaries, details))
    }
}

fn decode_current(wire: WireIn) -> Result<SaveData, EconomyError> {
    let dict = Dictionaries::new(
        wire.ledger_keys.unwrap_or_default(),
        wire.ledger_days.unwrap_or_default(),
    )?;
    let mut input = wire.state;
    let columns = match std::mem::replace(&mut input.ledger, LedgerIn::Rows(vec![])) {
        LedgerIn::Columns(c) => c,
        LedgerIn::Rows(_) => return Err(invalid("schema 3 ledger must be columns")),
    };
    let current = state(input, dict.ledger(&columns, None)?, true)?;
    let base = match wire.base {
        Some(base) => Some(Arc::new(decode_base(base, &current, &dict)?)),
        None => None,
    };
    let mut commands = Chunked::default();
    for command in wire.commands {
        match command {
            CommandIn::Command(Command::Post { .. }) => {
                return Err(invalid("schema 3 ledger posts are row runs"));
            }
            CommandIn::Command(c) => commands.push(c),
            CommandIn::Posts(first, count) => {
                let (Ok(first), Ok(count)) = (usize::try_from(first), usize::try_from(count))
                else {
                    return Err(invalid("invalid run of ledger posts"));
                };
                require(
                    count > 0
                        && first >= current.ledger.summaries().len()
                        && first
                            .checked_add(count)
                            .is_some_and(|end| end <= current.ledger.len()),
                    "invalid run of ledger posts",
                )?;
                for index in first..first + count {
                    let row = current.ledger.get(index).expect("checked row");
                    commands.push(Command::Post {
                        category: row.category,
                        amount: row.amount.unsigned_abs(),
                        description: row.description.clone(),
                        income: row.amount > 0,
                        region: row.region,
                    });
                }
            }
        }
    }
    Ok(SaveData {
        schema_version: SCHEMA,
        seed: wire.seed,
        config: wire.config,
        definitions: wire.definitions,
        base,
        state: current,
        commands,
    })
}

/// A snapshot field: omitted is the default, `same` takes the current
/// value; a written value differs from both (the canonical form).
fn take<T: PartialEq + Clone + Default>(
    same: bool,
    written: Option<T>,
    current: &T,
) -> Result<T, EconomyError> {
    match (same, written) {
        (true, None) => {
            require(*current != T::default(), "snapshot shares a default field")?;
            Ok(current.clone())
        }
        (true, Some(_)) => Err(invalid("snapshot field both shared and written")),
        (false, Some(v)) => {
            require(
                v != *current && v != T::default(),
                "snapshot field must be shared or omitted",
            )?;
            Ok(v)
        }
        (false, None) => Ok(T::default()),
    }
}

fn decode_base(base: BaseIn, current: &State, dict: &Dictionaries) -> Result<State, EconomyError> {
    require(
        base.same.windows(2).all(|w| w[0] < w[1]),
        "snapshot fields must be listed once, in order",
    )?;
    let same = |f: Field| base.same.contains(&f);
    let generator = match (same(Field::Generator), base.generator) {
        (true, None) => current.generator.clone(),
        (false, Some(g)) if g != current.generator => g,
        _ => return Err(invalid("snapshot order generator")),
    };
    let orders = base
        .orders
        .into_iter()
        .map(|o| match o {
            OrderIn::Index(i) => usize::try_from(i)
                .ok()
                .and_then(|i| current.orders.get(i))
                .cloned()
                .ok_or_else(|| invalid("snapshot refers to an unknown order")),
            OrderIn::Order(order) => Ok(order.order),
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(State {
        day: base.day,
        funds: base.funds,
        gross_income: base.gross_income,
        gross_expenses: base.gross_expenses,
        ledger: dict.ledger(&base.ledger, Some(&current.ledger))?,
        orders,
        generator,
        pending_sales: take(
            same(Field::PendingSales),
            base.pending_sales,
            &current.pending_sales,
        )?,
        market: take(same(Field::Market), base.market.map(Some), &current.market)?,
        exports: take(
            same(Field::Exports),
            base.exports.map(Some),
            &current.exports,
        )?,
        loans: take(same(Field::Loans), base.loans, &current.loans)?,
        cities: take(same(Field::Cities), base.cities, &current.cities)?,
    })
}

// ------------------------------------------------------------- structure

/// Load checks of a schema 3 archive before its replay: the snapshot's day
/// and the structure of the snapshot and the state. The replay from the
/// snapshot then checks every value of the state and of the log; nothing can
/// re-check the snapshot's own history, which was verified when it was taken.
pub(crate) fn check_structure(data: &SaveData) -> Result<(), EconomyError> {
    check_state(data, &data.state)?;
    match &data.base {
        Some(base) => {
            require(
                snapshot_day(base.day)
                    && data.state.day >= base.day
                    && data.state.day - base.day < SNAPSHOT_INTERVAL_DAYS,
                "economy snapshot day",
            )?;
            check_state(data, base)
        }
        None => require(
            data.state.day <= SNAPSHOT_INTERVAL_DAYS,
            "economy archive without its snapshot",
        ),
    }
}

fn check_state(data: &SaveData, state: &State) -> Result<(), EconomyError> {
    let (income, expenses) = ledger::check(
        &state.ledger,
        state.day,
        data.config.days_per_month,
        data.config.starting_funds,
        state.funds,
    )?;
    require(
        income == state.gross_income && expenses == state.gross_expenses,
        "ledger rows differ from the lifetime totals",
    )?;
    require(
        state.generator.seed == data.seed && state.generator.last_processed_day == state.day,
        "order generator differs from the archive",
    )?;
    require(
        state
            .pending_sales
            .iter()
            .all(|s| s.amount > 0 && s.arrival_day > state.day),
        "invalid sale in transit",
    )?;
    let mut ids = std::collections::BTreeSet::new();
    require(
        state.orders.iter().all(|o| ids.insert(&o.definition.id)),
        "duplicate order",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(change: impl FnOnce(&mut chemifacta_challenge::ChallengeDefinition)) -> Order {
        let definition = OrderDefinition::bundled().unwrap().remove(0);
        let mut inspection = definition.inspection_definition().unwrap();
        change(&mut inspection);
        Order {
            definition,
            state: OrderState::Offered,
            accepted_day: None,
            deadline_day: None,
            session: ChallengeSession::new(inspection, 7).unwrap(),
        }
    }

    /// W4.1: only a definition identical to the regenerated one is left out;
    /// any other (an older text, a different number) is written and read
    /// back as it was.
    #[test]
    fn only_the_regenerated_definition_is_omitted() {
        let same = order(|_| {});
        let session = compact_session(&same).unwrap().unwrap();
        assert!(session.get("definition").is_none());
        for changed in [
            order(|d| d.provisional_note.push('。')),
            order(|d| d.conditions.minimum_mass_kg *= 2.0),
        ] {
            assert!(compact_session(&changed).unwrap().is_none());
            let text = serde_json::to_string(&CompactOrder(&changed)).unwrap();
            assert_eq!(text, serde_json::to_string(&changed).unwrap());
            let wire: OrderWire = serde_json::from_str(&text).unwrap();
            assert!(!wire.omitted && wire.order == changed);
        }
        let text = serde_json::to_string(&CompactOrder(&same)).unwrap();
        assert!(text.len() + 1_000 < serde_json::to_string(&same).unwrap().len());
        let wire: OrderWire = serde_json::from_str(&text).unwrap();
        assert!(wire.omitted && wire.order == same);
    }
}
