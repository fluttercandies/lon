// Differential harness: feeds a battery of inputs through the Dart reference
// codec and prints one JSON array of results:
//   {"kind":"jsonToLon"|"jsonToLonPretty"|"lonToJson","input":...,"ok":true,"output":...}
//   {"kind":...,"input":...,"ok":false}
// The Rust side (tests/differential.rs) compares behavior. This file lives in
// the Rust crate only and is executed via `dart run`; it is not part of the
// Dart package's own tests.
import 'dart:convert';
import 'dart:io';
import 'package:lon/lon.dart';

void main() {
  final conformance =
      (jsonDecode(File('../conformance/v2.json').readAsStringSync())
              as List<Object?>)
          .cast<Map<String, Object?>>();

  final cases = <Map<String, String>>[
    for (final case_ in conformance) ...[
      {'kind': 'jsonToLon', 'input': case_['json']! as String},
      {'kind': 'jsonToLonPretty', 'input': case_['json']! as String},
      {'kind': 'lonToJson', 'input': case_['lon']! as String},
    ],
    // Pretty-specific edge cases (smart leaf-object inlining, 6-member and 100-byte wrap caps).
    for (final jsonSource in [
      '{"o":{"e":{},"a":[]},"m":{"x":1}}',
      '{"env":{"a":1,"b":2,"c":3,"d":4,"e":5,"f":6,"g":7}}',
      '{"cfg":{"key":"${'x' * 94}"}}',
      '{"cfg":{"key":"${'x' * 95}"}}',
      '{"cfg":{"k":"aaa${'简' * 31}"}}',
      '{"cfg":{"k":"aaaa${'简' * 31}"}}',
      '{"m":{"a":[1,2,3,4,5,6]}}',
      '{"m":{"a":[1,2,3,4,5,6,7]}}',
      '[{"a":1,"a":2,"b":3},{"a":4,"a":5},{"a":6,"a":7,"a":8}]',
      '[{"id":1,"name":"Ada","m1":{"a":1},"m2":{"b":2}},{"id":2,"name":"Bob","m1":null,"m2":{"c":3},"err":"x"},{"id":3,"name":"Lin","m1":{"d":4},"m2":null}]',
      '[{"id":1,"m1":{"x":10},"m2":{"b":2}},{"id":2,"m1":{"x":20},"m2":{"c":3},"err":"x"},{"id":3,"m1":{"x":30},"m2":null}]',
      '[{"id":1,"a":{"b":1,"c":{"x":1}}},{"id":2,"a":{"b":2,"c":null}},{"id":3,"a":{"b":3,"c":{"y":2}}}]',
      '[{"id":1,"items":[{"k":1,"v":2},{"k":3,"v":4},{"k":5,"v":6}],"note":"ok"},{"id":2,"items":[]},{"id":3,"items":[]}]',
      '{"cjk":"简:体","lead":":简","trail":"简:","emoji":"😀:😀","emojiTrail":"😀:"}',
      '{"flags":{"f1":{"enabled":true,"rollout":100,"owner":"team-a"},"f2":{"enabled":false,"rollout":0,"owner":"team-b"}}}',
      '{"users":[{"id":1,"name":"Ada"},{"id":2,"name":"Bob"}]}',
      '{"users":[{"id":1,"name":"Ada"},{"id":2,"name":"Bob"},{"id":3,"name":"Lin"}]}',
      '{"orders":[{"id":"A1","customer":{"id":1,"name":"Ada"},"items":[{"sku":"X","qty":2},{"sku":"Y","qty":1},{"sku":"Z","qty":3}]},{"id":"A2","customer":{"id":2,"name":"Bob"},"items":[]},{"id":"A3","customer":{"id":3,"name":"Lin"},"items":[]}]}',
      '[{"id":1,"name":"Ada","meta":{"a":1}},{"id":2,"name":"Bob","meta":{"b":2},"err":"timeout"},{"id":3,"name":"Lin","meta":null}]',
    ]) ...[
      {'kind': 'jsonToLon', 'input': jsonSource},
      {'kind': 'jsonToLonPretty', 'input': jsonSource},
    ],
    // Grammar acceptance and rejection edges.
    for (final source in [
      '[1,2 3]', '[1 2,3]', '[]', '{}', 'null', 'true', 'false', '0', '-0',
      '1e+02', '0.5e-3', '"quoted"', 'bare', '01', 'table', 'NULL', '.',
      ':8080', 'foo:', ':', 'https://lon.dev/docs', 'a|b', '2026-08-02T12:30:00Z',
      '[01]', '[undefined]', '[NaN]', '[.]', '[:foo]', '[foo:]', '[a\u0000b]',
      '[tr\u2063ue]', '{a\u202Eb:1}', '{a"b:1}', '[{a"b c};1 2;3 4]',
      '[{a:b c};1 2;3 4]', '"a\u2063b"', '{"a\u202Eb":1}',
      '[id name;1 Ada;2 Bob]', '[{id name};1]', '[{id name};1 Ada;2]',
      '[{id};1;2]', '[{id name};(1 Ada);(2 Bob)]', '[{a b};]', '[{a b};1 2]',
      '[{a};1;2]', '[{a(b)};(1);(2)]', '[{a empty()};1 ();2 ()]',
      '[{id id};1 2;3 4]', '[{"a b" c};1 2;3 4]', '[{v w};"a;b" 1;"c" 2]',
      '[ { a b } ; 1 2 ; 3 4 ; 5 6 ]', '[\n  {id name}\n  1 Ada\n  2 Bob\n]',
      '[\n  {id name};\n  1 Ada;\n  2 Bob\n]',
      '[{id name}\n1\n2 Bob\n]', '[{id name}\n1 Ada err:\n2 Bob\n]',
      '[{a b}\n1\u20282\n3 4\n]', '[{a b}\n1 \u20282\n3 4\n]',
      '[{a b}\u20281 2\u20293 4\u00855 6]',
      '[\n  {a b}\n\n  1 2   \n  \t \n  3 4  \n\n]',
      '[{a b}\n;1 2\n3 4\n]', '[{a(x y)};(1 2)c:3;(4 5)]',
      '[{a b}\n1 2 c\n:3\n4 5\n]', '[{a b}\n1 2 "c"\n:3\n4 5\n]',
      '[{a\u00A0:1}]', '[{简:1}]', '[{简(x y)};(1 2);(3 4)]',
      '[{"" "a"};1 2;3 4]', '[{"":1}]', '[{"a\\\\":1}]', '[{"a}b" "c)d"};1 2;3 4]',
      '[{id name};1 Ada note:hi id:9;2 Bob]',
      '[{id name};1 Ada;2 Bob;]', '[{id name};1 Ada;\n]',
      '{"1":"x"}', 'tablex', '[true false]', '[true,false]', '[true,]',
      '[1 Ada true]', '[Ada,Bob]', '[Ada 2026-08-02]', '{a:1} {b:2}',
      '"unterminated', r'"bad\x20"', r'"bad\u12"', r'"bad\u0xz0"',
      '"raw\nnewline"', '"raw\u0000control"', '"trailing\\',
      '\uFEFF{a:1}', '\uFEFF{"a":1}', '{a\u00A0b:1}', '[a\u1680b]',
      '{"k\u2028v":1}', '[a\u3000b]', '{null:null true:true}', '{01:2}',
      '{1:2 0x10:3}', '[[1,2],[3,4]]', '[{a:1},{b:2}]', '[{a:1},{a:2}]',
      '[{}]', '[\n  {}\n]', '[\n  {\n    a: 1\n  }\n]',
      '[{a b};1 2;3 4]', '[{简 体};1 2;3 4]', '[{a b};1 2;3 4;5 6]',
      '[{a(b c)};(1 2);(3 4)]',
      '[{id name addr(city zip) tags};1 Ada (London W1) [math first];2 Bob (Paris "75001") []]',
      '[{a b c};1 2 3;4 5 6;7 8 9]', '[{a b};{} {};1 2]',
      '{"x":1e+02,"x":-0,"s":"A"}', '[1e999]', '[123456789012345678901234567890]',
      '[-1234567890123456789]', '[18446744073709551615]',
    ])
      {
        'kind': source.startsWith('{') && source.contains('"') ||
                _looksLikeJson(source)
            ? 'jsonToLon'
            : 'lonToJson',
        'input': source,
      },
    // Lone surrogates through the JSON path.
    {'kind': 'jsonToLon', 'input': r'["\ud800","\udfff","\ud83d\ude00"]'},
    {'kind': 'jsonToLon', 'input': r'{"\ud800":1}'},
    {'kind': 'lonToJson', 'input': r'["\ud800" "\udfff"]'},
    {'kind': 'jsonToLon', 'input': r'["\udb40\udc01","\udbff\udfff"]'},
  ];

  final results = <Map<String, Object?>>[];
  for (final testCase in cases) {
    final kind = testCase['kind']!;
    final input = testCase['input']!;
    String? output;
    var ok = false;
    try {
      output = switch (kind) {
        'jsonToLon' => jsonToLon(input),
        'jsonToLonPretty' => jsonToLon(input, pretty: true),
        _ => lonToJson(input),
      };
      ok = true;
    } on FormatException {
      ok = false;
    } on RangeError {
      ok = false;
    } on ArgumentError {
      ok = false;
    }
    results.add({
      'kind': kind,
      'input': input,
      'ok': ok,
      if (ok) 'output': output,
    });
  }
  stdout.write(jsonEncode(results));
}

bool _looksLikeJson(String source) {
  final trimmed = source.trimLeft();
  if (trimmed.isEmpty) return false;
  if (trimmed.startsWith('{') && source.contains('"')) return true;
  if (source.contains(',')) return true;
  return false;
}
