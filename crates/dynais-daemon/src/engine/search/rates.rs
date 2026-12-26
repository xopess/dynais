//! Dated ECB reference rates. Never send the amount, currencies or query.
use super::*;
use dynais_core::security::{fetch, Purpose};
const URL: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";
static CACHE: Mutex<Option<Table>> = Mutex::new(None);
static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
struct Table {
    date: String,
    values: BTreeMap<String, f64>,
    at: Instant,
}
fn currency(code: &str) -> bool {
    code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase())
}
impl Table {
    fn parse(xml: &str) -> Option<Table> {
        let mut date = None;
        let mut values = BTreeMap::from([("EUR".to_owned(), 1.)]);
        for tag in xml.split("<Cube").skip(1) {
            let tag = tag.split_once('>')?.0;
            let attr = |name: &str| {
                let value = tag.split_once(&format!("{name}="))?.1;
                let quote = value.chars().next().filter(|c| matches!(c, '\'' | '"'))?;
                Some(value[1..].split_once(quote)?.0)
            };
            if let Some(day) = attr("time") {
                dynais_core::calendar::parse_date(day)?;
                if date.replace(day.to_owned()).is_some() {
                    return None;
                }
            }
            if let Some(code) = attr("currency") {
                let rate = attr("rate")?.parse::<f64>().ok()?;
                if !currency(code)
                    || !(0.000001..=10000000.).contains(&rate)
                    || values.insert(code.into(), rate).is_some()
                {
                    return None;
                }
            }
        }
        (values.len() >= 2).then_some(Table {
            date: date?,
            values,
            at: Instant::now(),
        })
    }
}
pub(super) struct Query {
    amount: f64,
    from: String,
    to: String,
}
impl Query {
    pub(super) fn parse(s: &str) -> Option<Self> {
        if s.len() > 96 {
            return None;
        }
        let s = s.to_ascii_uppercase().replace(['→', '>'], " TO ");
        let words: Vec<_> = s.split_whitespace().collect();
        let (number, from, to) = match words.as_slice() {
            [n, a, "TO", b] | [n, a, b] => (*n, *a, *b),
            _ => return None,
        };
        let amount = number.replace(',', ".").parse::<f64>().ok()?;
        if !amount.is_finite()
            || amount.abs() > 1e15
            || !currency(from)
            || !currency(to)
            || from == to
        {
            return None;
        }
        Some(Self {
            amount,
            from: from.into(),
            to: to.into(),
        })
    }
    fn value(&self, table: &Table) -> Option<Value> {
        let rate = self.amount * table.values.get(&self.to)? / table.values.get(&self.from)?;
        Some(copy_result(
            &format!("{} {}", format_math_value(rate), self.to),
            &format!("ECB · {}", table.date),
        ))
    }
    fn cached(&self) -> Option<Value> {
        let table = CACHE.state_guard();
        self.value(
            table
                .as_ref()
                .filter(|t| t.at.elapsed() < Duration::from_secs(3600))?,
        )
    }
    pub(super) fn preview(&self, st: &DynaisState) -> Value {
        self.cached().unwrap_or_else(||json!({"name":format!("{} {} → {}",self.amount,self.from,self.to),
          "sub":format!("{} · ECB",st.tr["rates"]),"sysIcon":"search","iconUrl":"","cmd":"__exchange__","actions":[]}))
    }
}
impl DynaisEngine {
    pub(super) fn request_rate(self: &Arc<Self>) {
        use std::sync::atomic::Ordering;
        let mut st = self.state.state_guard();
        if !st.cfg.exchange_rates
            || st.external_search
            || !st.search_results.iter().any(|r| r["cmd"] == "__exchange__")
        {
            return;
        }
        let Some(query) = Query::parse(&st.search_query) else {
            return;
        };
        if BUSY.swap(true, Ordering::AcqRel) {
            return;
        }
        let generation = st.search_generation;
        st.search_results[0]["name"] = json!("ECB …");
        drop(st);
        self.emit_groups(SIG_SEARCH, 0);
        let eng = self.clone();
        thread::spawn(move || {
            let expired = CACHE
                .state_guard()
                .as_ref()
                .is_none_or(|t| t.at.elapsed() >= Duration::from_secs(3600));
            if expired {
                if let Some(table) =
                    fetch(URL, Purpose::ExchangeRates, Duration::from_secs(5), 65536)
                        .ok()
                        .and_then(|raw| Table::parse(std::str::from_utf8(&raw).ok()?))
                {
                    *CACHE.state_guard() = Some(table);
                }
            }
            BUSY.store(false, Ordering::Release);
            let mut st = eng.state.state_guard();
            if generation != st.search_generation
                || !st.cfg.exchange_rates
                || st.external_search
                || !st
                    .search_results
                    .iter()
                    .any(|row| row["cmd"] == "__exchange__")
            {
                return;
            }
            if let Some(result) = query.cached() {
                st.search_results = vec![result];
            } else {
                st.search_results[0]["name"] =
                    json!(format!("ECB · {}", st.tr["live_unavailable"]));
            }
            drop(st);
            eng.emit_groups(SIG_SEARCH, 0);
        });
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn offline_ecb_fixture_and_invalid_inputs() {
        let sample = r#"<Cube><Cube time='2026-02-01'><Cube currency='USD' rate='2'/><Cube currency="TRY" rate="40"/></Cube></Cube>"#;
        let table = Table::parse(sample).unwrap();
        for input in ["2,5 usd to try", "2.5 USD → TRY", "2.5 USD TRY"] {
            assert_eq!(
                Query::parse(input).unwrap().value(&table).unwrap()["cmd"],
                "__copy__:50 TRY"
            );
        }
        assert!(Query::parse("1 USD XYZ").unwrap().value(&table).is_none());
        assert!(Query::parse("NaN USD EUR").is_none());
        assert!(Table::parse(&sample.replace("40", "0")).is_none());
    }
}
