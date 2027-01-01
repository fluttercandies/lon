# Changelog

## 2.0.0 - 2027-01-01

Breaking format upgrade to **Language Object Notation v2** (`LON_FORMAT_VERSION = 2`, [spec/lon-v2.md](https://github.com/fluttercandies/lon/blob/main/spec/lon-v2.md)), aligned with the Dart 2.0.0 reference codec.

- **Braced record-table headers & O(1) LL(2) discrimination.** Record tables now use `[{SCHEMA};ROW;ROW;ROW]` in compact mode and newline-delimited rows without trailing `;` in `--pretty` mode; the parser accepts `;`, line breaks, or `;\n` with horizontal-only intra-row whitespace.
- **Parenthesized nested object tuples.** Uniform non-empty nested objects factor into `addr(city zip)` with matching `(London W1)` row tuples; empty `{}` nested objects stay leaf cells and empty `()` schemas are rejected.
- **Semi-uniform record tables.** Supports common ordered prefixes with per-row trailing `key:value` extensions, keeps heterogeneous/nullable object columns as leaf cells, and applies a trailing object-leaf guardrail before row tails. Canonical encoding selects tables at `N >= 3` rows (decoders accept `N >= 2`).
- **Lexical & array upgrades.** Allows internal `:` and `|` in bare string values (keeping ISO timestamps, URLs, URNs, and pipe tokens unquoted while keys still forbid `:`), quotes standalone `"."`, and space-separates arrays of bare strings, booleans, and `null` (`[true false null]`).
- **Token-optimal `--pretty` mode.** Drops trailing `;` on multiline table rows and keeps compact flat nested objects (`depth >= 1`, `<= 6` members, `<= 100` UTF-8 bytes) inline while expanding root and wider/nested structures.
- **Performance & parity.** Adds a 256-byte ASCII classification LUT, length-dispatched reserved-token checks, zero-copy borrowed `Schema<'a>` keys, exact-size ASCII string parsing, and single-pass bare-token scanning (~290 MiB/s `json_to_lon`, ~238 MiB/s `lon_to_json` on large payloads); validated against `conformance/v2.json` and Dart differential parity across compact, pretty, and decode paths.

## 0.1.0 - 2026-10-26

First release of the Rust implementation of the canonical Language Object Notation v1 format.

- Add lossless JSON text conversion: `json_to_lon` accepts strict JSON text and emits canonical LON; `lon_to_json` emits compact JSON while preserving member order, duplicate members, string code units (including escaped lone surrogates), and number lexemes.
- Add a `serde_json::Value` convenience layer via `LonCodec::encode`/`LonCodec::decode`, built on serde_json's `preserve_order` feature.
- Add direct serde integration: `lon::to_string`, `lon::to_string_pretty`, and `lon::from_str` serialize any `Serialize` type to canonical LON (record tables included) and deserialize any `DeserializeOwned` type back, with `LonCodec::to_string`/`LonCodec::from_str` for custom limits; all entry points budget object graphs identically (one expanded element per member).
- Add optional multi-line rendering: `LonCodec::pretty(true)` places each object member and table row on its own line with two-space-per-depth indentation and makes `lon_to_json` emit standard indented JSON.
- Add the `lon` command-line binary with `lon encode`, `lon decode`, and `lon check` subcommands, a `--pretty` flag on `encode`/`decode`, and sysexits-style exit codes: 64 for usage errors, 65 for invalid input (including malformed UTF-8 and limit breaches), 66 for file-system errors. Diagnostics never include untrusted source text.
- Add configurable nesting, expansion, input, and output resource limits through `LonCodec` builder methods; the table compactness gate uses saturating arithmetic so cost comparison stays safe on 32-bit targets.
- Deliver 1.3x-3.4x headroom throughput through ASCII bulk scanning in the parsers, allocation-free reserved-token and bare-string checks, widened-run string construction, and pre-sized byte-oriented writers, with byte-identical output.
- Validate against the shared LON v1 conformance fixtures, ports of the Dart reference test suite, and a differential harness that asserts byte-identical behavior with the Dart codec.
