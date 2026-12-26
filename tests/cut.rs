//! Consumer checks for the fixed Build 84 question. All data is synthetic.
use serde_json::{Value, json};

#[test]
fn newer_count_with_same_value_withdraws_old_ids() {
    let mut r2 = json!({"view":"failed-tests/1","build":84,"shard":"linux",
                       "rev":2,"failed":1,"total":3,"ids":[1]});
    let r3 = json!({"view":"failed-tests/1","build":84,"shard":"linux",
                    "rev":3,"failed":1,"total":3});

    // Regression reproducer. A field patch preserves old detail across revisions.
    r2.as_object_mut()
        .unwrap()
        .extend(r3.as_object().unwrap().clone());
    assert_eq!(r2["rev"], 3);
    assert_eq!(r2["ids"], Value::Null, "r3 has no support for Linux 1");
}
