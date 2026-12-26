//! Replay a trusted, synthetic fixture and print one joined body per step.
//! The expected answers in the file are deliberately ignored.
use fjell_sync::read1::{Cursor, PROFILE, Provider, VIEW};
use fjell_sync::{Error, Result};
use serde_json::Value;
use std::io::{self, Read, Write};

fn play(fixture: &Value) -> Result<Vec<Value>> {
    if fixture["profile"] != PROFILE || fixture["view"] != VIEW {
        return Err(Error::State);
    }
    let owners: Vec<_> = fixture["owners"]
        .as_array()
        .ok_or(Error::State)?
        .iter()
        .map(|s| s.as_str().ok_or(Error::State))
        .collect::<Result<_>>()?;
    let scope = &fixture["scope"];
    let mut provider = Provider::new(scope, &owners, 1, || true)?;
    let mut results = Vec::new();
    let steps = fixture["steps"].as_array().ok_or(Error::State)?;
    if steps.len() > 64 {
        return Err(Error::Capacity);
    }
    for step in steps {
        let send = step["send"].as_array().ok_or(Error::State)?;
        if send.len() > 256 {
            return Err(Error::Capacity);
        }
        for record in send {
            // Only for the local synthetic file. Real hosts attest the issuer.
            let owner = record["shard"].as_str().ok_or(Error::State)?;
            provider.accept(owner, std::slice::from_ref(record))?;
        }
        let read =
            |cursor: Option<&Cursor>| provider.read(VIEW, scope, &step["required"], "ids", cursor);
        let first = read(None)?;
        let (mut body, mut next) = (first.answer, first.next);
        while let Some(cursor) = next {
            let page = read(Some(&cursor))?;
            body["ids"]
                .as_array_mut()
                .ok_or(Error::State)?
                .extend_from_slice(page.answer["ids"].as_array().ok_or(Error::State)?);
            next = page.next;
        }
        results.push(body);
    }
    Ok(results)
}

fn run(
    input_stream: impl Read,
    mut output: impl Write,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut input = Vec::new();
    input_stream.take(262_145).read_to_end(&mut input)?;
    if input.len() > 262_144 {
        return Err(Error::Capacity.into());
    }
    for answer in play(&serde_json::from_slice(&input)?)? {
        writeln!(output, "{answer}")?;
    }
    Ok(())
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    run(io::stdin().lock(), io::stdout().lock())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const FIXTURE: &str = include_str!("../fixtures/build-84.json");

    #[test]
    fn prints_seven_joined_bodies_without_consulting_expected() {
        let mut f: Value = serde_json::from_str(FIXTURE).unwrap();
        let expected: Vec<_> = f["steps"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .map(|step| step["expected"].take())
            .collect();
        let mut output = Vec::new();
        run(&serde_json::to_vec(&f).unwrap()[..], &mut output).unwrap();
        let actual: Vec<Value> = std::str::from_utf8(&output)
            .unwrap()
            .lines()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn invalid_inputs_do_not_emit_partial_answers() {
        for (path, bad) in [
            ("/profile", json!("wrong")),
            ("/view", json!("wrong")),
            ("/owners/0", Value::Null),
            ("/steps", json!(vec![0; 65])),
            ("/steps/0/send", json!(vec![0; 257])),
            ("/steps/6/send/0/rev", json!(0)),
        ] {
            let mut f: Value = serde_json::from_str(FIXTURE).unwrap();
            *f.pointer_mut(path).unwrap() = bad;
            let mut output = Vec::new();
            assert!(run(&serde_json::to_vec(&f).unwrap()[..], &mut output).is_err());
            assert!(output.is_empty());
        }
        assert!(run(&vec![0; 262_145][..], io::sink()).is_err());
    }
}
