use fjell_schema::domain;
use fjell_sync::{checkout, edit, reconcile, start};
use serde_json::{Value as V, json};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let d = domain(&serde_json::from_str(include_str!("../fixtures/cup.json"))?)?;
    let fixture: V = serde_json::from_str(include_str!("../fixtures/offline.json"))?;
    let grant = &fixture["grant"];
    let mut state = start(
        &d,
        grant["scope"].as_str().ok_or("scope")?,
        &fixture["record"],
    )?;
    let copy = checkout(&d, &state, grant)?;
    for (op, shirt) in [("device-1", 11), ("device-2", 9), ("device-1", 11)] {
        let mut result = reconcile(
            &d,
            &state,
            &edit(&copy, op, &json!({"shirt":shirt}))?,
            grant,
            "2026-07-01T00:00:00.000Z",
        )?;
        state = result
            .as_object_mut()
            .ok_or("result")?
            .remove("next")
            .ok_or("state")?;
        println!("{result}");
    }
    Ok(())
}
