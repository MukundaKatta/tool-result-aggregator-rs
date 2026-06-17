//! Integration tests exercising the public API of `tool-result-aggregator`
//! exactly as an external consumer would use it.

use serde_json::json;
use tool_result_aggregator::{ResultAggregator, ToolResult};

#[test]
fn end_to_end_agent_turn() {
    // Simulate an agent dispatching three tool calls in one turn, one of
    // which fails, then aggregating the results for the next LLM message.
    let mut agg = ResultAggregator::new();
    agg.add("search", json!({"results": ["a", "b"]}));
    agg.add("lookup", json!({"found": true}));
    agg.add_error("fetch", "connection timed out");

    assert_eq!(agg.len(), 3);
    assert!(agg.has_errors());
    assert_eq!(agg.error_count(), 1);

    let flat = agg.merge_flat();
    assert_eq!(flat["search"]["results"][0], "a");
    assert_eq!(flat["lookup"]["found"], true);
    assert_eq!(flat["fetch"]["error"], "connection timed out");
}

#[test]
fn merge_array_preserves_order_and_flags() {
    let mut agg = ResultAggregator::new();
    agg.add("first", json!(1));
    agg.add_error("second", "boom");

    let arr = agg.merge_array();
    let items = arr.as_array().expect("merge_array yields an array");
    assert_eq!(items.len(), 2);
    assert_eq!(items[0]["tool"], "first");
    assert_eq!(items[0]["error"], false);
    assert_eq!(items[1]["tool"], "second");
    assert_eq!(items[1]["error"], true);
}

#[test]
fn merge_spread_combines_object_results() {
    let mut agg = ResultAggregator::new();
    agg.add("weather", json!({"temp": 20}));
    agg.add("clock", json!({"hour": 13}));
    agg.add("noise", json!([1, 2, 3])); // skipped: not an object

    let spread = agg.merge_spread();
    assert_eq!(spread["temp"], 20);
    assert_eq!(spread["hour"], 13);
    assert_eq!(spread.as_object().unwrap().len(), 2);
}

#[test]
fn discard_errors_keeps_only_successes() {
    let mut agg = ResultAggregator::new();
    agg.add("good", json!("ok"));
    agg.add_error("bad", "nope");

    let cleaned = agg.discard_errors();
    assert_eq!(cleaned.len(), 1);
    assert!(!cleaned.has_errors());
    assert_eq!(cleaned.successes().len(), 1);
}

#[test]
fn add_result_accepts_prebuilt_entries() {
    let mut agg = ResultAggregator::new();
    agg.add_result(ToolResult {
        tool_name: "manual".into(),
        result: json!({"value": 7}),
        is_error: false,
    });

    assert_eq!(agg.len(), 1);
    assert_eq!(agg.all()[0].tool_name, "manual");
    assert_eq!(agg.merge_flat()["manual"]["value"], 7);
}

#[test]
fn empty_aggregator_merges_cleanly() {
    let agg = ResultAggregator::new();
    assert!(agg.is_empty());
    assert_eq!(agg.merge_flat(), json!({}));
    assert_eq!(agg.merge_array(), json!([]));
    assert_eq!(agg.merge_spread(), json!({}));
}
