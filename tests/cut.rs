//! Consumer checks for the fixed Build 84 question. All data is synthetic.
use fjell_sync::Error;
use fjell_sync::read1::{PROFILE, Provider, VIEW};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};

const OWNERS: [&str; 3] = ["win", "mac", "linux"];

fn fixture() -> Value {
    serde_json::from_str(include_str!("../fixtures/build-84.json")).unwrap()
}

fn send(provider: &mut Provider<'_>, row: &Value) {
    provider
        .accept(row["shard"].as_str().unwrap(), std::slice::from_ref(row))
        .unwrap();
}

fn linux() -> Value {
    json!({"shard":"linux","rev":1,"failed":2,"total":3,"ids":[0,2]})
}

#[test]
fn newer_count_with_same_value_withdraws_old_ids() {
    let r2 = json!({"view":"failed-tests/1","build":84,"shard":"linux",
                   "rev":2,"failed":1,"total":3,"ids":[1]});
    let r3 = json!({"view":"failed-tests/1","build":84,"shard":"linux",
                   "rev":3,"failed":1,"total":3});
    let scope = &fixture()["scope"];
    let mut p = Provider::new(scope, &["linux"], 1, || true).unwrap();
    send(&mut p, &r2);
    assert_eq!(
        p.read(VIEW, scope, &json!({"linux":2}), "ids", None)
            .unwrap()
            .answer["ids"],
        json!([["linux", 1]])
    );
    send(&mut p, &r3);
    send(&mut p, &r2);
    let expected = json!({"observedCount":1,"confirmedCount":1,"confirmedTotal":3,
                         "ids":[],"gaps":[["linux","insufficient-detail"]]});
    assert_eq!(
        p.read(VIEW, scope, &json!({"linux":3}), "ids", None)
            .unwrap()
            .answer,
        expected,
        "r3 has no support for Linux 1"
    );
}

#[test]
fn exact_fixture_all_steps_counts_and_identities() {
    let f = fixture();
    assert_eq!(f["profile"], PROFILE);
    assert_eq!(f["view"], VIEW);
    let scope = &f["scope"];
    let mut provider = Provider::new(scope, &OWNERS, 9, || true).unwrap();
    for step in f["steps"].as_array().unwrap() {
        for row in step["send"].as_array().unwrap() {
            send(&mut provider, row);
            send(&mut provider, row);
        }
        let required = &step["required"];
        let expected = &step["expected"];
        for _ in 0..2 {
            let page = provider.read(VIEW, scope, required, "ids", None).unwrap();
            assert_eq!(page.answer, *expected, "{}", step["name"]);
            assert_eq!(
                page.binding,
                json!({"profile":PROFILE,"view":VIEW,"scope":scope,"required":required,"detail":"ids"})
            );
            assert!(page.next.is_none());
        }
        let count = provider.read(VIEW, scope, required, "count", None).unwrap();
        let mut projected = expected.clone();
        projected.as_object_mut().unwrap().remove("ids");
        projected["gaps"]
            .as_array_mut()
            .unwrap()
            .retain(|pair| pair[1] != "insufficient-detail");
        assert_eq!(count.answer, projected);
        assert_eq!(count.binding["detail"], "count");
        assert!(count.next.is_none());
    }
    // An owner deletion is a new complete empty snapshot. A late packet
    // cannot resurrect a withdrawn identity or dispute.
    send(
        &mut provider,
        &json!({"shard":"linux","rev":4,"total":0,"failed":0,"ids":[]}),
    );
    send(&mut provider, &linux());
    let page = provider
        .read(
            VIEW,
            scope,
            &json!({"linux":4,"mac":2,"win":1}),
            "ids",
            None,
        )
        .unwrap();
    assert_eq!(
        page.answer,
        json!({"confirmedCount":1,"confirmedTotal":6,"observedCount":1,"ids":[["mac",2]],"gaps":[]})
    );
}

fn reports() -> Vec<Value> {
    let mut reports = Vec::new();
    for (name, rev, ids) in [
        ("linux", 1, vec![0]),
        ("linux", 2, vec![1]),
        ("mac", 1, vec![0, 2]),
        ("mac", 2, vec![2]),
        ("win", 1, vec![]),
    ] {
        let mut row = json!({"shard":name,"rev":rev,"failed":ids.len(),"total":3});
        reports.push(row.clone());
        row["ids"] = json!(ids);
        reports.push(row);
    }
    reports
}

#[test]
fn all_1024_two_way_partitions_and_reordered_retries_converge() {
    let f = fixture();
    let scope = &f["scope"];
    let required = &f["steps"][2]["required"];
    let expected = &f["steps"][2]["expected"];
    let reports = reports();
    for mask in 0..1024 {
        let mut left = Provider::new(scope, &OWNERS, 9, || true).unwrap();
        let mut right = Provider::new(scope, &OWNERS, 9, || true).unwrap();
        for (i, row) in reports.iter().enumerate() {
            if mask & (1 << i) == 0 {
                send(&mut left, row);
            }
        }
        for (i, row) in reports.iter().enumerate().rev() {
            if mask & (1 << i) != 0 {
                send(&mut right, row);
            }
        }
        left.merge(&right).unwrap();
        left.merge(&right).unwrap();
        right.merge(&left).unwrap();
        assert_eq!(
            left.read(VIEW, scope, required, "ids", None)
                .unwrap()
                .answer,
            *expected,
            "left mask {mask}"
        );
        assert_eq!(
            right
                .read(VIEW, scope, required, "ids", None)
                .unwrap()
                .answer,
            *expected,
            "right mask {mask}"
        );
    }
}

#[test]
fn inconsistent_count_total_or_list_is_sticky_across_forwarding() {
    let scope = &fixture()["scope"];
    let make = || Provider::new(scope, &["linux"], 9, || true).unwrap();
    for other in [
        json!({"shard":"linux","rev":1,"failed":1,"total":3}),
        json!({"shard":"linux","rev":1,"failed":2,"total":4}),
        json!({"shard":"linux","rev":1,"failed":2,"total":3,"ids":[1,2]}),
    ] {
        for reverse in [true, false] {
            let mut a = make();
            let mut b = make();
            let mut relay = make();
            let (first, second) = if reverse {
                (other.clone(), linux())
            } else {
                (linux(), other.clone())
            };
            send(&mut a, &first);
            send(&mut b, &second);
            a.merge(&b).unwrap();
            relay.merge(&a).unwrap();
            send(&mut relay, &first);
            b.merge(&relay).unwrap();
            for rev in [1, 2] {
                let p = b
                    .read(VIEW, scope, &json!({"linux":rev}), "ids", None)
                    .unwrap();
                assert_eq!(
                    p.answer,
                    json!({"observedCount":0,"confirmedCount":null,"confirmedTotal":null,"ids":[],"gaps":[["linux","disputed"]]})
                );
            }
            send(
                &mut b,
                &json!({"shard":"linux","rev":2,"failed":0,"total":3}),
            );
            b.merge(&relay).unwrap();
            let p = b
                .read(VIEW, scope, &json!({"linux":2}), "ids", None)
                .unwrap();
            assert_eq!(
                p.answer,
                json!({"observedCount":0,"confirmedCount":0,"confirmedTotal":3,"ids":[],"gaps":[["linux","insufficient-detail"]]})
            );
        }
    }
}

#[test]
fn issuer_authentication_reauthorization_and_expired_pages() {
    let scope = &fixture()["scope"];
    let allowed = AtomicBool::new(true);
    let mut p = Provider::new(scope, &["linux"], 1, || allowed.load(Ordering::SeqCst)).unwrap();
    p.accept("linux", &[]).unwrap();
    send(&mut p, &linux());
    let required = json!({"linux":1});
    let mut first = p.read(VIEW, scope, &required, "ids", None).unwrap();
    assert_eq!(first.answer["ids"], json!([["linux", 0]]));
    first.binding["scope"]["key"]["pk"] = json!(0);
    first.answer["ids"] = json!([]);
    let cursor = first.next.as_ref();
    send(&mut p, &linux());
    let second = p.read(VIEW, scope, &required, "ids", cursor).unwrap();
    assert_eq!(second.answer["ids"], json!([["linux", 2]]));
    assert_eq!(second.answer["confirmedCount"], 2);
    assert!(second.next.is_none());
    assert_eq!(
        p.read(VIEW, scope, &required, "ids", cursor)
            .unwrap()
            .answer,
        second.answer
    );
    let mut restart = Provider::new(scope, &["linux"], 1, || true).unwrap();
    send(&mut restart, &linux());
    assert!(matches!(
        restart.read(VIEW, scope, &required, "ids", cursor),
        Err(Error::Scope)
    ));
    for (view, cuts, detail) in [
        ("wrong", required.clone(), "ids"),
        (VIEW, json!({"secret":1}), "ids"),
        (VIEW, json!({"linux":1, "secret":1}), "ids"),
        (VIEW, json!({"linux":2}), "ids"),
        (VIEW, required.clone(), "count"),
    ] {
        assert!(matches!(
            p.read(view, scope, &cuts, detail, cursor),
            Err(Error::Scope)
        ));
    }
    assert_eq!(p.accept("hidden", &[]), Err(Error::Scope));
    assert_eq!(
        p.accept("linux", &[json!({"shard":"mac"})]),
        Err(Error::Scope)
    );
    allowed.store(false, Ordering::SeqCst);
    assert!(matches!(
        p.read(VIEW, scope, &required, "ids", cursor),
        Err(Error::Scope)
    ));
    assert!(matches!(
        p.read(VIEW, scope, &required, "ids", None),
        Err(Error::Scope)
    ));
    assert_eq!(p.accept("linux", &[]), Err(Error::Scope));
    assert_eq!(restart.merge(&p), Err(Error::Scope));
    assert_eq!(p.merge(&restart), Err(Error::Scope));
    allowed.store(true, Ordering::SeqCst);
    let mut updated = linux();
    updated["rev"] = json!(2);
    send(&mut p, &updated);
    assert!(matches!(
        p.read(VIEW, scope, &required, "ids", cursor),
        Err(Error::Scope)
    ));
    assert_eq!(
        p.read(VIEW, scope, &required, "ids", None).unwrap().answer["gaps"],
        json!([["linux", "unavailable-history"]])
    );
    let cut = json!({"linux":2});
    let fresh = p
        .read(VIEW, scope, &cut, "ids", None)
        .unwrap()
        .next
        .unwrap();
    updated["ids"] = json!([1, 2]);
    send(&mut p, &updated);
    assert!(matches!(
        p.read(VIEW, scope, &cut, "ids", Some(&fresh)),
        Err(Error::Scope)
    ));
    assert_eq!(
        p.read(VIEW, scope, &required, "ids", None).unwrap().answer["gaps"],
        json!([["linux", "unavailable-history"]])
    );
}

#[test]
fn scope_includes_typed_ordered_parent_keys_and_audience() {
    let mut scope = fixture()["scope"].clone();
    scope["key"] =
        json!({"kt":"build","pk":0,"loc":[{"kt":"season","lk":0},{"kt":"team","lk":"0"}]});
    let mut p = Provider::new(&scope, &["linux"], 1, || true).unwrap();
    let required = json!({"linux":1});
    let page = p.read(VIEW, &scope, &required, "ids", None).unwrap();
    assert_eq!(page.answer["gaps"], json!([["linux", "missing"]]));
    assert_eq!(page.binding["scope"], scope);
    for (path, change) in [
        ("/key/pk", json!("0")),
        ("/key/loc/0/lk", json!("0")),
        (
            "/key/loc",
            json!([{"kt":"team","lk":"0"},{"kt":"season","lk":0}]),
        ),
        ("/audience", json!("tenant-2")),
        ("/policy", json!("other")),
        ("/schema", json!("ci/2")),
        ("/order", json!(["id", "shard"])),
        ("/filters", json!({"hidden":true})),
    ] {
        let mut other = scope.clone();
        *other.pointer_mut(path).unwrap() = change;
        assert!(matches!(
            p.read(VIEW, &other, &required, "ids", None),
            Err(Error::Scope)
        ));
        if let Ok(q) = Provider::new(&other, &["linux"], 1, || true) {
            assert_eq!(p.merge(&q), Err(Error::Scope));
        }
    }
    let broader = Provider::new(&scope, &OWNERS, 9, || true).unwrap();
    assert_eq!(p.merge(&broader), Err(Error::Scope));
}

#[test]
fn malformed_data_is_rejected_atomically() {
    let scope = &fixture()["scope"];
    let mut p = Provider::new(scope, &["linux"], 9, || true).unwrap();
    let required = json!({"linux":1});
    for (field, bad) in [
        ("rev", json!(0)),
        ("rev", json!(null)),
        ("rev", json!(9_007_199_254_740_992u64)),
        ("failed", json!(-1)),
        ("failed", json!(4)),
        ("total", json!(4097)),
        ("total", json!(1.5)),
        ("ids", json!([2, 0])),
        ("ids", json!([0, 0])),
        ("ids", json!([0, 3])),
        ("ids", json!(["0", 2])),
        ("ids", json!([-1, 2])),
        ("ids", json!([])),
        ("ids", json!(null)),
        ("extra", json!(true)),
        ("build", json!(84)),
        ("view", json!(VIEW)),
        ("view", json!("failed-tests/2")),
    ] {
        let mut row = linux();
        row[field] = bad;
        assert!(p.accept("linux", &[linux(), row]).is_err(), "field {field}");
        assert_eq!(
            p.read(VIEW, scope, &required, "ids", None).unwrap().answer["gaps"],
            json!([["linux", "missing"]])
        );
    }
    assert_eq!(p.accept("linux", &vec![linux(); 257]), Err(Error::Capacity));
    p.accept("linux", &vec![linux(); 256]).unwrap();
    assert!(
        p.read(VIEW, scope, &json!({"linux":0}), "ids", None)
            .is_err()
    );
    assert!(p.read(VIEW, scope, &required, "evidence", None).is_err());
    assert!(p.read(VIEW, scope, &json!(false), "ids", None).is_err());
}

#[test]
fn bounded_owner_set_and_page_size() {
    let scope = &fixture()["scope"];
    for owners in [
        &[][..],
        &["a", "a"],
        &[""],
        &["-name"],
        &["a?b"],
        &["a"; 65],
    ] {
        assert!(Provider::new(scope, owners, 1, || true).is_err());
    }
    for limit in [0, 4097] {
        assert!(Provider::new(scope, &OWNERS, limit, || true).is_err());
    }
    for (key, value) in [
        ("extra", json!(0)),
        ("audience", json!("")),
        ("policy", json!(2)),
        ("schema", json!("x".repeat(257))),
        ("key", json!({"kt":"item","pk":0})),
        ("key", json!({"kt":"build","pk":false})),
        ("key", json!({"kt":"build","pk":-0.5})),
        ("key", json!({"kt":"build","pk":"x".repeat(257)})),
        (
            "key",
            json!({"kt":"build","pk":0,"loc":[{"kt":"team","lk":-0.5}]}),
        ),
    ] {
        let mut invalid = scope.clone();
        invalid[key] = value;
        assert!(Provider::new(&invalid, &OWNERS, 9, || true).is_err());
    }
    let mut p = Provider::new(scope, &["a", "b_1", "b-2"], 2, || true).unwrap();
    for name in ["b_1", "a", "b-2"] {
        send(
            &mut p,
            &json!({"shard":name,"rev":1,"failed":3,"total":3,"ids":[0,1,2]}),
        );
    }
    let required = json!({"a":1,"b_1":1,"b-2":1});
    let mut next = None;
    let mut ids = Vec::new();
    loop {
        let page = p
            .read(VIEW, scope, &required, "ids", next.as_ref())
            .unwrap();
        assert_eq!(page.answer["confirmedCount"], 9);
        assert!(page.answer["ids"].as_array().unwrap().len() <= 2);
        ids.extend_from_slice(page.answer["ids"].as_array().unwrap());
        next = page.next;
        if next.is_none() {
            break;
        }
    }
    assert_eq!(
        ids,
        json!([
            ["a", 0],
            ["a", 1],
            ["a", 2],
            ["b-2", 0],
            ["b-2", 1],
            ["b-2", 2],
            ["b_1", 0],
            ["b_1", 1],
            ["b_1", 2]
        ])
        .as_array()
        .unwrap()
        .clone()
    );
}

#[test]
fn reject_repeated_ancestry_and_malformed_kind_names() {
    let scope = &fixture()["scope"];
    for kinds in [
        vec!["build"],
        vec!["team", "team"],
        vec!["team", "season", "team"],
        vec!["constructor"],
        vec!["prototype"],
        vec!["hasOwnProperty"],
        vec!["1team"],
        vec!["season-1"],
        vec!["🌄"],
        vec!["a", "b", "c", "d", "e", "f"],
    ] {
        let mut invalid = scope.clone();
        invalid["key"]["loc"] =
            Value::Array(kinds.iter().map(|kind| json!({"kt":kind,"lk":0})).collect());
        assert!(
            matches!(
                Provider::new(&invalid, &["linux"], 1, || true),
                Err(Error::Scope)
            ),
            "{kinds:?}"
        );
    }
    let mut valid = scope.clone();
    valid["key"]["loc"] = json!([{"kt":"a".repeat(64),"lk":0},{"kt":"b","lk":"0"},{"kt":"c","lk":2},{"kt":"d","lk":3},{"kt":"e","lk":4}]);
    assert!(Provider::new(&valid, &["linux"], 1, || true).is_ok());
    valid["key"]["loc"][0]["kt"] = json!("a".repeat(65));
    assert!(Provider::new(&valid, &["linux"], 1, || true).is_err());
}

#[test]
fn exact_cuts_canonicalize_scalar_keys_and_signed_zero() {
    let mut scope = fixture()["scope"].clone();
    scope["audience"] = json!("🌄".repeat(256));
    scope["policy"] = json!("x".repeat(256));
    scope["schema"] = json!("x".repeat(129));
    for id in [
        json!("🌄".repeat(256)),
        json!("a".repeat(129)),
        json!(-0.0),
        json!(-1.0),
    ] {
        scope["key"] = json!({"kt":"build","pk":id,"loc":[{"kt":"team","lk":id}]});
        let mut p = Provider::new(&scope, &["linux"], 1, || true).unwrap();
        let normalized_id = match id.as_f64() {
            Some(n) => json!(n as i64),
            None => id.clone(),
        };
        let mut normalized = scope.clone();
        normalized["key"]["pk"] = normalized_id.clone();
        normalized["key"]["loc"][0]["lk"] = normalized_id;
        p.accept("linux",&[json!({"view":VIEW,"build":id,"shard":"linux","rev":1.0,"total":3.0,"failed":2.0,"ids":[-0.0,2.0]}),linux()]).unwrap();
        let page = p
            .read(VIEW, &normalized, &json!({"linux":1.0}), "ids", None)
            .unwrap();
        assert_eq!(page.binding["scope"], normalized);
        assert_eq!(page.binding["required"], json!({"linux":1}));
        assert_eq!(page.answer["ids"], json!([["linux", 0]]));
        let page2 = p
            .read(VIEW, &scope, &json!({"linux":1}), "ids", page.next.as_ref())
            .unwrap();
        assert_eq!(page2.answer["ids"], json!([["linux", 2]]));
        let mut b = Provider::new(&normalized, &["linux"], 1, || true).unwrap();
        b.merge(&p).unwrap();
        b.accept(
            "linux",
            &[json!({"shard":"linux","rev":2,"total":-0.0,"failed":-0.0,"ids":[]})],
        )
        .unwrap();
        assert_eq!(
            b.read(VIEW, &scope, &json!({"linux":2}), "count", None)
                .unwrap()
                .answer["confirmedTotal"],
            0
        );
    }
    for path in [
        "/policy",
        "/schema",
        "/audience",
        "/key/pk",
        "/key/loc/0/lk",
    ] {
        for bad in [
            json!(""),
            json!("\u{0}"),
            json!("a".repeat(257)),
            json!("🌄".repeat(257)),
            json!(1.1),
            json!(9007199254740992u64),
        ] {
            let mut invalid = scope.clone();
            *invalid.pointer_mut(path).unwrap() = bad;
            assert!(matches!(
                Provider::new(&invalid, &["linux"], 1, || true),
                Err(Error::Scope)
            ));
        }
    }
}

#[test]
fn maximum_cut_pages_cross_owner_boundaries_once() {
    let scope = &fixture()["scope"];
    let names: Vec<String> = (0..64).map(|i| format!("{i:02}")).collect();
    let owners: Vec<_> = names.iter().map(String::as_str).collect();
    let mut provider = Provider::new(scope, &owners, 4095, || true).unwrap();
    let mut required = json!({});
    let mut row = json!({"rev":1,"failed":4096,"total":4096,"ids":(0..4096).collect::<Vec<_>>()});
    for owner in owners {
        required[owner] = json!(1);
        row["shard"] = json!(owner);
        send(&mut provider, &row);
    }
    let first = provider.read(VIEW, scope, &required, "ids", None).unwrap();
    assert_eq!(first.answer["confirmedCount"], 262144);
    let second = provider
        .read(VIEW, scope, &required, "ids", first.next.as_ref())
        .unwrap();
    assert_eq!(second.answer["confirmedTotal"], 262144);
    assert_eq!(second.answer["ids"][0], json!(["00", 4095]));
    assert_eq!(second.answer["ids"][1], json!(["01", 0]));
    assert_eq!(second.answer["ids"][4094], json!(["01", 4093]));
}
