# LON Multi-format Token Efficiency Benchmark

## Scope

This report compares the serialized payloads of the same JSON data in LON, TOON, YAML, Compact JSON, and Pretty JSON. Before token counting, every payload is decoded and checked for deep equality with the original JSON value. The benchmark fails instead of reporting a result if any format changes a type or structure.

Token count does not measure model comprehension. This report measures payload cost and includes small examples for human inspection. Code fences, format instructions, prompts, and transport-protocol overhead are excluded.

## Measured highlights

- Small JSON covers 14 scenarios and 548 Compact JSON UTF-8 input bytes: LON 156 tokens (baseline), Compact JSON 193 (+23.7%), TOON 186 (+19.2%), and YAML 202 (+29.5%).
- LON has the lowest token count, including ties, in 11/14 small scenarios. LON is not guaranteed to win on tiny objects; inspect the per-scenario results.
- Across all 27 scenarios, LON uses 71252 tokens (baseline), Compact JSON 113345 (+59.1%), TOON 109552 (+53.8%), and YAML 142271 (+99.7%).
- Every number is measured after a semantic round trip; lower is more token-efficient.

## Reproduce

Dart SDK and Bun are required. Dependency versions are fixed by `benchmark/bun.lock`.

```sh
cd benchmark
bun install --frozen-lockfile
bun run benchmark
```

The command overwrites `benchmark/results/token-efficiency.json` and `benchmark/results/token-efficiency.md`.

## Versions and methodology

- LON 2.0.0, syntax v2, canonical encoder/decoder from this repository
- TOON 4.1.0, default encoder/decoder
- YAML 2.9.0, default stringify/parse
- Compact JSON: `JSON.stringify`
- Pretty JSON: `JSON.stringify(value, null, 2)`
- Tokenizer: gpt-tokenizer 3.4.0 with `o200k_base` and `cl100k_base`
- Runtime: Bun 1.3.14; Dart SDK version: 3.13.7 (stable) (Thu Oct 22 14:28:57 2026 -0700) on "macos_arm64"
- Every format has one trailing serializer line break removed; internal payload whitespace is unchanged
- Scenarios are generated deterministically without random, time-based, or network data
- Small scenarios cover primitives, empty containers, single fields, mixed types, ambiguous strings, two- and three-row tables, nesting, non-uniform structures, Unicode, and escapes
- Medium and large scenarios cover uniform records, nested orders, keyed maps, semi-uniform logs, configuration, string lists, numeric matrices, and time-series metrics

## o200k_base summary

Parenthesized values show token change relative to LON. Positive values use more tokens; negative values use fewer.

| Scope | Scenarios | LON | Compact JSON | TOON | YAML | Pretty JSON |
|---|---:|---:|---:|---:|---:|---:|
| Small | 14 | 156 | 193 (+23.7%) | 186 (+19.2%) | 202 (+29.5%) | 347 (+122.4%) |
| Medium | 8 | 3,695 | 5,516 (+49.3%) | 5,119 (+38.5%) | 7,526 (+103.7%) | 9,146 (+147.5%) |
| Large | 5 | 67,401 | 107,636 (+59.7%) | 104,247 (+54.7%) | 134,543 (+99.6%) | 168,891 (+150.6%) |
| All | 27 | 71,252 | 113,345 (+59.1%) | 109,552 (+53.8%) | 142,271 (+99.7%) | 178,384 (+150.4%) |

## cl100k_base summary

| Scope | Scenarios | LON | Compact JSON | TOON | YAML | Pretty JSON |
|---|---:|---:|---:|---:|---:|---:|
| Small | 14 | 163 | 195 (+19.6%) | 192 (+17.8%) | 208 (+27.6%) | 353 (+116.6%) |
| Medium | 8 | 3,670 | 5,361 (+46.1%) | 5,056 (+37.8%) | 7,445 (+102.9%) | 9,064 (+147.0%) |
| Large | 5 | 66,897 | 103,033 (+54.0%) | 102,046 (+52.5%) | 131,843 (+97.1%) | 166,191 (+148.4%) |
| All | 27 | 70,730 | 108,589 (+53.5%) | 107,294 (+51.7%) | 139,496 (+97.2%) | 175,608 (+148.3%) |

## Small JSON: per-scenario o200k_base

| Scenario | JSON bytes | LON | Compact JSON | TOON | YAML | Pretty JSON | Fewest tokens |
|---|---:|---:|---:|---:|---:|---:|---|
| Null root | 4 | 1 | 1 | 1 | 1 | 1 | LON / Compact JSON / TOON / YAML / Pretty JSON |
| Short string root | 5 | 1 | 3 (+200.0%) | 1 | 1 | 3 (+200.0%) | LON / TOON / YAML |
| Empty object and array | 24 | 6 | 8 (+33.3%) | 5 (−16.7%) | 6 | 12 (+100.0%) | TOON |
| Single-field object | 11 | 4 | 5 (+25.0%) | 3 (−25.0%) | 3 (−25.0%) | 8 (+100.0%) | TOON / YAML |
| Flat mixed-type object | 35 | 9 | 13 (+44.4%) | 12 (+33.3%) | 12 (+33.3%) | 22 (+144.4%) | LON |
| Ambiguous strings | 76 | 24 | 26 (+8.3%) | 29 (+20.8%) | 27 (+12.5%) | 39 (+62.5%) | LON |
| Safe short-string array | 22 | 5 | 7 (+40.0%) | 8 (+60.0%) | 8 (+60.0%) | 14 (+180.0%) | LON |
| Mixed scalar array | 19 | 7 | 8 (+14.3%) | 9 (+28.6%) | 12 (+71.4%) | 16 (+128.6%) | LON |
| Two uniform short records | 55 | 19 | 21 (+10.5%) | 19 | 25 (+31.6%) | 45 (+136.8%) | LON / TOON |
| Three uniform short records | 77 | 16 | 29 (+81.3%) | 25 (+56.3%) | 37 (+131.3%) | 63 (+293.8%) | LON |
| Small nested object | 57 | 15 | 19 (+26.7%) | 20 (+33.3%) | 22 (+46.7%) | 38 (+153.3%) | LON |
| Non-uniform record array | 25 | 9 | 11 (+22.2%) | 15 (+66.7%) | 10 (+11.1%) | 24 (+166.7%) | LON |
| Multilingual text and emoji | 69 | 15 | 17 (+13.3%) | 12 (−20.0%) | 12 (−20.0%) | 27 (+80.0%) | TOON / YAML |
| Newline and structural characters | 69 | 25 | 25 | 27 (+8.0%) | 26 (+4.0%) | 35 (+40.0%) | LON / Compact JSON |

## Medium JSON: per-scenario o200k_base

| Scenario | JSON bytes | LON | Compact JSON | TOON | YAML | Pretty JSON | Fewest tokens |
|---|---:|---:|---:|---:|---:|---:|---|
| 10 uniform user records | 1038 | 172 | 306 (+77.9%) | 195 (+13.4%) | 392 (+127.9%) | 520 (+202.3%) | LON |
| 50 uniform user records | 5210 | 815 | 1,509 (+85.2%) | 918 (+12.6%) | 1,955 (+139.9%) | 2,563 (+214.5%) | LON |
| 10 nested orders | 2866 | 689 | 979 (+42.1%) | 1,060 (+53.8%) | 1,224 (+77.6%) | 1,637 (+137.6%) | LON |
| 20 keyed configuration entries | 1733 | 484 | 603 (+24.6%) | 415 (−14.3%) | 701 (+44.8%) | 909 (+87.8%) | TOON |
| 25 semi-uniform event records | 3335 | 664 | 1,113 (+67.6%) | 1,392 (+109.6%) | 1,390 (+109.3%) | 1,669 (+151.4%) | LON |
| Deep application configuration | 712 | 163 | 197 (+20.9%) | 213 (+30.7%) | 242 (+48.5%) | 350 (+114.7%) | LON |
| 100-item string list | 902 | 304 | 404 (+32.9%) | 403 (+32.6%) | 601 (+97.7%) | 609 (+100.3%) | LON |
| 20 x 10 numeric matrix | 742 | 404 | 405 (+0.2%) | 523 (+29.5%) | 1,021 (+152.7%) | 889 (+120.0%) | LON |

## Large JSON: per-scenario o200k_base

| Scenario | JSON bytes | LON | Compact JSON | TOON | YAML | Pretty JSON | Fewest tokens |
|---|---:|---:|---:|---:|---:|---:|---|
| 500 uniform user records | 52952 | 8,052 | 15,046 (+86.9%) | 9,055 (+12.5%) | 19,542 (+142.7%) | 25,550 (+217.3%) | LON |
| 200 nested orders | 57779 | 13,339 | 19,485 (+46.1%) | 20,990 (+57.4%) | 24,574 (+84.2%) | 32,873 (+146.4%) | LON |
| 500 keyed configuration entries | 43091 | 12,004 | 15,003 (+25.0%) | 10,015 (−16.6%) | 17,501 (+45.8%) | 22,509 (+87.5%) | TOON |
| 1,000 semi-uniform event records | 131990 | 25,607 | 43,870 (+71.3%) | 55,051 (+115.0%) | 55,048 (+115.0%) | 65,693 (+156.5%) | LON |
| 365 days of uniform analytics metrics | 36804 | 8,399 | 14,232 (+69.4%) | 9,136 (+8.8%) | 17,878 (+112.9%) | 22,266 (+165.1%) | LON |

## UTF-8 byte summary

| Scope | LON | Compact JSON | TOON | YAML | Pretty JSON |
|---|---:|---:|---:|---:|---:|
| Small | 422 | 548 (+29.9%) | 441 (+4.5%) | 496 (+17.5%) | 849 (+101.2%) |
| Medium | 9,801 | 16,538 (+68.7%) | 12,736 (+29.9%) | 19,602 (+100.0%) | 27,405 (+179.6%) |
| Large | 162,125 | 322,616 (+99.0%) | 261,292 (+61.2%) | 360,198 (+122.2%) | 503,845 (+210.8%) |
| All | 172,348 | 339,702 (+97.1%) | 274,469 (+59.3%) | 380,296 (+120.7%) | 532,099 (+208.7%) |

## Fewest-token scenario counts

Ties count for every winning format, so the total can exceed 27.

| Format | o200k_base fewest-token scenarios | cl100k_base fewest-token scenarios |
|---|---:|---:|
| LON | 22 | 22 |
| Compact JSON | 2 | 2 |
| TOON | 8 | 8 |
| YAML | 4 | 4 |
| Pretty JSON | 1 | 1 |

## Small payload examples

### Flat mixed-type object

**LON**

```lon
{id:7 name:Ada active:true}
```

**Compact JSON**

```json
{"id":7,"name":"Ada","active":true}
```

**TOON**

```toon
id: 7
name: Ada
active: true
```

**YAML**

```yaml
id: 7
name: Ada
active: true
```

**Pretty JSON**

```json
{
  "id": 7,
  "name": "Ada",
  "active": true
}
```

### Ambiguous strings

**LON**

```lon
{code:"01" word:"null" date:2026-08-02 url:https://lon.dev/docs}
```

**Compact JSON**

```json
{"code":"01","word":"null","date":"2026-08-02","url":"https://lon.dev/docs"}
```

**TOON**

```toon
code: "01"
word: "null"
date: 2026-08-02
url: "https://lon.dev/docs"
```

**YAML**

```yaml
code: "01"
word: "null"
date: 2026-08-02
url: https://lon.dev/docs
```

**Pretty JSON**

```json
{
  "code": "01",
  "word": "null",
  "date": "2026-08-02",
  "url": "https://lon.dev/docs"
}
```

### Three uniform short records

**LON**

```lon
{users:[{id name};1 Ada;2 Bob;3 Lin]}
```

**Compact JSON**

```json
{"users":[{"id":1,"name":"Ada"},{"id":2,"name":"Bob"},{"id":3,"name":"Lin"}]}
```

**TOON**

```toon
users[3]{id,name}:
  1,Ada
  2,Bob
  3,Lin
```

**YAML**

```yaml
users:
  - id: 1
    name: Ada
  - id: 2
    name: Bob
  - id: 3
    name: Lin
```

**Pretty JSON**

```json
{
  "users": [
    {
      "id": 1,
      "name": "Ada"
    },
    {
      "id": 2,
      "name": "Bob"
    },
    {
      "id": 3,
      "name": "Lin"
    }
  ]
}
```

### Small nested object

**LON**

```lon
{user:{id:1 name:Ada} roles:[admin editor]}
```

**Compact JSON**

```json
{"user":{"id":1,"name":"Ada"},"roles":["admin","editor"]}
```

**TOON**

```toon
user:
  id: 1
  name: Ada
roles[2]: admin,editor
```

**YAML**

```yaml
user:
  id: 1
  name: Ada
roles:
  - admin
  - editor
```

**Pretty JSON**

```json
{
  "user": {
    "id": 1,
    "name": "Ada"
  },
  "roles": [
    "admin",
    "editor"
  ]
}
```

## Fairness boundaries

- YAML, TOON, and LON use the default text encoder from each pinned version; the outputs are not hand-optimized examples.
- Pretty JSON is a readability reference, not a different data model.
- CSV is excluded because it only represents flat tables and loses JSON scalar types without an external schema, which fails this benchmark's unambiguous round-trip requirement.
- XML is excluded because it has no unique, schema-free mapping for JSON arrays, nulls, numbers, and booleans. Any custom mapping would add schema overhead or implicit rules to the comparison.
- MessagePack and CBOR are binary formats. Counting language-model tokens after base64 encoding is not equivalent to comparing native text formats.
- Totals directly sum payload tokens across scenarios, so large inputs dominate the All row. Inspect both the per-scenario small table and grouped summaries.
