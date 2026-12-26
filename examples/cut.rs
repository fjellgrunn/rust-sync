//! Local, synthetic minimum-revision comparison. This adapter converts the
//! question into an exact cut and formats the result for older fixture runners.
//! Do not treat these transport-free fixtures as authentication or read-1.
use fjell_sync::read1::{Provider, VIEW};
use serde_json::{Value, json};
use std::io::{self, BufRead, Read, Write};

const LIMIT: usize = 65_536;
const OWNERS: [&str; 3] = ["linux", "mac", "win"];

fn minimum(input: &[u8]) -> Option<Value> {
    if input.len() > LIMIT {
        return None;
    }
    let data: Value = serde_json::from_slice(input).ok()?;
    let messages = data["messages"].as_array()?;
    let detail = data["detail"].as_bool()?;
    let mut cut = data["required"].clone();
    if data.as_object()?.len() != 3 || messages.len() > 256 || cut.as_object()?.len() != 3 {
        return None;
    }
    for owner in OWNERS {
        if !(1..=9_007_199_254_740_991).contains(&cut[owner].as_u64()?) {
            return None;
        }
    }
    let scope = json!({"audience":"synthetic", "policy":"fixture/1", "schema":"ci/1",
        "key":{"kt":"build","pk":84}, "filters":{}, "order":["shard","id"]});
    let mut provider = Provider::new(&scope, &OWNERS, 9, || true).ok()?;
    let mut revisions = json!({});
    for row in messages {
        if row["view"] != VIEW || row["build"] != 84 || row["total"] != 3 {
            return None;
        }
        // Keep the comparison runner's stricter integer syntax independent
        // of the exact reader, which canonicalizes integral JSON numbers.
        row["failed"].as_u64()?;
        if let Some(ids) = row.get("ids") {
            for id in ids.as_array()? {
                id.as_u64()?;
            }
        }
        let owner = row["shard"].as_str()?;
        provider.accept(owner, std::slice::from_ref(row)).ok()?;
        let rev = row["rev"].as_u64()?;
        revisions[owner] = json!(rev.max(revisions[owner].as_u64().unwrap_or(0)));
        cut[owner] = json!(rev.max(cut[owner].as_u64()?));
    }
    let mode = if detail { "ids" } else { "count" };
    let body = provider.read(VIEW, &scope, &cut, mode, None).ok()?.answer;
    let mut gaps = json!({});
    for gap in body["gaps"].as_array()? {
        let reason = gap[1].as_str()?;
        gaps[gap[0].as_str()?] = json!(if reason == "insufficient-detail" {
            "insufficient"
        } else {
            reason
        });
    }
    let mut ids = Value::Null;
    if detail && gaps == json!({}) {
        ids = json!({"linux":[],"mac":[],"win":[]});
        for pair in body["ids"].as_array()? {
            ids[pair[0].as_str()?].as_array_mut()?.push(pair[1].clone());
        }
    }
    Some(json!({
        "observedCount":body["observedCount"], "confirmedCount":body["confirmedCount"],
        "total":body["confirmedTotal"], "ids":ids, "revisions":revisions, "gaps":gaps
    }))
}

fn run(mut input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut line = Vec::new();
    loop {
        line.clear();
        let n = input
            .by_ref()
            .take(LIMIT as u64 + 1)
            .read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(());
        }
        if line.ends_with(b"\n") {
            line.pop();
        } else if line.len() > LIMIT {
            input.skip_until(b'\n')?;
        }
        let answer = minimum(&line).unwrap_or_else(|| json!({"error":"invalid"}));
        writeln!(output, "{answer}")?;
        output.flush()?;
    }
}

fn main() -> io::Result<()> {
    run(io::stdin().lock(), io::stdout().lock())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Value {
        let mut f: Value = serde_json::from_str(include_str!("../fixtures/build-84.json")).unwrap();
        let mut messages = Vec::new();
        for step in &mut f["steps"].as_array_mut().unwrap()[..5] {
            for row in step["send"].as_array_mut().unwrap() {
                row["view"] = json!(VIEW);
                row["build"] = json!(84);
                messages.push(row.clone());
            }
        }
        json!({"messages":messages,"required":{"linux":2,"mac":2,"win":1},"detail":true})
    }

    fn resolve(value: &Value) -> Option<Value> {
        minimum(&serde_json::to_vec(value).unwrap())
    }

    #[test]
    fn adapts_to_minimum_cut_without_altering_exact_reads() {
        let mut input = fixture();
        let mut expected = json!({"observedCount":2,"confirmedCount":2,"total":9,"ids":{"linux":[0],"mac":[2],"win":[]},"revisions":{"linux":3,"mac":2,"win":1},"gaps":{}});
        assert_eq!(resolve(&input).unwrap(), expected);
        input["detail"] = json!(false);
        expected["ids"] = Value::Null;
        assert_eq!(resolve(&input).unwrap(), expected);
        input["detail"] = json!(true);
        input["messages"].as_array_mut().unwrap().truncate(7);
        expected["gaps"] = json!({"linux":"insufficient"});
        assert_eq!(resolve(&input).unwrap(), expected);
        input["messages"].as_array_mut().unwrap().truncate(2);
        assert_eq!(
            resolve(&input).unwrap(),
            json!({"observedCount":3,"confirmedCount":null,"total":null,"ids":null,
            "revisions":{"linux":1,"mac":1},"gaps":{"linux":"outdated","mac":"outdated","win":"missing"}})
        );
    }

    #[test]
    fn strict_shape_and_bounded_input() {
        for (path, bad) in [
            ("/messages/0/view", json!("other")),
            ("/messages/0/ids", json!([-0.0])),
            ("/messages/0/failed", json!(1.0)),
            ("/messages/0/build", json!("84")),
            ("/messages/0/total", json!(4)),
            ("/messages/0/shard", json!("hidden")),
            ("/required", json!({})),
            ("/required/win", json!(0)),
            ("/detail", json!("ids")),
            ("/messages", json!(vec![0; 257])),
        ] {
            let mut input = fixture();
            *input.pointer_mut(path).unwrap() = bad;
            assert!(resolve(&input).is_none());
        }
        let mut extra = fixture();
        extra["scope"] = json!("test");
        assert!(resolve(&extra).is_none());
    }

    #[test]
    fn oversized_lines_fail_once_then_resume() {
        let good = fixture();
        let input = format!("{}\nnot-json\n{good}\n{good}", "x".repeat(LIMIT + 9));
        let mut output = Vec::new();
        run(input.as_bytes(), &mut output).unwrap();
        let rows: Vec<Value> = std::str::from_utf8(&output)
            .unwrap()
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        let good = resolve(&good).unwrap();
        let error = json!({"error":"invalid"});
        assert_eq!(rows, vec![error.clone(), error, good.clone(), good]);
    }
}
