# tool-result-aggregator

Collect and merge the results of multiple tool calls into a single JSON value.

When an LLM agent dispatches several tool calls in one turn, you often need to
gather all of their results before constructing the next message back to the
model. `tool-result-aggregator` is a small, dependency-light Rust crate that
collects per-tool results (including errors) and merges them using one of
several strategies.

## Features

- Collect successful results with `add` and error results with `add_error`.
- Three merge strategies:
  - `merge_flat` — `{ "tool_name": result, ... }`
  - `merge_array` — `[ { "tool": ..., "result": ..., "error": bool }, ... ]`
  - `merge_spread` — flatten the top-level keys of every object result into one
    object (non-object results are skipped).
- Query helpers: `for_tool`, `has_errors`, `len`, `is_empty`, `all`.
- `discard_errors` to drop failed results, and `clear` to reset the collector.

## Installation

Add the crate to your `Cargo.toml`:

```toml
[dependencies]
tool-result-aggregator = "0.1"
serde_json = "1"
```

## Usage

```rust
use tool_result_aggregator::ResultAggregator;
use serde_json::json;

let mut agg = ResultAggregator::new();
agg.add("search", json!({ "results": ["a", "b"] }));
agg.add("lookup", json!({ "found": true }));
agg.add_error("fetch", "request timed out");

// Keyed object: one entry per tool name.
let merged = agg.merge_flat();
assert_eq!(merged["search"]["results"][0], "a");

// Did any tool fail?
assert!(agg.has_errors());

// Array form, useful when the same tool runs more than once.
let array = agg.merge_array();
assert_eq!(array[0]["tool"], "search");
```

To keep only successful results:

```rust
let agg = agg.discard_errors();
assert!(!agg.has_errors());
```

## Tech stack

- **Language:** Rust (edition 2021)
- **Dependency:** [`serde_json`](https://crates.io/crates/serde_json) for the
  JSON `Value` type.

## Testing

```sh
cargo test
```

## License

Licensed under the MIT License. See the `license` field in `Cargo.toml`.
