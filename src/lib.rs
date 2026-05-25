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
    pub fn new() -> Self { Self::default() }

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

    /// Merge all results into `{"tool_name": result, ...}`.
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
            self.results.iter().map(|r| json!({
                "tool": r.tool_name,
                "result": r.result,
                "error": r.is_error,
            })).collect()
        )
    }

    /// Merge all object results' top-level keys into one flat object.
    /// Array and non-object results are skipped.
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
        self.results.iter().filter(|r| r.tool_name == tool).collect()
    }

    /// True if any result has an error.
    pub fn has_errors(&self) -> bool {
        self.results.iter().any(|r| r.is_error)
    }

    pub fn len(&self) -> usize { self.results.len() }
    pub fn is_empty(&self) -> bool { self.results.is_empty() }
    pub fn all(&self) -> &[ToolResult] { &self.results }

    /// Remove all error results, keeping only successful ones.
    pub fn discard_errors(mut self) -> Self {
        self.results.retain(|r| !r.is_error);
        self
    }

    pub fn clear(&mut self) { self.results.clear(); }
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
}
