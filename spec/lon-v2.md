# Language Object Notation v2

Language Object Notation (LON) is a lossless encoding of the JSON data model. Its compact and pretty forms are designed to remain immediately recognizable to both humans and AI models without a format primer: JSON braces, brackets, colons, strings, numbers, and literals keep their ordinary meaning. LON removes unnecessary quotes and commas, then uses braced self-describing table headers to factor repeated record keys with minimal token overhead.

## Design order

1. Preserve the complete JSON value without inference.
2. Make the value zero-shot understandable from the payload alone.
3. Minimize real multi-tokenizer token cost across both single-line (`compact`) and multi-line (`pretty`) renderings.
4. Keep both renderings clean and legible to humans.

LON uses no aliases, key dictionaries, numeric references, hidden schemas, omit sigils, or model instructions.

## General values

Whitespace separates object fields, bare-scalar array items, schema fields, and table cells. A canonical array uses single spaces only when non-empty and every element is `null`, `true`, `false`, or a safely bare string. All other arrays use compact JSON commas, keeping numeric, quoted-string, mixed-type, and container boundaries visually explicit. A decoder accepts either separator, but canonical output never mixes them within one array.

JSON literals and number syntax are unchanged. A string is bare only when it cannot be confused with a literal, number, or structural token. Numeric-looking strings such as `"01"`, `".5"`, `"1e"`, and `"0x10"` remain quoted. JSON-adjacent literals and standalone punctuation tokens (`"NaN"`, `"undefined"`, `"None"`, `"nil"`, `"yes"`, `"no"`, `"on"`, `"off"`, `"y"`, `"n"`, `"~"`, and standalone `"."`) also remain quoted so a reader cannot silently change their type or drop them.

Value classification has one exhaustive precedence order: exact `null`, `true`, and `false` tokens are literals; tokens matching JSON number syntax are numbers; every other permitted bare token is a string. LON has no identifier, symbol, enum, date, or other inferred scalar type.

Empty strings, strings containing whitespace, structural punctuation (`(`, `)`, `,`, `;`, `[`, `]`, `{`, `}`), double quotes, backslashes, controls, or invisible separators use JSON quotes and escapes. An ASCII apostrophe (`'`) or ASCII colon (`:`) may remain bare inside a string value only at non-edge positions (never first or last), keeping contractions, names, ISO timestamps (`2026-08-02T12:30:00Z`), URLs (`https://lon.dev/docs`), URNs, and pipe-delimited tokens (`a|b`) unquoted without colliding with delimiters or key syntax. Object keys and table-schema field names forbid `:` at every position (keys containing `:` remain quoted).

Unicode text and valid surrogate pairs are preserved; C0/C1 controls, line separators, zero-width spaces, word joiners, and byte-order marks are emitted as visible escapes. A LON decoder requires visibility-sensitive characters and lone surrogates to use escapes even inside quoted strings.

The complete JSON string domain is valid in both values and object member names, including empty names and escaped lone surrogate code units. Object and schema-key context determines that a parsed token is a name, so numeric- or literal-looking names cannot change the value type. The same visibility and preservation rules apply to ordinary object keys, nested keys, and table-schema field names.

Serialized LON is UTF-8 and is independent of any programming language's native string representation. Text from Latin, CJK, Cyrillic, Greek, Arabic, Hebrew, Indic, Southeast Asian, African, and historic scripts follows the same rules. An encoder performs no NFC, NFD, case, width, or direction normalization: code points and UTF-16 surrogate escapes retain their exact JSON meaning. Directional controls are escaped visibly without altering the logical text.

Objects retain braces and colons:

```lon
{name:Ada age:37 active:true url:https://lon.dev/docs}
```

Arrays retain brackets:

```lon
[Ada Bob Lin]
[true false true null]
[[1,2],[3,4]]
```

These are equivalent to:

```json
{"name":"Ada","age":37,"active":true,"url":"https://lon.dev/docs"}
["Ada","Bob","Lin"]
[true,false,true,null]
[[1,2],[3,4]]
```

### Dynamic arrays

Mixed and non-uniform arrays keep every value's ordinary delimiters and do not infer a shared schema:

```lon
[1,{a:b},{a:[1,{b:c}]}]
```

This is exactly `[1,{"a":"b"},{"a":[1,{"b":"c"}]}]`. Commas make heterogeneous boundaries immediately recognizable while bare keys and safe bare strings retain the token savings.

Empty containers remain `{}` and `[]`. Object member order and duplicate keys are retained by text-to-text conversion.

## Self-describing record tables

A record table uses an explicit braced schema header immediately inside `[ ... ]`:

- Single-line (`compact`): `[{SCHEMA};ROW;ROW;ROW]`
- Multi-line (`pretty`):

```lon
[
  {SCHEMA}
  ROW
  ROW
  ROW
]
```

Example:

```lon
[{id name addr(city zip) active};1 Ada (London W1) true;2 Bob (Paris "75001") false;3 Lin (Tokyo "100") true]
```

Multi-line (`pretty`) equivalent:

```lon
[
  {id name addr(city zip) active}
  1 Ada (London W1) true
  2 Bob (Paris "75001") false
  3 Lin (Tokyo "100") true
]
```

Equivalent JSON:

```json
[
  {"id":1,"name":"Ada","addr":{"city":"London","zip":"W1"},"active":true},
  {"id":2,"name":"Bob","addr":{"city":"Paris","zip":"75001"},"active":false},
  {"id":3,"name":"Lin","addr":{"city":"Tokyo","zip":"100"},"active":true}
]
```

### LL(2) table discrimination

When an array opens with `[` followed by optional whitespace and `{`, the parser inspects the token immediately following `{`:

- If `}` appears immediately (empty `{}`), or the first key (bare or quoted) is followed by optional whitespace and `:`, the array is an **ordinary array** whose first element is an object (`[{k:v},...]`).
- Otherwise (the first key is followed by whitespace and another key, or immediately by `(` for a nested tuple schema), the array is a **record table** whose braced schema header is `{SCHEMA}`.

Because object keys forbid unquoted `:` and table headers require at least two leaf value fields (never followed by `:`), the two forms are strictly disjoint in O(1) lookahead without scanning past the first key.

### Row separators and intra-row whitespace

- Within a table, the schema header `{SCHEMA}` and subsequent rows are separated by `;`, a LON line break (`\n`, `\r`, `\v`, `\f`, U+0085, U+2028, U+2029), or `;` followed by whitespace/line breaks. Trailing `;` before `]` and empty rows (`;;`) are rejected.
- Within a single table row (including inside nested tuple parentheses and trailing `k:v` extensions), cells and tail pairs are separated by **horizontal whitespace only** (not line breaks), so a truncated row never silently consumes values from the following line.
- A decoder accepts any table with at least two rows and at least two leaf value fields in `{SCHEMA}`, whether rows are separated by `;`, line breaks, or `;\n`.

### Nested object tuples

Uniform non-empty nested objects are factored with parenthesized nested schemas and matching parenthesized row tuples:

- Schema: `customer(id name tier)` (recursive: `addr(city geo(lat lng))`)
- Row cell: `(1 "Ada Lovelace" pro)` (recursive: `(London (51.5 -0.1))`)

Empty nested objects (`{}`) are not factored into empty `()` tuples; they remain ordinary leaf cells (`{}`). A decoder rejects empty `()` nested schemas.

### Semi-uniform tables (heterogeneous cells & row-tail extensions)

Real-world record arrays often share a common ordered prefix while differing on optional trailing fields or heterogeneous object cells:

1. **Common ordered prefix + row-tail `k:v` extensions**: Every row supplies the positional cells declared in `{SCHEMA}` first, optionally followed on the same line by one or more space-separated `key:value` members in exact order:

```lon
[
  {ts level status}
  2026-08-01T00:00:00Z info 200
  2026-08-01T00:01:00Z error 500 err:{code:timeout retry:true}
  2026-08-01T00:02:00Z warn 404 note:missing
]
```

Because optional fields are omitted from `{SCHEMA}` and appear only on rows that carry them, omitted fields are never confused with explicit `null` (`err:null` vs absent), and member order and duplicate keys are preserved losslessly.

2. **Heterogeneous or nullable object cells**: When a prefix column holds objects of varying shapes or mixes objects with non-objects (such as `null` and `{code:500}`), the column stays in `{SCHEMA}` as an unfactored leaf cell rather than aborting the outer table:

```lon
[{id payload};1 null;2 {a:b};3 {x:[1,{b:c}]}]
```

3. **Trailing object-leaf guardrail**: When any row carries row-tail `k:v` extensions, the canonical encoder pops any trailing unfactored column that contains object values back into row-tail `k:v` so an explicit `{...}` cell never sits directly before row-tail `k:v` pairs.

### Non-table structures

Keyed objects remain ordinary objects, preserving familiar `key:value` ownership:

```lon
{production:{region:eu-central-1 replicas:6 debug:false} staging:{region:eu-central-1 replicas:2 debug:true}}
```

There is deliberately no declared row count. This removes metadata that zero-prompt readers may mistake for a value and saves its tokens. Complete-row deletion cannot be detected by the notation alone; transports that require omission detection must provide a byte length, checksum, or authenticated envelope. Structural truncation, missing cells, stray positional cells, and malformed separators remain detectable.

## Compact and pretty renderings

Canonical LON (`compact`) is always a single line.

Multi-line LON (`pretty`) is a deterministic, idempotent display form that decodes to the identical value and re-encodes to the identical canonical document:

- Indentation uses two spaces per container nesting depth.
- Root objects (`depth == 0`) with members always render one `key: value` member per line.
- Nested flat objects (`depth >= 1`) with 1 to 6 members stay on one line (`{k1:v1 k2:v2}`) when every value is a scalar, an empty container (`[]`, `{}`), or a flat scalar-only array of at most 6 items, and the entire inline UTF-8 encoding is at most 100 bytes; otherwise they expand across lines with `key: value`.
- Multiline record tables render `{SCHEMA}` on the first line followed by one row per line without trailing `;`. Nested tables inside a table row stay inline using `;`.
- Scalar-only arrays and empty containers stay on one line; container-valued ordinary arrays render one element per line with commas terminating all but the last element.

## Canonical encoding rules

A canonical encoder:

- emits ordinary arrays and objects with JSON delimiters;
- uses single spaces for non-empty arrays consisting solely of `null`, `true`, `false`, and safely bare strings, otherwise compact commas;
- omits only those string quotes whose removal cannot change type, structure, or likely model interpretation;
- considers `[{SCHEMA};ROW;...]` only for **three or more** array records (`N >= 3`) whose common ordered key prefix (after applying the trailing object-leaf guardrail when row tails exist) yields at least two leaf values (`valueCount >= 2`), and only when the prefix table structural UTF-8 byte cost is no greater than the ordinary object array form;
- recursively factors only uniform non-empty nested objects into `key(sub1 sub2)` tuples;
- keeps heterogeneous/nullable object columns as leaf cells and trailing per-row keys as row-tail `key:value` members;
- leaves keyed objects, 1- and 2-row record arrays, single-value records, and records without a qualifying common prefix in ordinary explicit form.

The table compactness gate is deterministic and tokenizer-independent. Let `S` be the emitted schema's UTF-8 byte length, `R` one row's prefix structural UTF-8 byte length (intra-row cell spaces plus nested tuple parentheses and their internal spaces), and `O` one ordinary record's prefix structural UTF-8 byte length (braces, keys, colons, spaces, and recursively nested object structure). For `N >= 3` rows, common leaf values and row-tail `k:v` members cancel identically from both sides:

- Table prefix structural bytes: `4 + S + N * (1 + R)`
- Ordinary array prefix structural bytes: `(N + 1) + N * O`

The canonical encoder selects the table form only when `tableBytes <= ordinaryBytes`.

A decoder rejects malformed numbers, ambiguous or structurally unsafe bare strings and keys, unescaped visibility-sensitive code points, missing separators, invalid escapes, empty nested schemas `()`, tables with fewer than two leaf values or fewer than two rows, line breaks inside a table row, trailing semicolons, stray positional cells after a row's schema fields, truncated nesting, and trailing document content.

## UTF-8 transport

A serialized LON document is UTF-8 without a byte-order mark. A byte-oriented decoder must reject ill-formed UTF-8 rather than insert replacement characters. Transports and intermediaries must preserve the byte sequence without Unicode normalization, character-set transcoding, or newline rewriting.

Canonical string serialization escapes every C0/C1 control, CR, LF, Unicode line separator, visibility-sensitive code point, and lone surrogate. Consequently, string data cannot inject a physical line break or LON delimiter into the document. A CLI or transport may append framing whitespace after the complete document; that whitespace is not part of the encoded JSON value.

LON defines a document, not message framing, integrity, or embedding-context escaping. A stream must provide a text-frame boundary, byte length, or equivalent envelope; omission-sensitive use additionally needs a checksum or authenticated envelope. Raw LON must not be inserted into an HTTP header, URL, HTML, JavaScript, shell command, or SQL statement without that context's own escaping or encoding.

## Resource safety

Implementations must bound nesting, parsed or expanded element occurrences, schema width, input size, and materialized output size before the corresponding allocation or multiplication. Element counts alone are not an output bound because a table repeats each schema key into every decoded row. Each table row reserves `schema.fieldCount + 1` elements plus `1` per trailing `key:value` extension. Text codecs report a limit breach as `FormatException` (Dart) / `ErrorKind::Format` (Rust); Dart value encoding uses `ArgumentError` (Rust `ErrorKind::InvalidValue`) for an over-budget value graph. Neither path returns a partial successful document.

Default limits are a nesting depth of 512, 1,000,000 expanded elements, 1,000,000 table schema fields, 67,108,864 input UTF-16 code units, and 67,108,864 output UTF-16 code units. The element limit also applies while encoding native object graphs and JSON text, so shared acyclic containers cannot expand without bound. The CLI independently caps streamed UTF-8 input at 67,108,864 bytes and never includes untrusted source text in diagnostics.

## Round-trip contract

For valid JSON text `J`, `lonToJson(jsonToLon(J))` produces compact JSON with the same JSON value, member order, duplicate members, member-name and string-value code units, and number lexemes. JSON whitespace and equivalent string-escape spellings are canonicalized.

For canonical LON `L`, `jsonToLon(lonToJson(L)) == L`. For pretty LON `P`, `lonToJson(P) == lonToJson(L)` and `jsonToLon(lonToJson(P), pretty: true) == P`.
