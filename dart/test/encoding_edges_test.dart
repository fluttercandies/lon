import 'dart:convert';

import 'package:lon/lon.dart';
import 'package:test/test.dart';

void main() {
  group('table selection thresholds', () {
    test('two-row arrays stay explicit while three-row arrays use tables', () {
      expect(
        jsonToLon('[{"a":1,"b":2},{"a":3,"b":4}]'),
        '[{a:1 b:2},{a:3 b:4}]',
      );
      expect(
        jsonToLon('[{"a":1,"b":2,"c":3},{"a":4,"b":5,"c":6}]'),
        '[{a:1 b:2 c:3},{a:4 b:5 c:6}]',
      );
      expect(
        jsonToLon('[{"a":1,"b":2},{"a":3,"b":4},{"a":5,"b":6}]'),
        '[{a b};1 2;3 4;5 6]',
      );
      // Multi-byte UTF-8 keys compare on UTF-8 cost, still a table for 3 rows.
      expect(
        jsonToLon('[{"简":1,"体":2},{"简":3,"体":4},{"简":5,"体":6}]'),
        '[{简 体};1 2;3 4;5 6]',
      );
      // Long string values do not change the structural decision.
      final heavy = jsonEncode(<Object?>[
        <String, Object?>{'a': 'x' * 60, 'b': 'y' * 60},
        <String, Object?>{'a': 'z' * 60, 'b': 'w' * 60},
        <String, Object?>{'a': 'p' * 60, 'b': 'q' * 60},
      ]);
      expect(jsonToLon(heavy), startsWith('[{a b};'));
    });

    test('nested uniform objects factor into parenthesized tuples', () {
      expect(
        jsonToLon(
          '[{"id":1,"m":{"x":2,"y":3}},'
          '{"id":4,"m":{"x":5,"y":6}},'
          '{"id":7,"m":{"x":8,"y":9}}]',
        ),
        '[{id m(x y)};1 (2 3);4 (5 6);7 (8 9)]',
      );
      expect(
        jsonToLon(
          '[{"a":{"x":{"p":1,"q":2}},"b":3},'
          '{"a":{"x":{"p":4,"q":5}},"b":6},'
          '{"a":{"x":{"p":7,"q":8}},"b":9}]',
        ),
        '[{a(x(p q)) b};((1 2)) 3;((4 5)) 6;((7 8)) 9]',
      );
      // Single top-level key with 2 nested leaves has valueCount 2.
      expect(
        jsonToLon(
          '[{"u":{"id":1,"name":"Ada"}},'
          '{"u":{"id":2,"name":"Bob"}},'
          '{"u":{"id":3,"name":"Lin"}}]',
        ),
        '[{u(id name)};(1 Ada);(2 Bob);(3 Lin)]',
      );
    });

    test('single-field or single-leaf schemas never select a table', () {
      expect(jsonToLon('[{"a":1},{"a":2},{"a":3}]'), '[{a:1},{a:2},{a:3}]');
      expect(
        jsonToLon('[{"a":{"b":1}},{"a":{"b":2}},{"a":{"b":3}}]'),
        '[{a:{b:1}},{a:{b:2}},{a:{b:3}}]',
      );
      expect(
        jsonToLon(
          '[{"a":{"b":{"c":1}}},{"a":{"b":{"c":2}}},{"a":{"b":{"c":3}}}]',
        ),
        '[{a:{b:{c:1}}},{a:{b:{c:2}}},{a:{b:{c:3}}}]',
      );
    });

    test('semi-uniform tables handle heterogeneous cells and row tails', () {
      // Heterogeneous nested object shapes stay as leaf column.
      expect(
        jsonToLon(
          '[{"a":1,"m":{"x":1}},'
          '{"a":2,"m":{"x":1,"y":2}},'
          '{"a":3,"m":{"z":3}}]',
        ),
        '[{a m};1 {x:1};2 {x:1 y:2};3 {z:3}]',
      );
      // Nullable object column stays as leaf column.
      expect(
        jsonToLon(
          '[{"a":1,"m":{"x":1}},{"a":2,"m":null},{"a":3,"m":7}]',
        ),
        '[{a m};1 {x:1};2 null;3 7]',
      );
      // Empty nested object stays as leaf column (no empty `()`).
      expect(
        jsonToLon('[{"a":{},"c":2},{"a":{},"c":4},{"a":{},"c":6}]'),
        '[{a c};{} 2;{} 4;{} 6]',
      );
      // Row-tail extensions keep exact order and distinguish omitted vs null.
      expect(
        jsonToLon(
          '[{"id":1,"name":"Ada"},'
          '{"id":2,"name":"Bob","note":null},'
          '{"id":3,"name":"Lin","note":"ok","extra":1}]',
        ),
        '[{id name};1 Ada;2 Bob note:null;3 Lin note:ok extra:1]',
      );
      // Trailing object-leaf guardrail pops object column before row tails.
      expect(
        jsonToLon(
          '[{"id":1,"name":"Ada","m":{"x":1}},'
          '{"id":2,"name":"Bob","m":{"y":2},"err":"bad"},'
          '{"id":3,"name":"Lin","m":null}]',
        ),
        '[{id name};1 Ada m:{x:1};2 Bob m:{y:2} err:bad;3 Lin m:null]',
      );
      // Trailing object-leaf guardrail pops multiple trailing object columns.
      expect(
        jsonToLon(
          '[{"id":1,"name":"Ada","m1":{"a":1},"m2":{"b":2}},'
          '{"id":2,"name":"Bob","m1":null,"m2":{"c":3},"err":"x"},'
          '{"id":3,"name":"Lin","m1":{"d":4},"m2":null}]',
        ),
        '[{id name};1 Ada m1:{a:1} m2:{b:2};2 Bob m1:null m2:{c:3} err:x;3 Lin m1:{d:4} m2:null]',
      );
      // Guardrail stops cleanly at a factored nested tuple before row tails.
      expect(
        jsonToLon(
          '[{"id":1,"m1":{"x":10},"m2":{"b":2}},'
          '{"id":2,"m1":{"x":20},"m2":{"c":3},"err":"x"},'
          '{"id":3,"m1":{"x":30},"m2":null}]',
        ),
        '[{id m1(x)};1 (10) m2:{b:2};2 (20) m2:{c:3} err:x;3 (30) m2:null]',
      );
      // Nested tuple containing a heterogeneous/nullable sub-column.
      expect(
        jsonToLon(
          '[{"id":1,"a":{"b":1,"c":{"x":1}}},'
          '{"id":2,"a":{"b":2,"c":null}},'
          '{"id":3,"a":{"b":3,"c":{"y":2}}}]',
        ),
        '[{id a(b c)};1 (1 {x:1});2 (2 null);3 (3 {y:2})]',
      );
      // Duplicate keys spanning table prefix and row tails round-trip losslessly.
      const dupTable =
          '[{"a":1,"a":2,"b":3},{"a":4,"a":5},{"a":6,"a":7,"a":8}]';
      expect(jsonToLon(dupTable), '[{a a};1 2 b:3;4 5;6 7 a:8]');
      expect(lonToJson('[{a a};1 2 b:3;4 5;6 7 a:8]'), dupTable);
      // Exotic tail keys (empty, colon, pipe, apostrophe, reserved, escaped).
      const exoticTails = r'[{"id":1,"name":"Ada","":10,"a:b":20},'
          '{"id":2,"name":"Bob","a|b":30,"don\'t":40},'
          r'{"id":3,"name":"Lin","null":50,"01":60,"a\nb":70}]';
      final exoticLon = jsonToLon(exoticTails);
      expect(
        exoticLon,
        '[{id name};1 Ada "":10 "a:b":20;2 Bob a|b:30 don\'t:40;'
        r'3 Lin null:50 01:60 "a\nb":70]',
      );
      expect(lonToJson(exoticLon), exoticTails);
      // Nested inline table cell followed by a row-tail extension.
      const nestedTableTail =
          '[{"id":1,"items":[{"k":1,"v":2},{"k":3,"v":4},{"k":5,"v":6}],"note":"ok"},'
          '{"id":2,"items":[]},{"id":3,"items":[]}]';
      final nestedTableTailLon = jsonToLon(nestedTableTail);
      expect(
        nestedTableTailLon,
        '[{id items};1 [{k v};1 2;3 4;5 6] note:ok;2 [];3 []]',
      );
      expect(lonToJson(nestedTableTailLon), nestedTableTail);
      expect(
        lonToJson(jsonToLon(nestedTableTail, pretty: true)),
        nestedTableTail,
      );
      // When popping leaves fewer than 2 prefix leaf fields, fall back to objects.
      expect(
        jsonToLon(
          '[{"id":1,"m":{"x":1}},'
          '{"id":2,"m":{"y":2},"err":"bad"},'
          '{"id":3,"m":null}]',
        ),
        '[{id:1 m:{x:1}},{id:2 m:{y:2} err:bad},{id:3 m:null}]',
      );
      // Mixed object / non-object array elements stay ordinary.
      expect(
        jsonToLon('[{"a":1,"b":2},3,{"a":4,"b":5}]'),
        '[{a:1 b:2},3,{a:4 b:5}]',
      );
      expect(jsonToLon('[{"a":1,"b":2}]'), '[{a:1 b:2}]');
      expect(
        jsonToLon('{"r":[{"a":1,"b":2},{"a":3,"b":4},{"a":5,"b":6}]}'),
        '{r:[{a b};1 2;3 4;5 6]}',
      );
    });

    test('useTables: false keeps record arrays ordinary but still decodes', () {
      const explicit = LonCodec(useTables: false);
      const records = '[{"a":1,"b":2},{"a":3,"b":4},{"a":5,"b":6}]';
      expect(
        explicit.encodeJson(records),
        '[{a:1 b:2},{a:3 b:4},{a:5 b:6}]',
      );
      expect(
        explicit.encode(const [
          {'a': 1, 'b': 2},
          {'a': 3, 'b': 4},
          {'a': 5, 'b': 6},
        ]),
        '[{a:1 b:2},{a:3 b:4},{a:5 b:6}]',
      );
      // The flag gates encoding only; table syntax still decodes.
      expect(
        explicit.decodeJson('[{a b};1 2;3 4]'),
        '[{"a":1,"b":2},{"a":3,"b":4}]',
      );
      expect(explicit.encodeJson('["a","b"]'), '[a b]');
    });
  });

  group('text API losslessness', () {
    test('preserves repeated members three or more times in order', () {
      const source = '{"a":1,"b":2,"a":3,"a":4,"c":5,"a":6}';
      final lon = jsonToLon(source);
      expect(lon, '{a:1 b:2 a:3 a:4 c:5 a:6}');
      expect(lonToJson(lon), source);
      expect(jsonToLon(lonToJson(lon)), lon);
      expect(
        lonToJson('{a:1 a:2 a:3}'),
        '{"a":1,"a":2,"a":3}',
      );
      expect(
        const LonCodec().decode('{a:1 b:2 a:3}'),
        <String, Object?>{'a': 3, 'b': 2},
      );
    });

    test('preserves extreme number lexemes verbatim', () {
      const source = '[{"a":-0,"b":0.0e0,"c":1e+09,"d":-0.0,"e":1E-3},'
          '{"a":1e+09,"b":-0,"c":0.0e0,"d":-0.0,"e":1E-3},'
          '{"a":0,"b":1,"c":2,"d":3,"e":4}]';
      final lon = jsonToLon(source);
      expect(
        lon,
        '[{a b c d e};-0 0.0e0 1e+09 -0.0 1E-3;1e+09 -0 0.0e0 -0.0 1E-3;0 1 2 3 4]',
      );
      expect(lonToJson(lon), source);
    });

    test('preserves a huge integer lexeme through the text pipeline', () {
      const source = '{"n":123456789012345678901234567890}';
      final lon = jsonToLon(source);
      expect(lon, '{n:123456789012345678901234567890}');
      expect(lonToJson(lon), source);
      expect(jsonToLon(lonToJson(lon)), lon);
      expect(
        const LonCodec().decode(lon),
        <String, Object?>{'n': 1.2345678901234568e29},
      );
    });

    test('preserves empty member names', () {
      const source = '{"":1,"a":{"":2}}';
      final lon = jsonToLon(source);
      expect(lon, '{"":1 a:{"":2}}');
      expect(lonToJson(lon), source);
      expect(jsonToLon(lonToJson(lon)), lon);
      expect(
        const LonCodec().decode(lon),
        <String, Object?>{
          '': 1,
          'a': <String, Object?>{'': 2},
        },
      );
    });

    test('preserves escaped and surrogate-pair member names', () {
      const source = r'{"\ud800":1,"a\u0000b":2,"😀":3}';
      final lon = jsonToLon(source);
      expect(lon, '{"\\ud800":1 "a\\u0000b":2 😀:3}');
      expect(lonToJson(lon), source);
      expect(jsonToLon(lonToJson(lon)), lon);
    });

    test('interleaves escaped strings across nested object-in-array members',
        () {
      const source =
          r'[{"a":"x\ty","b":{"c":"u\nv"},"d":[1,{"e":"q\"r"}],"f":2},'
          r'{"a":"x\ty","b":{"c":"u\nv"},"d":[2,{"e":"q\"r"}],"f":3},'
          r'{"a":"x\ty","b":{"c":"u\nv"},"d":[3,{"e":"q\"r"}],"f":4}]';
      final lon = jsonToLon(source);
      expect(
        lon,
        r'[{a b(c) d f};"x\ty" ("u\nv") [1,{e:"q\"r"}] 2;"x\ty" ("u\nv") [2,{e:"q\"r"}] 3;"x\ty" ("u\nv") [3,{e:"q\"r"}] 4]',
      );
      expect(lonToJson(lon), source);
      expect(jsonToLon(lonToJson(lon)), lon);
    });
  });

  group('ambiguity and quoting rules', () {
    test('quotes every JSON-adjacent literal and standalone dot as string', () {
      const tokens = <String>[
        'NaN',
        'nan',
        'Infinity',
        'inf',
        '-Infinity',
        '+Infinity',
        '-inf',
        '.NaN',
        '+.inf',
        'undefined',
        'null',
        'NULL',
        'true',
        'TRUE',
        'false',
        'False',
        'None',
        'none',
        'nil',
        'yes',
        'YES',
        'no',
        'NO',
        'on',
        'ON',
        'off',
        'OFF',
        'y',
        'Y',
        'n',
        'N',
        '~',
        '.',
      ];
      for (final token in tokens) {
        expect(
          jsonToLon(jsonEncode(token)),
          jsonEncode(token),
          reason: token,
        );
      }
      expect(jsonToLon('"T"'), 'T');
      expect(jsonToLon('"F"'), 'F');
      expect(jsonToLon('"x"'), 'x');
      expect(jsonToLon('".."'), '..');
    });

    test('applies the apostrophe, internal colon, and pipe rules', () {
      // Internal apostrophe, internal colon, and pipe stay bare in values.
      expect(jsonToLon('"don\'t"'), "don't");
      expect(jsonToLon('"O\'Reilly"'), "O'Reilly");
      expect(jsonToLon('"https://lon.dev/docs"'), 'https://lon.dev/docs');
      expect(jsonToLon('"2026-08-02T12:30:00Z"'), '2026-08-02T12:30:00Z');
      expect(jsonToLon('"a|b"'), 'a|b');
      expect(jsonToLon('"std::io::Error"'), 'std::io::Error');
      expect(jsonToLon('"简:体"'), '简:体');
      expect(jsonToLon('"😀:😀"'), '😀:😀');
      // Edge apostrophes and edge colons force quoting (including non-ASCII neighbors).
      expect(jsonToLon('"\'abc"'), '"\'abc"');
      expect(jsonToLon('"abc\'"'), '"abc\'"');
      expect(jsonToLon('"\'abc\'"'), '"\'abc\'"');
      expect(jsonToLon('"\'"'), '"\'"');
      expect(jsonToLon('":8080"'), '":8080"');
      expect(jsonToLon('"foo:"'), '"foo:"');
      expect(jsonToLon('":"'), '":"');
      expect(jsonToLon('":简"'), '":简"');
      expect(jsonToLon('"简:"'), '"简:"');
      expect(jsonToLon('"😀:"'), '"😀:"');
      // Keys still forbid colons anywhere, while allowing pipes.
      expect(jsonToLon('{"a:b":1,"a|b":2}'), '{"a:b":1 a|b:2}');
      // Round-trip through the bare-token side.
      expect(lonToJson("don't"), '"don\'t"');
      expect(lonToJson('https://lon.dev'), '"https://lon.dev"');
      expect(lonToJson('a|b'), '"a|b"');
      expect(() => lonToJson("'abc"), throwsFormatException);
      expect(() => lonToJson("abc'"), throwsFormatException);
      expect(() => lonToJson(':8080'), throwsFormatException);
      expect(() => lonToJson('foo:'), throwsFormatException);
    });

    test('quotes strings containing structural punctuation', () {
      for (final punctuation in <String>[
        '(',
        ')',
        '[',
        ']',
        '{',
        '}',
        ',',
        ';',
        '"',
        r'\',
      ]) {
        final value = 'a${punctuation}b';
        expect(
          jsonToLon(jsonEncode(value)),
          jsonEncode(value),
          reason: 'token $value',
        );
      }
      expect(jsonToLon('","'), '","');
      expect(jsonToLon('"()"'), '"()"');
      expect(jsonToLon('"a:b;c,d|e[f]g{h}(i)"'), '"a:b;c,d|e[f]g{h}(i)"');
    });

    test('quotes numeric-looking strings that JSON would misread', () {
      const tokens = <String>[
        '1e',
        '1e+',
        '1.',
        '.5',
        '._',
        '0x10',
        '0X10',
        '0b101',
        '0o77',
        '+1',
        '-01',
        '01',
        '1_000',
        '1.e3',
      ];
      for (final token in tokens) {
        expect(
          jsonToLon(jsonEncode(token)),
          jsonEncode(token),
          reason: token,
        );
      }
      for (final token in <String>['1e', '.5', '0x10', '+1', '01', '1_000']) {
        expect(
          () => lonToJson('[$token]'),
          throwsFormatException,
          reason: 'bare $token',
        );
      }
      for (final lexeme in <String>[
        '0',
        '-0',
        '1',
        '-12.5e+2',
        '1e+02',
        '10'
      ]) {
        expect(jsonToLon(lexeme), lexeme, reason: lexeme);
      }
      for (final token in <String>[
        '1-2',
        'e',
        '0x',
        'Infinityx',
        '1x',
        'x1',
        'a1e',
        '1_',
        '1_.5',
        '1__2',
      ]) {
        expect(jsonToLon(jsonEncode(token)), token, reason: token);
      }
    });
  });
}
