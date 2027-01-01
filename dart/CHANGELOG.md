# Changelog

## 2.0.0 - 2027-01-01

Breaking format upgrade to **Language Object Notation v2** (`lonFormatVersion = 2`, [spec/lon-v2.md](https://github.com/fluttercandies/lon/blob/main/spec/lon-v2.md)).

- **Braced record-table headers & O(1) LL(2) discrimination.** Record tables now use `[{SCHEMA};ROW;ROW;ROW]` in compact mode and newline-delimited rows without trailing `;` in `--pretty` mode; the parser accepts `;`, line breaks, or `;\n` with horizontal-only intra-row whitespace.
- **Parenthesized nested object tuples.** Uniform non-empty nested objects factor into `addr(city zip)` with matching `(London W1)` row tuples; empty `{}` nested objects stay leaf cells and empty `()` schemas are rejected.
- **Semi-uniform record tables.** Supports common ordered prefixes with per-row trailing `key:value` extensions, keeps heterogeneous/nullable object columns as leaf cells, and applies a trailing object-leaf guardrail before row tails. Canonical encoding selects tables at `N >= 3` rows (decoders accept `N >= 2`).
- **Lexical & array upgrades.** Allows internal `:` and `|` in bare string values (keeping ISO timestamps, URLs, URNs, and pipe tokens unquoted while keys still forbid `:`), quotes standalone `"."`, and space-separates arrays of bare strings, booleans, and `null` (`[true false null]`).
- **Token-optimal `--pretty` mode.** Drops trailing `;` on multiline table rows and keeps compact flat nested objects (`depth >= 1`, `<= 6` members, `<= 100` UTF-8 bytes) inline while expanding root and wider/nested structures.
- **Performance & conformance.** Adds ASCII classification LUT, single-pass bare-token scanning, and zero-waste table inference (up to +31% AOT throughput over v1); validated against `conformance/v2.json` and 20,000 compact + pretty fuzz round trips.

## 1.1.0 - 2026-10-26

- Add optional multi-line rendering: `LonCodec(pretty: true)` and `jsonToLon(..., pretty: true)` place each object member and table row on its own line with two-space-per-depth indentation; `LonCodec(pretty: true).decodeJson` emits standard indented JSON.
- Add `--pretty` to the `lon encode` and `lon decode` CLI commands.
- Add `lon check` to validate that input is well-formed LON: silent exit 0 on success, 65 on invalid input, 66 on file-system errors.
- Fix the CLI to reject a leading UTF-8 byte-order mark instead of silently stripping it, matching codec behavior.
- Improve codec throughput 1.4x-2.9x (AOT, `tool/bench.dart`): replace the per-token regex classifiers with hand-rolled scanners behind an exact non-ASCII folding fallback, add fast paths for printable-ASCII visibility checks, bulk-write unescaped string runs, cache hot parser loops' locals, preallocate decoded arrays, and read CLI input through `BytesBuilder`. Canonical output is byte-for-byte unchanged.
- Add `tool/bench.dart`, a zero-dependency Stopwatch throughput benchmark (small/medium/large payloads, median-of-9 rounds, `dart run` or AOT-compiled).
- Document that `useTables` applies to encoding only, and tighten static analysis lints.
- Expand boundary, limit, and round-trip test coverage.

## 1.0.1 - 2026-08-02

- Add 20,000-case multi-seed structural property tests, exact ordinary-container depth boundaries, dynamic value and record-shape matrices, duplicate-key records, deterministic LON mutations, and exhaustive complex-container truncations.

## 1.0.0 - 2026-08-02

- Publish the canonical Language Object Notation v1 format and Dart codec.
- Add lossless JSON text conversion that preserves member order, duplicate members, string code units, and number lexemes.
- Add JSON-compatible Dart value encoding and decoding.
- Add self-describing array record tables with deterministic compactness selection.
- Add strict ambiguity, Unicode visibility, malformed input, and trailing content checks.
- Add configurable nesting, expansion, input, and output resource limits.
- Add the `lon encode` and `lon decode` command-line interface.
- Add conformance fixtures, JSONTestSuite coverage, generated round trips, and security regression tests.
- Add a reproducible LON, Compact JSON, TOON, YAML, and Pretty JSON token benchmark.
- Replace tagged and counted table headers with the minimal `[SCHEMA;ROW;ROW]` array form; require at least two rows and leaf values, and keep keyed and varying object data explicit for zero-prompt readability.
- Add exhaustive UTF-16 value and member-name coverage, grammar-conflict table-schema cases, strict chunked UTF-8 transport tests, and explicit network framing and embedding rules.
- Gate pushes and pull requests on Dart 3.3 and stable formatting, analysis, tests, and publish validation; run benchmarks on every push and retain SHA-named reports for 30 days.
- Add English and Simplified Chinese documentation and scalable project branding.
