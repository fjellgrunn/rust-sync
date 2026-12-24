use fjell_schema::domain;
use fjell_sync::{Error, checkout, edit, reconcile, start};
use serde_json::{Value as V, json};
use std::collections::HashMap;
fn read(name: &str) -> V {
    serde_json::from_str(&std::fs::read_to_string(format!("fixtures/{name}.json")).unwrap())
        .unwrap()
}
const AT: &str = "2026-07-01T00:00:00.000Z";
#[test]
fn offline_steps() {
    let d = domain(&read("cup")).unwrap();
    let f = read("offline");
    let mut g = f["grant"].clone();
    let mut state = start(&d, g["scope"].as_str().unwrap(), &f["record"]).unwrap();
    let mut seen = HashMap::new();
    for op in f["steps"].as_array().unwrap() {
        seen.insert(
            state["revision"].as_i64().unwrap(),
            checkout(&d, &state, &g).unwrap(),
        );
        let copy = &seen[&op["base"].as_i64().unwrap()];
        let req = edit(copy, op["id"].as_str().unwrap(), &op["changes"]).unwrap();
        g["mode"] = op.get("mode").cloned().unwrap_or_else(|| json!("strict"));
        let r = reconcile(&d, &state, &req, &g, AT).unwrap();
        assert_eq!(r["replayed"], op["replay"] == true);
        assert_eq!(r["outcome"]["status"], op["status"]);
        assert_eq!(r["outcome"]["revision"], op["revision"]);
        if op["status"] == "applied" {
            assert_eq!(r["outcome"]["invalidated"], json!(["roster"]));
        }
        if op["status"] == "conflict" {
            assert!(!r["outcome"]["conflicts"].as_array().unwrap().is_empty());
        }
        state = serde_json::from_str(&r["next"].to_string()).unwrap();
    }
    assert_eq!(state["record"]["shirt"], 7);
    assert_eq!(state["record"]["position"], "Wing");
    assert_eq!(state["receipts"].as_array().unwrap().len(), 6);
    assert_eq!(state["record"]["refs"], f["record"]["refs"]);
    assert_eq!(state["record"]["events"]["updated"]["at"], AT);
}
#[test]
fn replay_and_rejection() {
    let d = domain(&read("cup")).unwrap();
    let f = read("offline");
    let g = &f["grant"];
    let s = start(&d, g["scope"].as_str().unwrap(), &f["record"]).unwrap();
    let copy = checkout(&d, &s, g).unwrap();
    let req = edit(&copy, "op", &json!({"shirt":11})).unwrap();
    assert_eq!(edit(&copy, "bad", &json!({"end":null})), Err(Error::Edit));
    let a = reconcile(&d, &s, &req, g, AT).unwrap();
    let later = edit(
        &checkout(&d, &a["next"], g).unwrap(),
        "next",
        &json!({"shirt":22}),
    )
    .unwrap();
    let b = reconcile(&d, &a["next"], &later, g, AT).unwrap();
    let replay = reconcile(&d, &b["next"], &req, g, AT).unwrap();
    assert_eq!(replay["outcome"], a["outcome"]);
    assert_eq!(replay["next"], b["next"]);
    let mut revoked = g.clone();
    revoked["writable"] = json!([]);
    assert_eq!(
        reconcile(&d, &b["next"], &req, &revoked, AT),
        Err(Error::Scope)
    );
    let mut reused = req.clone();
    reused["changes"]["shirt"] = json!(12);
    assert_eq!(
        reconcile(&d, &a["next"], &reused, g, AT),
        Err(Error::Reused)
    );
    for (k, v) in [
        ("actor", json!("a")),
        ("changes", json!({"shirt":100})),
        ("key", json!({})),
        ("scope", json!("wrong")),
        ("revision", json!(3)),
        ("view", json!("else")),
    ] {
        let mut bad = req.clone();
        bad[k] = v;
        assert!(reconcile(&d, &s, &bad, g, AT).is_err());
    }
    assert_eq!(
        reconcile(&d, &s, &req, g, "2025-01-01T00:00:00.000Z"),
        Err(Error::Clock)
    );
    let mut deleted = s.clone();
    deleted["record"]["events"]["deleted"]["at"] = json!(AT);
    assert_eq!(checkout(&d, &deleted, g), Err(Error::Deleted));
}
#[test]
fn coupled_fields() {
    let d = domain(&read("ledger")).unwrap();
    let row = &read("ledger-items")[2];
    let g = json!({"scope":"ledger/A","actor":"owner","key":row["key"],"view":"summary","writable":["amountMinor","currency"],"mode":"disjoint","guards":[["amountMinor","currency"]]});
    let s = start(&d, "ledger/A", row).unwrap();
    let copy = checkout(&d, &s, &g).unwrap();
    let at = "2026-12-01T12:00:00.000Z";
    let a = reconcile(
        &d,
        &s,
        &edit(&copy, "fix", &json!({"currency":"EUR"})).unwrap(),
        &g,
        at,
    )
    .unwrap();
    let b = reconcile(
        &d,
        &a["next"],
        &edit(&copy, "other", &json!({"amountMinor":0})).unwrap(),
        &g,
        at,
    )
    .unwrap();
    assert_eq!(b["outcome"]["conflicts"], json!(["amountMinor"]));
    assert_eq!(b["next"]["record"]["category"], "books");
}

#[test]
fn validate_saved_receipts_and_distinct_actors() {
    let d = domain(&read("cup")).unwrap();
    let f = read("offline");
    let g = &f["grant"];
    let s = start(&d, g["scope"].as_str().unwrap(), &f["record"]).unwrap();
    let req = edit(&checkout(&d, &s, g).unwrap(), "try-1", &json!({"shirt":11})).unwrap();
    let first = reconcile(&d, &s, &req, g, AT).unwrap();
    let accepted = &first["next"];
    for i in 0..11 {
        let mut damaged = accepted.clone();
        match i {
            0 => damaged["receipts"] = json!([]),
            1 => damaged["receipts"] = json!([accepted["receipts"][0], accepted["receipts"][0]]),
            2 => damaged["receipts"][0]["outcome"]["revision"] = json!(10),
            3 => damaged["receipts"][0]["outcome"]["unrelated"] = json!("extra data"),
            4 => damaged["receipts"][0]["edit"]["key"]["pk"] = json!(1),
            5 => damaged["receipts"][0]["outcome"]["conflicts"] = json!(["shirt"]),
            6 => damaged["receipts"][0]["outcome"]["invalidated"] = json!(["unknown"]),
            7 => damaged["receipts"][0]["edit"]["changes"] = json!({"shirt":100}),
            8 => damaged["receipts"][0]["edit"]["changes"] = json!({"shirt":12}),
            9 => damaged["changed"]["shirt"] = json!(1),
            _ => damaged["receipts"][0] = V::Null,
        }
        assert!(
            matches!(reconcile(&d, &damaged, &req, g, AT), Err(Error::State)),
            "case {i}"
        );
        assert!(matches!(checkout(&d, &damaged, g), Err(Error::State)));
    }
    let mut other = g.clone();
    other["actor"] = json!("coach-2");
    let second = reconcile(&d, accepted, &req, &other, AT).unwrap();
    assert_eq!(second["replayed"], false);
    assert_eq!(second["outcome"]["status"], "conflict");
    assert_eq!(
        reconcile(&d, &second["next"], &req, g, AT).unwrap()["outcome"]["status"],
        "applied"
    );
    assert_eq!(
        reconcile(&d, &second["next"], &req, &other, AT).unwrap()["outcome"]["status"],
        "conflict"
    );
}

#[test]
fn full_valid_journal_accepts_duplicate_only() {
    let d = domain(&read("cup")).unwrap();
    let f = read("offline");
    let g = &f["grant"];
    let mut s = start(&d, g["scope"].as_str().unwrap(), &f["record"]).unwrap();
    let mut seed = edit(
        &checkout(&d, &s, g).unwrap(),
        "seed",
        &json!({"shirt":f["record"]["shirt"]}),
    )
    .unwrap();
    let r = reconcile(&d, &s, &seed, g, AT).unwrap();
    let mut receipt = r["next"]["receipts"][0].clone();
    for i in 0..4096 {
        receipt["edit"]["id"] = json!(format!("id-{i}"));
        s["receipts"].as_array_mut().unwrap().push(receipt.clone());
    }
    assert!(matches!(
        reconcile(&d, &s, &seed, g, AT),
        Err(Error::Capacity)
    ));
    seed["id"] = json!("id-4095");
    assert_eq!(reconcile(&d, &s, &seed, g, AT).unwrap()["replayed"], true);
}
