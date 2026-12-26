//! Pure disconnected-edit reconciliation and authorized owner cuts. The host persists state.
pub mod read1;
use fjell_schema::{Domain, Invalid, identity, item, key, patch, project};
use serde_json::{Value as V, json};
use std::collections::{BTreeSet, HashMap, HashSet};
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    State,
    Scope,
    Edit,
    Reused,
    Capacity,
    Clock,
    Deleted,
    Schema(Invalid),
}
impl From<Invalid> for Error {
    fn from(e: Invalid) -> Self {
        Self::Schema(e)
    }
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Self::Schema(e) = self {
            f.write_str(e.code)
        } else {
            f.write_str(&format!("{self:?}").to_uppercase())
        }
    }
}
impl std::error::Error for Error {}
pub type Result<T> = std::result::Result<T, Error>;
fn check(ok: bool, e: Error) -> Result<()> {
    if ok { Ok(()) } else { Err(e) }
}
fn token(x: &V) -> bool {
    x.as_str().is_some_and(|s| {
        (1..=128).contains(&s.len())
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_.:/-".contains(&c))
    })
}
const MAX: u64 = 9_007_199_254_740_991;
fn number(x: &V) -> Option<u64> {
    let n = x.as_f64()?;
    (n.fract() == 0.0 && (1.0..=MAX as f64).contains(&n)).then_some(n as u64)
}
fn shape(x: &V, extra: &[&str]) -> bool {
    let base = ["format", "scope", "domain", "version", "revision"];
    x.as_object().is_some_and(|obj| {
        obj.len() == base.len() + extra.len()
            && base.iter().chain(extra).all(|k| obj.contains_key(*k))
    })
}
fn names(x: &V) -> Result<Vec<&str>> {
    let mut seen = HashSet::new();
    x.as_array()
        .ok_or(Error::Scope)?
        .iter()
        .map(|v| v.as_str().filter(|s| seen.insert(*s)).ok_or(Error::Scope))
        .collect()
}
fn equal(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Number(l), V::Number(r)) => l.as_f64() == r.as_f64(),
        (V::Array(l), V::Array(r)) => {
            l.len() == r.len() && l.iter().zip(r).all(|(a, b)| equal(a, b))
        }
        (V::Object(l), V::Object(r)) => {
            l.len() == r.len() && l.iter().all(|(k, v)| r.get(k).is_some_and(|x| equal(v, x)))
        }
        _ => a == b,
    }
}
/// Initialize once. Existing revision histories must never be reset on retry.
pub fn start(d: &Domain, scope: &str, raw: &V) -> Result<V> {
    check(token(&json!(scope)), Error::Scope)?;
    let record = item(d, raw)?;
    let kind = d.kind(record["key"]["kt"].as_str().ok_or(Error::State)?)?;
    let mut changed = json!({});
    for k in kind["fields"].as_object().ok_or(Error::State)?.keys() {
        changed[k] = json!(1);
    }
    Ok(
        json!({"format":"fjell.authority/1","scope":scope,"domain":d.as_value()["name"],"version":d.as_value()["version"],"revision":1,"record":record,"changed":changed,"receipts":[]}),
    )
}
/// Validate persisted edits and outcomes in order. A retried edit must have one reply.
fn journal(d: &Domain, s: &V, views: &V) -> Result<()> {
    let mut seen = HashSet::new();
    let mut rev = 1u64;
    let mut confirmed: HashMap<&str, &V> = HashMap::new();
    let mut witnessed = HashSet::new();
    for r in s["receipts"].as_array().ok_or(Error::State)? {
        let (e, o) = (&r["edit"], &r["outcome"]);
        check(
            r.as_object().is_some_and(|m| m.len() == 3)
                && token(&r["actor"])
                && shape(e, &["id", "key", "view", "changes"])
                && e["format"] == "fjell.edit/1"
                && token(&e["id"])
                && e["domain"] == s["domain"]
                && e["scope"] == s["scope"]
                && equal(&e["version"], &s["version"])
                && equal(&e["key"], &s["record"]["key"])
                && seen.insert((r["actor"].as_str(), e["id"].as_str())),
            Error::State,
        )?;
        let base = number(&e["revision"]).ok_or(Error::State)?;
        let view = e["view"].as_str().ok_or(Error::State)?;
        let allowed = names(&views[view]).map_err(|_| Error::State)?;
        patch(d, &s["record"], &e["changes"], &allowed).map_err(|_| Error::State)?;
        let conflicts = names(&o["conflicts"]).map_err(|_| Error::State)?;
        let invalidated = names(&o["invalidated"]).map_err(|_| Error::State)?;
        check(
            base <= rev
                && o.as_object().is_some_and(|m| m.len() == 4)
                && conflicts.iter().all(|k| e["changes"].get(*k).is_some())
                && invalidated.iter().all(|k| views.get(*k).is_some()),
            Error::State,
        )?;
        match o["status"].as_str() {
            Some("applied") if conflicts.is_empty() && invalidated.contains(&view) => rev += 1,
            Some("unchanged") if invalidated.is_empty() && conflicts.is_empty() => {}
            Some("conflict") if invalidated.is_empty() && !conflicts.is_empty() && base < rev => {}
            _ => return Err(Error::State),
        }
        if o["status"] != "conflict" {
            for (field, value) in e["changes"].as_object().ok_or(Error::State)? {
                let marker = number(&s["changed"][field]).ok_or(Error::State)?;
                if let Some(previous) = confirmed.insert(field, value)
                    && !equal(previous, value)
                {
                    check(o["status"] == "applied" && marker >= rev, Error::State)?;
                }
                if o["status"] == "applied" && marker == rev {
                    witnessed.insert(field.as_str());
                }
            }
        }
        check(number(&o["revision"]) == Some(rev), Error::State)?;
    }
    let markers = s["changed"].as_object().ok_or(Error::State)?;
    check(
        rev == 1 || markers.values().any(|v| number(v) == Some(rev)),
        Error::State,
    )?;
    check(
        markers
            .iter()
            .all(|(k, v)| number(v) == Some(1) || witnessed.contains(k.as_str())),
        Error::State,
    )?;
    check(
        confirmed.iter().all(|(f, v)| equal(&s["record"][*f], v)),
        Error::State,
    )?;
    check(number(&s["revision"]) == Some(rev), Error::State)
}

fn authorize<'a>(d: &'a Domain, s: &V, g: &V) -> Result<&'a V> {
    let revision = number(&s["revision"]).ok_or(Error::State)?;
    check(
        shape(s, &["record", "changed", "receipts"])
            && s["format"] == "fjell.authority/1"
            && s["domain"] == d.as_value()["name"]
            && equal(&s["version"], &d.as_value()["version"])
            && s["receipts"].as_array().is_some_and(|r| r.len() <= 4096),
        Error::State,
    )?;
    let r = item(d, &s["record"])?;
    let kind = d.kind(r["key"]["kt"].as_str().ok_or(Error::State)?)?;
    let fields = kind["fields"].as_object().ok_or(Error::State)?;
    check(
        s["changed"].as_object().is_some_and(|v| {
            v.len() == fields.len()
                && v.iter().all(|(k, x)| {
                    fields.contains_key(k) && number(x).is_some_and(|n| n <= revision)
                })
        }),
        Error::State,
    )?;
    let view = g["view"].as_str().ok_or(Error::Scope)?;
    let allowed = names(&kind["views"][view])?;
    check(
        token(&g["scope"])
            && token(&g["actor"])
            && g["scope"] == s["scope"]
            && identity(&key(d, &g["key"])?)? == identity(&r["key"])?
            && names(&g["writable"])?.iter().all(|f| allowed.contains(f))
            && g.get("mode")
                .is_none_or(|m| m == "strict" || m == "disjoint"),
        Error::Scope,
    )?;
    if let Some(groups) = g.get("guards") {
        for group in groups.as_array().ok_or(Error::Scope)? {
            check(
                names(group)?.iter().all(|k| fields.contains_key(*k)),
                Error::Scope,
            )?;
        }
    }
    check(r["events"]["deleted"]["at"].is_null(), Error::Deleted)?;
    Ok(kind)
}
/// Produce a revisioned projection. The device does not receive the server's record.
pub fn checkout(d: &Domain, s: &V, g: &V) -> Result<V> {
    let kind = authorize(d, s, g)?;
    journal(d, s, &kind["views"])?;
    let view = project(d, &s["record"], g["view"].as_str().ok_or(Error::Scope)?)?;
    Ok(
        json!({"format":"fjell.checkout/1","domain":s["domain"],"scope":s["scope"],"version":s["version"],"revision":s["revision"],"view":view}),
    )
}
pub fn edit(copy: &V, op: &str, changes: &V) -> Result<V> {
    let view = &copy["view"];
    check(
        shape(copy, &["view"])
            && copy["format"] == "fjell.checkout/1"
            && view["format"] == "fjell.view/1"
            && view.get("key").is_some()
            && view.get("view").is_some()
            && number(&copy["revision"]).is_some()
            && token(&json!(op))
            && view["fields"].is_object()
            && changes.as_object().is_some_and(|o| {
                !o.is_empty() && o.keys().all(|f| view["fields"].get(f).is_some())
            }),
        Error::Edit,
    )?;
    Ok(
        json!({"format":"fjell.edit/1","scope":copy["scope"],"domain":copy["domain"],"version":copy["version"],"revision":copy["revision"],"id":op,"key":view["key"],"view":view["view"],"changes":changes}),
    )
}
/// Reauthorize retries. Check expected revision and persist both record and receipt together.
pub fn reconcile(d: &Domain, s: &V, request: &V, g: &V, at: &str) -> Result<V> {
    let kind = authorize(d, s, g)?;
    let revision = number(&s["revision"]).ok_or(Error::State)?;
    let base = number(&request["revision"]).ok_or(Error::Edit)?;
    let changes = request["changes"].as_object().ok_or(Error::Edit)?;
    check(
        shape(request, &["id", "key", "view", "changes"])
            && request["format"] == "fjell.edit/1"
            && token(&request["id"])
            && base <= revision,
        Error::Edit,
    )?;
    check(
        request["scope"] == s["scope"]
            && request["domain"] == d.as_value()["name"]
            && equal(&request["version"], &d.as_value()["version"])
            && request["view"] == g["view"]
            && identity(&key(d, &request["key"])?)? == identity(&s["record"]["key"])?,
        Error::Scope,
    )?;
    let writable = names(&g["writable"])?;
    check(
        !changes.is_empty() && changes.keys().all(|f| writable.contains(&f.as_str())),
        Error::Scope,
    )?;
    let mut candidate = patch(d, &s["record"], &request["changes"], &writable)?;
    let receipts = s["receipts"].as_array().ok_or(Error::State)?;
    check(
        receipts.len() < 4096
            || receipts
                .iter()
                .any(|r| r["actor"] == g["actor"] && r["edit"]["id"] == request["id"]),
        Error::Capacity,
    )?;
    journal(d, s, &kind["views"])?;
    for r in receipts {
        if r["actor"] == g["actor"] && r["edit"]["id"] == request["id"] {
            check(equal(&r["edit"], request), Error::Reused)?;
            return Ok(json!({"next":s,"outcome":r["outcome"],"replayed":true}));
        }
    }
    let mut conflicts = BTreeSet::new();
    let mut changed = BTreeSet::new();
    for f in changes.keys() {
        let mut guard = vec![f.as_str()];
        if let Some(groups) = g["guards"].as_array() {
            for group in groups {
                let labels = names(group)?;
                if labels.contains(&f.as_str()) {
                    guard.extend(labels);
                }
            }
        }
        let stale = if g["mode"] == "disjoint" {
            guard
                .iter()
                .any(|k| number(&s["changed"][*k]).is_some_and(|x| x > base))
        } else {
            revision != base
        };
        if stale {
            conflicts.insert(f);
        }
        if !equal(&candidate[f], &s["record"][f]) {
            changed.insert(f);
        }
    }
    let mut next = s.clone();
    let status = if !conflicts.is_empty() {
        "conflict"
    } else if changed.is_empty() {
        "unchanged"
    } else {
        "applied"
    };
    let mut invalidated = BTreeSet::new();
    if status == "applied" {
        check(revision < MAX, Error::Capacity)?;
        check(
            at >= s["record"]["events"]["updated"]["at"]
                .as_str()
                .ok_or(Error::Clock)?,
            Error::Clock,
        )?;
        candidate["events"]["updated"]["at"] = json!(at);
        next["record"] = item(d, &candidate)?;
        next["revision"] = json!(revision + 1);
        for f in &changed {
            next["changed"][*f] = json!(revision + 1);
        }
        for (view, cols) in kind["views"].as_object().ok_or(Error::State)? {
            if names(cols)?
                .iter()
                .any(|c| changed.iter().any(|x| x.as_str() == *c))
            {
                invalidated.insert(view);
            }
        }
    }
    let outcome = json!({"status":status,"revision":next["revision"],"conflicts":conflicts,"invalidated":invalidated});
    next["receipts"]
        .as_array_mut()
        .ok_or(Error::State)?
        .push(json!({"actor":g["actor"],"edit":request,"outcome":outcome}));
    Ok(json!({"next":next,"outcome":outcome,"replayed":false}))
}
