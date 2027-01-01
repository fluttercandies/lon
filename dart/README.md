<h1 align="center">LON</h1>

<p align="center">
  <a href="https://github.com/fluttercandies/lon/blob/main/spec/lon-v2.md">
    <img src="https://github.com/fluttercandies/lon/raw/main/assets/lon-logo.svg" alt="LON — compact, lossless, AI-first object notation" width="640">
  </a>
</p>

<p align="center">
  <a href="https://pub.dev/packages/lon"><img alt="Package version 2.0.0" src="https://img.shields.io/badge/version-2.0.0-8B5CF6?style=flat-square"></a>
  <a href="https://github.com/fluttercandies/lon/blob/main/spec/lon-v2.md"><img alt="LON format v2" src="https://img.shields.io/badge/format-LON_v2-22D3EE?style=flat-square"></a>
  <a href="https://github.com/fluttercandies/lon/blob/main/dart/pubspec.yaml"><img alt="Dart SDK 3.3 or later" src="https://img.shields.io/badge/Dart-%5E3.3.0-0175C2?style=flat-square&amp;logo=dart&amp;logoColor=white"></a>
  <a href="https://github.com/fluttercandies/lon/blob/main/spec/lon-v2.md"><img alt="Lossless JSON" src="https://img.shields.io/badge/JSON-lossless-2EA44F?style=flat-square&amp;logo=json&amp;logoColor=white"></a>
  <a href="https://github.com/fluttercandies/lon/blob/main/benchmark/results/token-efficiency.md"><img alt="o200k benchmark uses LON as baseline" src="https://img.shields.io/badge/o200k-LON_baseline-F59E0B?style=flat-square"></a>
  <a href="https://github.com/fluttercandies/lon"><img alt="GitHub repository" src="https://img.shields.io/badge/source-GitHub-181717?style=flat-square&amp;logo=github&amp;logoColor=white"></a>
</p>

<p align="center">
  <strong>English</strong> · <a href="README.zh-CN.md">简体中文</a>
</p>

Language Object Notation (LON) is a compact, canonical, and lossless text encoding of the JSON data model. It is designed for AI-first data exchange without making humans or models guess types, boundaries, schemas, or omitted structure.

> Package version: `2.0.0` · Format version: `LON v2` · Dart SDK: `^3.3.0`

## Why LON

- **Lossless JSON text conversion.** Preserves object-member order, duplicate members, string code units, and number lexemes.
- **AI-first, not AI-only.** Removes redundant syntax while retaining familiar JSON delimiters and explicit type boundaries.
- **Self-describing tables.** Repeated record keys may be factored into a visible schema followed by semicolon-delimited rows.
- **One canonical encoding.** Different accepted spellings normalize to one deterministic output.
- **No hidden context.** No aliases, key dictionaries, numeric references, external schemas, or model instructions.
- **Resource-bounded.** Parsing, expansion, nesting, input, and output are limited before unsafe allocation or multiplication.

## Quick example

JSON:

```json
{"users":[{"id":1,"name":"Ada"},{"id":2,"name":"Bob"},{"id":3,"name":"Lin"}]}
```

Canonical LON:

```lon
{users:[{id name};1 Ada;2 Bob;3 Lin]}
```

The payload remains self-describing:

- `[` and `]` remain the decoded array boundary.
- `{id name}` is the braced record schema (distinguished from `{id:1}` in O(1) LL(2) lookahead).
- Compact rows are separated by `;`; pretty rows use newlines without trailing `;`.
- Nested uniform objects group into parenthesized tuples (`addr(city zip)` → `(London W1)`), and semi-uniform rows attach optional fields at the tail (`err:{code:500}`).

For small or non-uniform data, LON stays close to JSON:

```json
{"id":7,"name":"Ada","active":true}
```

```lon
{id:7 name:Ada active:true}
```

## Syntax in one minute

### Objects and arrays

Objects retain braces and colons. Whitespace replaces object-member commas:

```lon
{name:Ada age:37 active:true}
```

Arrays retain brackets. Non-empty arrays made entirely of safely bare strings, booleans, or `null` use single spaces:

```lon
[Ada Bob Lin]
[true false true null]
```

All other arrays retain commas so numeric, quoted-string, mixed-type, and nested boundaries remain explicit:

```lon
[1,Ada,true,null]
[[1,2],[3,4]]
[1,{a:b},{a:[1,{b:c}]}]
```

### Deterministic value types

Value classification has one exhaustive precedence order:

1. Exact `null`, `true`, and `false` tokens are JSON literals.
2. Tokens matching JSON number syntax are numbers.
3. Every other permitted bare token is a string.
4. Anything unsafe or ambiguous must use a JSON-quoted string.

LON has no inferred identifier, enum, symbol, date, or custom scalar type. For example, both values below are strings:

```lon
[Ada 2026-08-02]
```

These ambiguous strings remain quoted:

```lon
["01" ".5" "NaN" "undefined" "None" "yes" "off"]
```

Whitespace, structural punctuation, double quotes, backslashes, controls, invisible separators, and lone surrogates also require JSON quoting or escaping. LON does not normalize Unicode case, width, direction, NFC, or NFD.
The same rules apply to object member names and table-schema field names, including empty names and arbitrary JSON string code-unit sequences.

### Self-describing tables

Uniform and semi-uniform record arrays (3+ rows with 2+ leaf prefix fields) use:

```text
[{SCHEMA};ROW;ROW;ROW]
```

Example with a nested tuple schema and row-tail extension:

```lon
[{id name addr(city zip) active};1 Ada (London W1) true;2 Bob (Paris "75001") false note:vip;3 Lin (Tokyo "100") true]
```

Equivalent JSON:

```json
[
  {"id":1,"name":"Ada","addr":{"city":"London","zip":"W1"},"active":true},
  {"id":2,"name":"Bob","addr":{"city":"Paris","zip":"75001"},"active":false,"note":"vip"},
  {"id":3,"name":"Lin","addr":{"city":"Tokyo","zip":"100"},"active":true}
]
```

Decoders accept any table with at least two rows and at least two leaf fields, separated by `;`, newlines, or `;\n`. Canonical encoding selects tables starting at three rows. Keyed objects stay explicit:

```lon
{production:{region:eu-central-1 replicas:6 debug:false} staging:{region:eu-central-1 replicas:2 debug:true}}
```

See the normative [LON v2 specification](https://github.com/fluttercandies/lon/blob/main/spec/lon-v2.md) for the complete grammar and canonical table-selection rules.

## Use from Dart

Install the package from pub.dev:

```sh
dart pub add lon
```

Or add the dependency directly:

```yaml
dependencies:
  lon: ^2.0.0
```

For local development, replace the hosted constraint with `path: /path/to/lon/dart`.

Import the public API:

```dart
import 'package:lon/lon.dart';
```

### Lossless text-to-text API

Use the text API when duplicate object members and exact number lexemes matter:

```dart
const json = '{"value":1e+02,"value":-0,"name":"Ada"}';

final encoded = jsonToLon(json);
final decodedJson = lonToJson(encoded);

print(encoded);     // {value:1e+02 value:-0 name:Ada}
print(decodedJson); // {"value":1e+02,"value":-0,"name":"Ada"}
```

`jsonToLon` accepts strict JSON text and emits canonical LON. `lonToJson` accepts LON and emits compact JSON while preserving member order, duplicate members, and number lexemes.

### Pretty rendering

Pass `pretty: true` to `jsonToLon` or construct `LonCodec(pretty: true)` to render one object member or table row per line, indented two spaces per nesting depth. The multi-line output decodes to the identical value and re-encodes to the identical canonical document:

```dart
print(jsonToLon(
  '{"users":[{"id":1,"name":"Ada"},{"id":2,"name":"Bob"},{"id":3,"name":"Lin"}]}',
  pretty: true,
));
```

```lon
{
  users: [
    {id name}
    1 Ada
    2 Bob
    3 Lin
  ]
}
```

The same flag produces standard two-space-indented JSON from `LonCodec(pretty: true).decodeJson`.

### Dart value API

Use the default codec for ordinary JSON-compatible Dart values:

```dart
final encoded = lon.encode({
  'name': 'Ada',
  'roles': ['admin', 'editor'],
  'active': true,
});

final value = lon.decode(encoded);
```

The Dart value API follows normal Dart/JSON map behavior: duplicate keys cannot be represented, and decoding duplicate members keeps the last value. Use the text-to-text API when those distinctions matter.

### Custom limits

```dart
const codec = LonCodec(
  useTables: true,
  maxDepth: 128,
  maxExpandedElements: 100000,
  maxInputCodeUnits: 8 * 1024 * 1024,
  maxOutputCodeUnits: 8 * 1024 * 1024,
);
```

Default limits:

| Limit | Default |
|---|---:|
| Container nesting depth | 512 |
| Parsed or expanded elements | 1,000,000 |
| Table schema fields | 1,000,000, through the element limit |
| Input UTF-16 code units | 67,108,864 |
| Output UTF-16 code units | 67,108,864 |

Text parse and limit failures throw `FormatException`. Invalid negative codec limits throw `RangeError`. Dart value encoding rejects unsupported, cyclic, non-finite, or over-budget values with argument errors rather than returning a partial document.

## Command line

From the `dart/` directory of this repository:

```sh
dart pub get
dart run bin/lon.dart encode input.json
dart run bin/lon.dart decode input.lon
dart run bin/lon.dart check input.lon
```

Standard input is used when no file is supplied:

```sh
printf '%s' '{"name":"Ada","active":true}' | dart run bin/lon.dart encode
printf '%s' '{name:Ada active:true}' | dart run bin/lon.dart decode
printf '%s' '{name:Ada active:true}' | dart run bin/lon.dart check
```

`check` validates that the input is well-formed LON and writes nothing to stdout: exit 0 means valid.

Pass `--pretty` to render multi-line LON (encode) or two-space-indented JSON (decode):

```sh
printf '%s' '{"users":[{"id":1,"name":"Ada"},{"id":2,"name":"Bob"}]}' | dart run bin/lon.dart encode --pretty
```

Install the executable from pub.dev:

```sh
dart pub global activate lon
lon encode input.json
lon decode input.lon
lon check input.lon
```

To activate a local checkout instead, run `dart pub global activate --source path .`.

CLI behavior:

| Exit code | Meaning |
|---:|---|
| 0 | Success; for `check`, the input is valid LON |
| 64 | Invalid command or argument count |
| 65 | Invalid JSON/LON, invalid UTF-8, BOM-prefixed input, or input limit exceeded |
| 66 | File-system failure |

The CLI caps streamed UTF-8 input at 67,108,864 bytes and does not echo untrusted input in diagnostics.

### UTF-8 and network transport

Encode one complete LON document as strict UTF-8 without a BOM, and reject malformed UTF-8 instead of replacement-decoding it:

```dart
import 'dart:convert';

final body = utf8.encode(lon.encode(value));
final received = lon.decode(utf8.decode(body, allowMalformed: false));
```

For HTTP or another byte-preserving protocol, send LON in the message body with an explicit content length or frame boundary. This package does not register a media type; use `application/octet-stream` when byte identity matters, or `text/plain; charset=utf-8` only when intermediaries will not normalize or transcode the body.

Canonical LON contains no raw C0/C1 controls, CR, LF, Unicode line separators, BOM, or visibility-sensitive code points from string data; those are visible JSON escapes. The CLI adds one final LF after its complete document. LON is not an HTTP-header, URL, HTML, JavaScript, shell, or SQL escaping format, so apply the destination context's encoding rather than embedding untrusted LON directly.

## Token benchmark

The reproducible benchmark compares LON, Compact JSON, TOON 4.1.0, YAML 2.9.0, and Pretty JSON across 27 deterministic small, medium, and large scenarios. Every payload must decode to the original JSON value before it is counted.

`o200k_base`, with LON as the comparison baseline:

| Scope | LON | Compact JSON | TOON | YAML | Pretty JSON |
|---|---:|---:|---:|---:|---:|
| Small, 14 cases | **156** | 193 (+23.7%) | 186 (+19.2%) | 202 (+29.5%) | 347 (+122.4%) |
| Medium, 8 cases | **3,695** | 5,516 (+49.3%) | 5,119 (+38.5%) | 7,526 (+103.7%) | 9,146 (+147.5%) |
| Large, 5 cases | **67,401** | 107,636 (+59.7%) | 104,247 (+54.7%) | 134,543 (+99.6%) | 168,891 (+150.6%) |
| All, 27 cases | **71,252** | 113,345 (+59.1%) | 109,552 (+53.8%) | 142,271 (+99.7%) | 178,384 (+150.4%) |

A positive percentage means that format consumes more tokens than LON. LON is not forced to win every tiny payload: the report retains per-case ties and cases where TOON or YAML is smaller.

Reproduce the benchmark:

```sh
cd benchmark
bun install --frozen-lockfile
bun run benchmark
```

Outputs:

- [Human-readable benchmark report](https://github.com/fluttercandies/lon/blob/main/benchmark/results/token-efficiency.md)
- [Machine-readable benchmark results](https://github.com/fluttercandies/lon/blob/main/benchmark/results/token-efficiency.json)

Token count is not a model-comprehension score. The benchmark measures payload cost; semantic round-trip validation and the serialized examples provide the objective correctness and inspectability checks.

## Throughput

`tool/bench.dart` measures Dart codec throughput (AOT `dart compile exe`, median of 9 rounds) over three deterministic payloads: small (~100 B document), medium (~10 KB uniform record table, 100 rows x 6 fields), and large (~1 MB mixed: records, nesting, string-dense, and numeric arrays).

| Operation | small MB/s | medium MB/s | large MB/s |
|---|---:|---:|---:|
| `jsonToLon` | 42 | 79 | 87 |
| `lonToJson` | 28 | 25 | 72 |
| `lon.decode` | 67 | 74 | 161 |
| `lon.encode` | 35 | 42 | 93 |

Throughput is reported against each operation's input size (`lon.encode` against its encoded output). Reproduce with `dart run tool/bench.dart`, or `dart compile exe tool/bench.dart` for the stable AOT numbers above.

## Correctness and conformance

For valid JSON text `J`:

```text
lonToJson(jsonToLon(J))
```

produces compact JSON with the same JSON value, member order, duplicate members, string code units, and number lexemes. JSON whitespace and equivalent escape spellings are canonicalized.

For canonical LON `L`:

```text
jsonToLon(lonToJson(L)) == L
```

Run the quality gates:

```sh
dart analyze
dart test
```

The suite includes:

- [LON v2 conformance cases](https://github.com/fluttercandies/lon/blob/main/conformance/v2.json)
- deterministic generated round trips
- JSONTestSuite valid, invalid, and implementation-defined inputs
- Unicode and surrogate round trips
- malformed and truncated table rejection
- nesting, schema, expansion, input, and output limits
- CLI diagnostic safety

## Project layout

This package is the `dart/` directory of the LON monorepo; paths prefixed with `../` refer to repository-level assets.

| Path | Purpose |
|---|---|
| `lib/` | Public Dart package and codec implementation |
| `bin/lon.dart` | `lon encode` / `lon decode` / `lon check` CLI |
| `../assets/` | Scalable LON logo and standalone mark |
| `example/` | Runnable package example |
| `../spec/lon-v2.md` | Normative format specification |
| `../conformance/v2.json` | Cross-implementation conformance fixtures |
| `../benchmark/` | Reproducible multi-format token benchmark |
| `../.github/workflows/benchmark.yml` | Push-triggered benchmark CI |
| `test/` | Unit, round-trip, security, and JSON conformance tests |
| `CHANGELOG.md` | Versioned release notes |
| `LICENSE` | BSD 3-Clause license |

## Design boundary

LON encodes the JSON data model. It does not add comments, timestamps, binary blobs, references, arbitrary object types, or inferred application schemas. Keeping that boundary is what makes canonical round trips and unambiguous AI/human interpretation enforceable.

## License

LON is available under the [BSD 3-Clause License](LICENSE).
