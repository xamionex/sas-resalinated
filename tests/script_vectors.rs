//! Shared graph script language vectors. The C# GraphVm runner reads the same fixture file.
use sas_resalinated::script::{EvalLimits, GraphScript, Value, dry_run_graph};
use serde_json::Value as Json;

fn expected_value(value: &Json) -> Value {
    match value {
        Json::Number(number) => Value::Number(number.as_f64().expect("number")),
        Json::Bool(flag) => Value::Bool(*flag),
        Json::String(text) => Value::Str(text.clone()),
        Json::Array(items) => Value::List(items.iter().map(expected_value).collect()),
        other => panic!("unsupported fixture value {other:?}"),
    }
}

#[test]
fn graph_script_vectors_match_dry_run() {
    let fixture: Json = serde_json::from_str(include_str!("fixtures/script_vectors.json"))
        .expect("fixture JSON");
    let cases = fixture["cases"].as_array().expect("cases array");
    assert_eq!(cases.len(), 8);

    for case in cases {
        let name = case["name"].as_str().expect("case name");
        let event = case["event"].as_str().expect("case event");
        let script: GraphScript =
            serde_json::from_value(case["script"].clone()).expect("script deserializes");
        let limits = EvalLimits {
            max_steps: case["max_steps"].as_u64().expect("max_steps"),
            max_depth: case["max_depth"].as_u64().expect("max_depth") as usize,
        };
        let result = dry_run_graph(&script, event, &limits);
        if let Some(expected_error) = case.get("error_contains").and_then(Json::as_str) {
            let error = result.expect_err(&format!("{name} should fail"));
            assert!(
                error.message.contains(expected_error),
                "{name}: error {:?} should contain {expected_error:?}",
                error.message
            );
            continue;
        }
        let result = result.unwrap_or_else(|error| panic!("{name} failed: {}", error.message));
        let expected_trace: Vec<String> = case["expected_trace"]
            .as_array()
            .expect("expected_trace")
            .iter()
            .map(|value| value.as_str().expect("trace text").to_string())
            .collect();
        assert_eq!(result.trace, expected_trace, "{name}: trace mismatch");

        let actual_actions: Vec<(String, Vec<Value>)> = result
            .actions
            .into_iter()
            .filter(|action| action.name != "debug")
            .map(|action| (action.name, action.args))
            .collect();
        let expected_actions: Vec<(String, Vec<Value>)> = case["expected_actions"]
            .as_array()
            .expect("expected_actions")
            .iter()
            .map(|action| {
                (
                    action["name"].as_str().expect("action name").to_string(),
                    action["args"]
                        .as_array()
                        .expect("action args")
                        .iter()
                        .map(expected_value)
                        .collect(),
                )
            })
            .collect();
        assert_eq!(actual_actions, expected_actions, "{name}: action mismatch");
    }
}
