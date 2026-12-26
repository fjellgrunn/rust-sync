//! Latest-only peer evidence for disjoint partitions of `failed-tests/1`.
//!
//! Construct one [Provider] per host-authorized audience. Its callback must
//! recheck the current principal, tenant, allowed owners and grant epoch.
//! All inputs are bounded, parsed JSON. Neither owner names nor scope fields
//! from a client can establish authority. See the repository read-1 playbook.

use crate::{Error, MAX, Result, check};
use fjell_schema::identity;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Exact-cut profile. See the pinned specification in docs/read-1.md.
pub const PROFILE: &str = "fjell-adaptive-v1/read-1";
pub const VIEW: &str = "failed-tests/1";
const LIMIT: u64 = 4096;
const MAX_OWNERS: usize = 64;

// Normalize equivalent integer encodings, including signed zero, before
// checking scope, creating a cursor or comparing evidence across languages.
fn integer(value: &Value) -> Option<i64> {
    let n = value.as_f64()?;
    (n.fract() == 0.0 && n.abs() <= MAX as f64).then_some(n as i64)
}

fn natural(value: &Value) -> Result<u64> {
    integer(value)
        .and_then(|n| u64::try_from(n).ok())
        .ok_or(Error::State)
}

fn normalize_id(value: &mut Value) {
    if let Some(id) = integer(value) {
        *value = Value::from(id);
    }
}

fn canonical_scope(scope: &Value) -> Result<Value> {
    check(
        scope.as_object().is_some_and(|m| m.len() == 6)
            && ["audience", "schema", "policy"].iter().all(|key| {
                scope[key].as_str().is_some_and(|s| {
                    !s.is_empty() && !s.contains('\0') && s.chars().take(257).count() <= 256
                })
            })
            && scope["filters"] == json!({})
            && scope["order"] == json!(["shard", "id"])
            && scope["key"]["kt"] == "build"
            && identity(&scope["key"]).is_ok(),
        Error::Scope,
    )?;
    // The schema validator checks each kind's alphabet, reserved names and
    // length. The full parent path must also be free of repeated kinds.
    let mut normalized = scope.clone();
    let key = &mut normalized["key"];
    normalize_id(&mut key["pk"]);
    if let Some(parents) = key.get_mut("loc").and_then(Value::as_array_mut) {
        let mut kinds = BTreeSet::from([String::from("build")]);
        for parent in parents {
            let kind = parent["kt"].as_str().ok_or(Error::Scope)?;
            check(kinds.insert(kind.to_owned()), Error::Scope)?;
            normalize_id(&mut parent["lk"]);
        }
    }
    Ok(normalized)
}

fn valid_owner(owner: &str) -> bool {
    (1..=64).contains(&owner.len())
        && owner.as_bytes()[0].is_ascii_alphanumeric()
        && owner
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
}

fn revision(value: &Value) -> Result<u64> {
    let n = natural(value)?;
    check(n > 0, Error::State)?;
    Ok(n)
}

#[derive(Clone, PartialEq, Eq)]
struct Claim {
    failed: u64,
    total: u64,
    ids: Option<Vec<u64>>,
}

#[derive(Clone, PartialEq, Eq)]
struct Head {
    rev: u64,
    // Absence of a claim at a known revision means a dispute. Forward it
    // without revealing either set of contested identities to the reader.
    claim: Option<Claim>,
}

impl Head {
    fn parse(row: &Value, issuer: &str, build: &Value) -> Result<Self> {
        check(row["shard"] == issuer, Error::Scope)?;
        let full = row.get("view").is_some() || row.get("build").is_some();
        if full {
            let same_build = row["build"] == *build
                || integer(&row["build"]).is_some_and(|id| build.as_i64() == Some(id));
            check(row["view"] == VIEW && same_build, Error::Scope)?;
        }
        let size = 4 + 2 * usize::from(full) + usize::from(row.get("ids").is_some());
        check(
            row.as_object().is_some_and(|m| m.len() == size),
            Error::State,
        )?;
        let rev = revision(&row["rev"])?;
        let failed = natural(&row["failed"])?;
        let total = natural(&row["total"])?;
        check(failed <= total && total <= LIMIT, Error::State)?;
        let ids = if let Some(value) = row.get("ids") {
            let list = value.as_array().ok_or(Error::State)?;
            check(list.len() == failed as usize, Error::State)?;
            let mut ids = Vec::with_capacity(list.len());
            for id in list {
                let n = natural(id)?;
                check(
                    n < total && ids.last().is_none_or(|prev| *prev < n),
                    Error::State,
                )?;
                ids.push(n);
            }
            Some(ids)
        } else {
            None
        };
        Ok(Self {
            rev,
            claim: Some(Claim { failed, total, ids }),
        })
    }

    fn join(&mut self, other: &Head) {
        match self.rev.cmp(&other.rev) {
            std::cmp::Ordering::Less => *self = other.clone(),
            std::cmp::Ordering::Greater => {}
            std::cmp::Ordering::Equal => match (&mut self.claim, &other.claim) {
                (Some(a), Some(b)) if a.failed == b.failed && a.total == b.total => {
                    if a.ids.is_none() {
                        a.ids.clone_from(&b.ids);
                    } else if b.ids.is_some() && a.ids != b.ids {
                        self.claim = None;
                    }
                }
                _ => self.claim = None,
            },
        }
    }
}

/// Opaque, process-local continuation. Discard it on revocation or restart.
pub struct Cursor {
    generation: Arc<()>,
    binding: Value,
    offset: usize,
}

/// Whole-cut counts and gaps, plus one page of identities when requested.
/// Keep `binding` with `answer`. Never add counts from successive pages.
pub struct Page {
    pub binding: Value,
    pub answer: Value,
    pub next: Option<Cursor>,
}

/// In-memory, latest-only evidence. The host supplies a live permission check.
/// No caller-visible history, background refresh or automatic writes.
pub struct Provider<'a> {
    authorize: Box<dyn Fn() -> bool + Send + Sync + 'a>,
    scope: Value,
    owners: BTreeSet<String>,
    heads: BTreeMap<String, Head>,
    generation: Arc<()>,
    page_size: usize,
}

impl<'a> Provider<'a> {
    /// `owners` must be disjoint and already filtered to the principal's grant.
    /// Rotate `scope.audience` whenever the grant or visibility changes.
    pub fn new(
        scope: &Value,
        owners: &[&str],
        page_size: usize,
        authorize: impl Fn() -> bool + Send + Sync + 'a,
    ) -> Result<Self> {
        check(
            (1..=LIMIT as usize).contains(&page_size)
                && (1..=MAX_OWNERS).contains(&owners.len())
                && owners.iter().all(|o| valid_owner(o)),
            Error::Scope,
        )?;
        let names: BTreeSet<_> = owners.iter().map(|s| s.to_string()).collect();
        check(names.len() == owners.len(), Error::Scope)?;
        Ok(Self {
            authorize: Box::new(authorize),
            scope: canonical_scope(scope)?,
            owners: names,
            heads: BTreeMap::new(),
            generation: Arc::new(()),
            page_size,
        })
    }

    fn update(&mut self, owner: &str, head: Head) {
        if self.heads.get(owner) != Some(&head) {
            self.heads.insert(owner.to_owned(), head);
            self.generation = Arc::new(());
        }
    }

    /// Stage an atomic batch of up to 256 snapshots. The host binds the
    /// authenticated issuer and stream to this scope before calling. Full
    /// messages may include both `view` and `build` in addition to the row.
    pub fn accept(&mut self, issuer: &str, batch: &[Value]) -> Result<()> {
        check(
            (self.authorize)() && self.owners.contains(issuer),
            Error::Scope,
        )?;
        check(batch.len() <= 256, Error::Capacity)?;
        let mut next = self.heads.get(issuer).cloned();
        for row in batch {
            let incoming = Head::parse(row, issuer, &self.scope["key"]["pk"])?;
            if let Some(head) = &mut next {
                head.join(&incoming);
            } else {
                next = Some(incoming);
            }
        }
        if let Some(head) = next {
            self.update(issuer, head);
        }
        Ok(())
    }

    /// Combine two trusted in-process replicas of the same grant. A dispute
    /// survives intermediate replicas until a newer owner snapshot arrives.
    pub fn merge(&mut self, other: &Provider<'_>) -> Result<()> {
        check(
            (self.authorize)()
                && (other.authorize)()
                && self.scope == other.scope
                && self.owners == other.owners,
            Error::Scope,
        )?;
        for (owner, incoming) in &other.heads {
            let next = if let Some(current) = self.heads.get(owner) {
                let mut head = current.clone();
                head.join(incoming);
                head
            } else {
                incoming.clone()
            };
            self.update(owner, next);
        }
        Ok(())
    }

    /// Resolve an exact owner cut (`detail` is `"count"` or `"ids"`).
    /// Check authorization and all bindings before consulting observations.
    pub fn read(
        &self,
        view: &str,
        scope: &Value,
        required: &Value,
        detail: &str,
        cursor: Option<&Cursor>,
    ) -> Result<Page> {
        check(
            (self.authorize)()
                && view == VIEW
                && canonical_scope(scope)? == self.scope
                && required.as_object().is_some_and(|m| {
                    m.len() == self.owners.len() && m.keys().all(|k| self.owners.contains(k))
                }),
            Error::Scope,
        )?;
        check(matches!(detail, "ids" | "count"), Error::State)?;
        let mut cuts = BTreeMap::new();
        for owner in &self.owners {
            cuts.insert(owner, revision(&required[owner])?);
        }
        let binding = json!({"profile": PROFILE, "view": view, "scope": self.scope,
                             "required": cuts, "detail": detail});
        let mut skip = 0;
        if let Some(c) = cursor {
            check(
                Arc::ptr_eq(&c.generation, &self.generation) && c.binding == binding,
                Error::Scope,
            )?;
            skip = c.offset;
        }
        let mut gaps = Vec::new();
        let mut ids = Vec::new();
        let mut seen = 0;
        let (mut observed, mut total) = (0, 0);
        let mut complete = true;
        // The 64-owner and 4096-test bounds keep every sum <= 262144.
        for (owner, requested) in cuts {
            let gap = match self.heads.get(owner) {
                None => "missing",
                Some(head) if head.rev > requested => "unavailable-history",
                Some(Head { claim: None, .. }) => "disputed",
                Some(Head {
                    rev,
                    claim: Some(claim),
                }) => {
                    observed += claim.failed;
                    if *rev < requested {
                        "outdated"
                    } else {
                        total += claim.total;
                        if detail == "count" {
                            continue;
                        }
                        if let Some(list) = &claim.ids {
                            // Skip whole partitions without walking prior pages.
                            let first = skip.saturating_sub(seen).min(list.len());
                            let take = self.page_size - ids.len();
                            ids.extend(
                                list[first..].iter().take(take).map(|id| json!([owner, id])),
                            );
                            seen += list.len();
                            continue;
                        }
                        "insufficient-detail"
                    }
                }
            };
            gaps.push(json!([owner, gap]));
            complete &= gap == "insufficient-detail";
        }
        let mut answer = json!({
            "observedCount": observed, "confirmedCount": complete.then_some(observed),
            "confirmedTotal": complete.then_some(total), "gaps": gaps
        });
        let offset = skip + ids.len();
        let next = (offset < seen).then(|| Cursor {
            offset,
            generation: self.generation.clone(),
            binding: binding.clone(),
        });
        if detail == "ids" {
            answer["ids"] = Value::Array(ids);
        }
        Ok(Page {
            binding,
            answer,
            next,
        })
    }
}
