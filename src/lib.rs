/*!
tool-result-aggregator: collect and merge results from multiple tool calls.

When an agent dispatches several tool calls in one turn, you often need
to aggregate their results before building the next LLM message. This
crate provides a simple collector with merge strategies.

```rust
use tool_result_aggregator::ResultAggregator;
use serde_json::json;

let mut agg = ResultAggregator::new();
agg.add("search", json!({"results": ["a", "b"]}));
agg.add("lookup", json!({"found": true}));
let merged = agg.merge_flat();
assert_eq!(merged["search"]["results"][0], "a");
```
*/

use serde_json::{json, Value};

/// A collected tool result entry.
#[derive(Debug, Clone)]
pub struct ToolResult {
    pub tool_name: String,
    pub result: Value,
    pub is_error: bool,
}

/// Aggregates results from multiple tool calls.
#[derive(Debug, Default)]
pub struct ResultAggregator {
    results: Vec<ToolResult>,
}

impl ResultAggregator {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a successful result.
    pub fn add(&mut self, tool: impl Into<String>, result: Value) {
        self.results.push(ToolResult {
            tool_name: tool.into(),
            result,
            is_error: false,
        });
    }

    /// Add an error result.
    pub fn add_error(&mut self, tool: impl Into<String>, error: impl Into<String>) {
        self.results.push(ToolResult {
            tool_name: tool.into(),
            result: json!({"error": error.into()}),
            is_error: true,
        });
    }

    /// Add a pre-built [`ToolResult`].
    pub fn add_result(&mut self, result: ToolResult) {
        self.results.push(result);
    }

    /// Merge all results into `{"tool_name": result, ...}`.
    ///
    /// If two results share the same tool name, the later one wins
    /// (it overwrites the earlier entry). Use [`merge_array`] to preserve
    /// every result, or [`for_tool`] to retrieve all results for a name.
    ///
    /// [`merge_array`]: ResultAggregator::merge_array
    /// [`for_tool`]: ResultAggregator::for_tool
    pub fn merge_flat(&self) -> Value {
        let mut map = serde_json::Map::new();
        for r in &self.results {
            map.insert(r.tool_name.clone(), r.result.clone());
        }
        Value::Object(map)
    }

    /// Merge all results into an array `[{"tool": ..., "result": ...}, ...]`.
    pub fn merge_array(&self) -> Value {
        Value::Array(
            self.results
                .iter()
                .map(|r| {
                    json!({
                        "tool": r.tool_name,
                        "result": r.result,
                        "error": r.is_error,
                    })
                })
                .collect(),
        )
    }

    /// Merge all object results' top-level keys into one flat object.
    ///
    /// Array, scalar, and `null` results are skipped because they have no
    /// top-level keys to spread. If two results define the same key, the
    /// later one wins.
    pub fn merge_spread(&self) -> Value {
        let mut map = serde_json::Map::new();
        for r in &self.results {
            if let Value::Object(obj) = &r.result {
                for (k, v) in obj {
                    map.insert(k.clone(), v.clone());
                }
            }
        }
        Value::Object(map)
    }

    /// Results for a specific tool.
    pub fn for_tool(&self, tool: &str) -> Vec<&ToolResult> {
        self.results
            .iter()
            .filter(|r| r.tool_name == tool)
            .collect()
    }

    /// True if any result has an error.
    pub fn has_errors(&self) -> bool {
        self.results.iter().any(|r| r.is_error)
    }

    /// All results flagged as errors, in insertion order.
    pub fn errors(&self) -> Vec<&ToolResult> {
        self.results.iter().filter(|r| r.is_error).collect()
    }

    /// All successful (non-error) results, in insertion order.
    pub fn successes(&self) -> Vec<&ToolResult> {
        self.results.iter().filter(|r| !r.is_error).collect()
    }

    /// Number of error results.
    pub fn error_count(&self) -> usize {
        self.results.iter().filter(|r| r.is_error).count()
    }

    pub fn len(&self) -> usize {
        self.results.len()
    }
    pub fn is_empty(&self) -> bool {
        self.results.is_empty()
    }
    pub fn all(&self) -> &[ToolResult] {
        &self.results
    }

    /// Remove all error results, keeping only successful ones.
    pub fn discard_errors(mut self) -> Self {
        self.results.retain(|r| !r.is_error);
        self
    }

    pub fn clear(&mut self) {
        self.results.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn add_and_len() {
        let mut a = ResultAggregator::new();
        a.add("tool1", json!({"x": 1}));
        a.add("tool2", json!({"y": 2}));
        assert_eq!(a.len(), 2);
    }

    #[test]
    fn merge_flat_keys() {
        let mut a = ResultAggregator::new();
        a.add("search", json!({"q": "rust"}));
        a.add("fetch", json!({"url": "http://example.com"}));
        let m = a.merge_flat();
        assert!(m.get("search").is_some());
        assert!(m.get("fetch").is_some());
    }

    #[test]
    fn merge_array_structure() {
        let mut a = ResultAggregator::new();
        a.add("t1", json!(null));
        let arr = a.merge_array();
        assert!(arr.is_array());
        assert_eq!(arr[0]["tool"], "t1");
    }

    #[test]
    fn merge_spread_flattens_keys() {
        let mut a = ResultAggregator::new();
        a.add("a", json!({"x": 1}));
        a.add("b", json!({"y": 2}));
        let s = a.merge_spread();
        assert_eq!(s["x"], 1);
        assert_eq!(s["y"], 2);
    }

    #[test]
    fn add_error() {
        let mut a = ResultAggregator::new();
        a.add_error("tool", "timeout");
        assert!(a.has_errors());
        assert_eq!(a.len(), 1);
    }

    #[test]
    fn no_errors() {
        let mut a = ResultAggregator::new();
        a.add("t", json!(null));
        assert!(!a.has_errors());
    }

    #[test]
    fn for_tool_filter() {
        let mut a = ResultAggregator::new();
        a.add("search", json!(1));
        a.add("fetch", json!(2));
        a.add("search", json!(3));
        assert_eq!(a.for_tool("search").len(), 2);
    }

    #[test]
    fn discard_errors() {
        let mut a = ResultAggregator::new();
        a.add("ok", json!(1));
        a.add_error("bad", "err");
        let a = a.discard_errors();
        assert!(!a.has_errors());
        assert_eq!(a.len(), 1);
    }

    #[test]
    fn merge_spread_skips_non_objects() {
        let mut a = ResultAggregator::new();
        a.add("arr", json!([1, 2]));
        a.add("obj", json!({"k": "v"}));
        let s = a.merge_spread();
        assert_eq!(s["k"], "v");
        assert!(s.get("arr").is_none());
    }

    #[test]
    fn empty_aggregator() {
        let a = ResultAggregator::new();
        assert!(a.is_empty());
        assert_eq!(a.merge_flat(), json!({}));
    }

    #[test]
    fn clear() {
        let mut a = ResultAggregator::new();
        a.add("t", json!(1));
        a.clear();
        assert!(a.is_empty());
    }

    #[test]
    fn error_in_array_has_error_flag() {
        let mut a = ResultAggregator::new();
        a.add_error("t", "oops");
        let arr = a.merge_array();
        assert_eq!(arr[0]["error"], true);
    }

    #[test]
    fn errors_and_successes_split() {
        let mut a = ResultAggregator::new();
        a.add("ok1", json!(1));
        a.add_error("bad", "err");
        a.add("ok2", json!(2));
        assert_eq!(a.errors().len(), 1);
        assert_eq!(a.successes().len(), 2);
        assert_eq!(a.error_count(), 1);
        assert_eq!(a.errors()[0].tool_name, "bad");
    }

    #[test]
    fn add_result_pushes_prebuilt() {
        let mut a = ResultAggregator::new();
        a.add_result(ToolResult {
            tool_name: "custom".into(),
            result: json!({"k": "v"}),
            is_error: false,
        });
        assert_eq!(a.len(), 1);
        assert_eq!(a.merge_flat()["custom"]["k"], "v");
    }

    #[test]
    fn merge_flat_later_wins_on_duplicate_name() {
        let mut a = ResultAggregator::new();
        a.add("dup", json!(1));
        a.add("dup", json!(2));
        // merge_flat collapses duplicate names; the later value wins.
        assert_eq!(a.merge_flat()["dup"], 2);
        // ...but both are preserved internally.
        assert_eq!(a.for_tool("dup").len(), 2);
    }

    #[test]
    fn merge_spread_skips_scalars_and_null() {
        let mut a = ResultAggregator::new();
        a.add("n", json!(null));
        a.add("s", json!(42));
        a.add("o", json!({"key": "val"}));
        let s = a.merge_spread();
        assert_eq!(s.as_object().unwrap().len(), 1);
        assert_eq!(s["key"], "val");
    }
}
