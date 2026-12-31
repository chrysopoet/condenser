//! The JSON Schema of the input and of every `--json` output, as `poet-filter schema` prints them.
//! They are written here, next to the printer in `main.rs`, and the tests check real output against
//! them.

use poet_filter::Format;
use serde_json::{json, Value as Json};

use crate::error::CODES;

/// The whole document: the input, the shared definitions, and one schema per output.
pub fn document() -> Json {
    let formats: Vec<Json> = Format::ALL
        .iter()
        .map(|format| json!({ "const": format.name(), "description": format.about() }))
        .collect();
    let mut document = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "poet-filter JSON interface",
        "description": "What poet-filter reads, and every --json output of poet-filter. Each output schema lives under outputs; its definitions are in $defs.",
        "input": {
            "filter": {
                "description": "The output of a command, read on standard input as bytes. Bytes that are not UTF-8 are replaced with U+FFFD; a line ends with \\n or \\r\\n.",
                "type": "string",
            },
        },
        "$defs": {
            "format": { "oneOf": formats, "description": "The rules that apply. Given by --format, or detected from --command; plain when neither is given." },
            "count": { "type": "integer", "minimum": 0 },
            "error": { "type": "object", "required": ["error"], "additionalProperties": false,
                "properties": { "error": { "type": "object", "required": ["code", "message"], "additionalProperties": false,
                    "properties": {
                        "code": { "enum": CODES, "description": "Stable. Scripts match this, never the message." },
                        "message": { "type": "string", "description": "For people; its wording may change." },
                    } } } },
        },
        "outputs": {
            "filter": { "type": "object", "additionalProperties": false,
                "required": ["format", "lines_in", "lines_out", "dropped_by_rules", "dropped_by_budget", "text"],
                "properties": {
                    "format": { "$ref": "#/$defs/format" },
                    "lines_in": { "$ref": "#/$defs/count", "description": "The lines of the input." },
                    "lines_out": { "$ref": "#/$defs/count", "description": "The lines of text, markers included." },
                    "dropped_by_rules": { "$ref": "#/$defs/count", "description": "Input lines the format's rules dropped." },
                    "dropped_by_budget": { "$ref": "#/$defs/count", "description": "Input lines the budget dropped; each run of them is one marker in text." },
                    "text": { "type": "string", "description": "The condensed output, as the command prints it without --json." },
                } },
            "error": { "$ref": "#/$defs/error" },
        },
    });
    let count = json!({"$ref":"#/$defs/count"});
    document["outputs"]["filter_report"] = json!({
        "type":"object","additionalProperties":false,"required":["result","report"],
        "properties":{"result":document["outputs"]["filter"],"report":{
            "type":"object","additionalProperties":false,
            "required":["budget","source","charged","protected_lines","marker_cost","clipped_lines","lossy","state","full_output"],
            "properties":{"budget":count,"source":{"enum":["flag","environment","default"]},
                "charged":count,"protected_lines":count,"marker_cost":count,
                "clipped_lines":{"type":"array","items":count},"lossy":{"type":"boolean"},
                "state":{"enum":["exact","fits","over_with_failures","over"]},"full_output":{"type":["string","null"]}}
        }}
    });
    document
}
