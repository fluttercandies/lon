import 'json_node.dart';
import 'json_string.dart';
import 'lon_syntax.dart';

final class LonTextParser {
  LonTextParser(
    this.source, {
    this.maxDepth = 512,
    this.maxExpandedElements = 1000000,
  })  : assert(maxDepth >= 0),
        assert(maxExpandedElements >= 0);

  final String source;
  final int maxDepth;
  final int maxExpandedElements;

  int _offset = 0;
  int _expandedElements = 0;
  int _schemaFields = 0;

  JsonNode parse() {
    _skipWhitespace();
    if (_isAtEnd) {
      _fail('Expected a LON value');
    }

    final value = _parseValue(0);
    _skipWhitespace();
    if (!_isAtEnd) {
      _fail('Unexpected trailing content');
    }
    return value;
  }

  JsonNode _parseValue(int depth) {
    _skipWhitespace();
    return _parseValueAtCursor(depth);
  }

  JsonNode _parseValueAtCursor(int depth) {
    if (depth > maxDepth) {
      _fail('Maximum nesting depth of $maxDepth exceeded');
    }
    if (_isAtEnd) {
      _fail('Expected a LON value');
    }

    final source = this.source;
    final first = source.codeUnitAt(_offset);
    if (first == 0x22) {
      return JsonStringNode(_parseQuotedString());
    }
    if (first == 0x5B) {
      return _parseArray(depth);
    }
    if (first == 0x7B) {
      return _parseObject(depth);
    }

    // Single-pass scan for bare tokens: classifies literals, numbers, and
    // ASCII bare-string eligibility without rescanning the token.
    final length = source.length;
    final start = _offset;
    var offset = start;
    var allBareSafeAscii = true;
    while (offset < length) {
      final code = source.codeUnitAt(offset);
      if (code < 0x80) {
        if (isLonTokenDelimiter(code)) {
          break;
        }
        if (isAsciiBareForbidden(code)) {
          allBareSafeAscii = false;
        }
        offset++;
      } else {
        if (isLonWhitespace(code)) {
          break;
        }
        allBareSafeAscii = false;
        offset++;
      }
    }
    _offset = offset;
    if (start == offset) {
      _fail('Expected a LON token');
    }

    final token = source.substring(start, offset);
    if (first == 0x6E && token == 'null') {
      return jsonNullNode;
    }
    if (first == 0x74 && token == 'true') {
      return const JsonBooleanNode(true);
    }
    if (first == 0x66 && token == 'false') {
      return const JsonBooleanNode(false);
    }
    if ((first == 0x2D || (first >= 0x30 && first <= 0x39)) &&
        isJsonNumberToken(token)) {
      return JsonNumberNode(token);
    }

    if (allBareSafeAscii) {
      final last = source.codeUnitAt(offset - 1);
      if (first == 0x27 ||
          last == 0x27 ||
          first == 0x3A ||
          last == 0x3A ||
          isReservedAsciiLonToken(token)) {
        _failAt('Ambiguous or invalid bare string must be quoted', start);
      }
      return JsonStringNode(token);
    }

    if (!canUseBareLonString(token)) {
      _failAt('Ambiguous or invalid bare string must be quoted', start);
    }
    return JsonStringNode(token);
  }

  /// LL(2) record-table discriminator called right after consuming `[`.
  ///
  /// Returns `true` when the array opens with `{` followed by a key that is
  /// NOT followed by `:`, which uniquely identifies a braced table schema
  /// header `[{schema}...]` versus an ordinary object array `[{k:v},...]`.
  bool _isRecordTableStart() {
    final source = this.source;
    final length = source.length;
    var cursor = _offset;

    while (cursor < length && isLonWhitespace(source.codeUnitAt(cursor))) {
      cursor++;
    }
    if (cursor >= length || source.codeUnitAt(cursor) != 0x7B) {
      return false;
    }
    cursor++;

    while (cursor < length && isLonWhitespace(source.codeUnitAt(cursor))) {
      cursor++;
    }
    if (cursor >= length || source.codeUnitAt(cursor) == 0x7D) {
      return false;
    }

    if (source.codeUnitAt(cursor) == 0x22) {
      cursor++;
      var closed = false;
      while (cursor < length) {
        final quotedCode = source.codeUnitAt(cursor++);
        if (quotedCode == 0x5C) {
          if (cursor >= length) {
            return false;
          }
          cursor++;
        } else if (quotedCode == 0x22) {
          closed = true;
          break;
        }
      }
      if (!closed) {
        return false;
      }
    } else {
      final keyStart = cursor;
      while (cursor < length) {
        final code = source.codeUnitAt(cursor);
        if (code == 0x3A) {
          return false;
        }
        if (code == 0x28 || code == 0x7D || isLonWhitespace(code)) {
          break;
        }
        if (code == 0x22 ||
            code == 0x29 ||
            code == 0x2C ||
            code == 0x3B ||
            code == 0x5B ||
            code == 0x5D ||
            code == 0x7B) {
          return false;
        }
        cursor++;
      }
      if (cursor == keyStart) {
        return false;
      }
    }

    while (cursor < length && isLonWhitespace(source.codeUnitAt(cursor))) {
      cursor++;
    }
    if (cursor >= length) {
      return false;
    }
    return source.codeUnitAt(cursor) != 0x3A;
  }

  JsonArrayNode _parseArray(int depth) {
    final tableOffset = _offset;
    _offset++;
    if (_isRecordTableStart()) {
      return _parseRecordTable(depth, tableOffset);
    }

    _skipWhitespace();
    if (_consumeIf(0x5D)) {
      return const JsonArrayNode(<JsonNode>[]);
    }

    final values = <JsonNode>[];
    while (true) {
      _reserve(1);
      values.add(_parseValue(depth + 1));

      final hadWhitespace = _skipWhitespace();
      if (_consumeIf(0x5D)) {
        return JsonArrayNode(values);
      }
      if (_consumeIf(0x2C)) {
        _skipWhitespace();
        if (_isAtEnd || source.codeUnitAt(_offset) == 0x5D) {
          _fail('Expected an array value after comma');
        }
        continue;
      }
      if (!hadWhitespace) {
        _fail('Expected whitespace, comma, or ] after array value');
      }
    }
  }

  JsonObjectNode _parseObject(int depth) {
    _offset++;
    _skipWhitespace();
    if (_consumeIf(0x7D)) {
      return const JsonObjectNode(<JsonMember>[]);
    }

    final members = <JsonMember>[];
    while (true) {
      final key = _parseObjectKey();
      _reserve(1);
      members.add(JsonMember(key, _parseValue(depth + 1)));

      final hadWhitespace = _skipWhitespace();
      if (_consumeIf(0x7D)) {
        return JsonObjectNode(members);
      }
      if (!hadWhitespace) {
        _fail('Expected whitespace or } after object field');
      }
    }
  }

  JsonArrayNode _parseRecordTable(int depth, int tableOffset) {
    _skipWhitespace();
    _expect(0x7B, 'Expected { to open table header');
    final schema = _parseSchemaHeader(depth, tableOffset);

    final headerSep = _readTableSeparator();
    if (headerSep == _TableSeparator.end) {
      _failAt('A table must contain at least two rows', tableOffset);
    }
    if (headerSep == _TableSeparator.none) {
      _fail('Expected a semicolon or line break after table header');
    }

    final rows = <JsonNode>[];
    while (true) {
      _reserve(schema.fieldCount + 1);
      rows.add(_parseSchemaRow(schema, depth + 1));

      final next = _readTableSeparator();
      if (next == _TableSeparator.end) {
        if (rows.length < 2) {
          _failAt('A table must contain at least two rows', tableOffset);
        }
        return JsonArrayNode(rows);
      }
      if (next == _TableSeparator.none) {
        _fail('Expected a semicolon, line break, or ] after table row');
      }
    }
  }

  _TableSeparator _readTableSeparator() {
    _skipHorizontalWhitespace();
    if (_isAtEnd) {
      return _TableSeparator.none;
    }
    final code = source.codeUnitAt(_offset);
    if (code == 0x5D) {
      _offset++;
      return _TableSeparator.end;
    }
    if (code == 0x3B) {
      _offset++;
      _skipWhitespace();
      if (_isAtEnd || source.codeUnitAt(_offset) == 0x5D) {
        _fail('Expected a table row after semicolon');
      }
      return _TableSeparator.row;
    }
    if (isLonLineBreak(code)) {
      _skipWhitespace();
      if (_consumeIf(0x5D)) {
        return _TableSeparator.end;
      }
      if (_isAtEnd) {
        return _TableSeparator.none;
      }
      return _TableSeparator.row;
    }
    return _TableSeparator.none;
  }

  _RecordSchema _parseSchemaHeader(int depth, int tableOffset) {
    final schema = _parseSchemaFields(0x7D, depth, 1, tableOffset);
    if (schema.fields.isEmpty || schema.valueCount < 2) {
      _failAt(
        'A table header must contain at least two value fields',
        tableOffset,
      );
    }
    if (depth + schema.maxPathDepth + 1 > maxDepth) {
      _failAt('Maximum nesting depth of $maxDepth exceeded', tableOffset);
    }
    return schema;
  }

  _RecordSchema _parseSchemaFields(
    int terminator,
    int tableDepth,
    int pathDepth,
    int tableOffset,
  ) {
    if (tableDepth + pathDepth > maxDepth) {
      _failAt('Maximum nesting depth of $maxDepth exceeded', tableOffset);
    }

    final fields = <_SchemaField>[];
    _skipWhitespace();

    while (!_isAtEnd && source.codeUnitAt(_offset) != terminator) {
      _reserveSchemaField(tableOffset);
      final key = _parseSchemaKey();
      _RecordSchema? nested;
      if (!_isAtEnd && source.codeUnitAt(_offset) == 0x28) {
        final nestedOffset = _offset;
        _offset++;
        nested = _parseSchemaFields(
          0x29,
          tableDepth,
          pathDepth + 1,
          tableOffset,
        );
        if (nested.fields.isEmpty) {
          _failAt('Nested table schema cannot be empty', nestedOffset);
        }
      }
      fields.add(_SchemaField(key, nested));

      final hadWhitespace = _skipWhitespace();
      if (!_isAtEnd && source.codeUnitAt(_offset) == terminator) {
        break;
      }
      if (!hadWhitespace) {
        _fail('Schema fields must be separated by whitespace');
      }
    }

    _expect(terminator, 'Unterminated table schema');
    return _RecordSchema(fields);
  }

  String _parseSchemaKey() {
    _skipWhitespace();
    if (_isAtEnd) {
      _fail('Expected a table field name');
    }
    if (source.codeUnitAt(_offset) == 0x22) {
      return _parseQuotedString();
    }

    final keyOffset = _offset;
    final key = _readBareToken();
    if (!canUseBareLonKey(key)) {
      _failAt('Invalid bare table field name must be quoted', keyOffset);
    }
    return key;
  }

  JsonObjectNode _parseSchemaRow(_RecordSchema schema, int rowDepth) {
    final fields = schema.fields;
    final fieldCount = fields.length;
    final members = <JsonMember>[];
    for (var index = 0; index < fieldCount; index++) {
      final field = fields[index];
      if (index > 0) {
        if (!_skipHorizontalWhitespace()) {
          _fail('Table fields must be separated by whitespace');
        }
      } else {
        _skipHorizontalWhitespace();
      }
      _ensureSameRowValue();
      final nested = field.nested;
      final value = nested == null
          ? _parseValueAtCursor(rowDepth + 1)
          : _parseNestedTuple(nested, rowDepth + 1);
      members.add(JsonMember(field.key, value));
    }

    // Fast path for uniform rows (no trailing whitespace or tail extensions).
    if (!_isAtEnd) {
      final next = source.codeUnitAt(_offset);
      if (next == 0x3B || next == 0x5D || next == 0x0A || next == 0x0D) {
        return JsonObjectNode(members);
      }
    }

    while (true) {
      final hadWhitespace = _skipHorizontalWhitespace();
      if (_isAtEnd) {
        break;
      }
      final code = source.codeUnitAt(_offset);
      if (code == 0x3B || code == 0x5D || isLonLineBreak(code)) {
        break;
      }
      if (!hadWhitespace) {
        _fail(
            'Expected whitespace, semicolon, line break, or ] after table cell');
      }
      final key = _parseRowTailKey();
      _reserve(1);
      _skipHorizontalWhitespace();
      _ensureSameRowValue();
      members.add(JsonMember(key, _parseValueAtCursor(rowDepth + 1)));
    }
    return JsonObjectNode(members);
  }

  JsonObjectNode _parseNestedTuple(_RecordSchema schema, int depth) {
    _expect(0x28, 'Expected ( to open nested table tuple');
    _skipHorizontalWhitespace();
    final fields = schema.fields;
    final fieldCount = fields.length;
    final members = <JsonMember>[];
    for (var index = 0; index < fieldCount; index++) {
      final field = fields[index];
      if (index > 0) {
        if (!_skipHorizontalWhitespace()) {
          _fail('Table fields must be separated by whitespace');
        }
      }
      _ensureSameRowValue();
      final nested = field.nested;
      final value = nested == null
          ? _parseValueAtCursor(depth + 1)
          : _parseNestedTuple(nested, depth + 1);
      members.add(JsonMember(field.key, value));
    }
    _skipHorizontalWhitespace();
    _expect(0x29, 'Expected ) to close nested table tuple');
    return JsonObjectNode(members);
  }

  void _ensureSameRowValue() {
    if (_isAtEnd || isLonLineBreak(source.codeUnitAt(_offset))) {
      _fail('Expected a table cell value');
    }
  }

  String _parseRowTailKey() {
    if (_isAtEnd) {
      _fail('Expected an object key');
    }
    final key = source.codeUnitAt(_offset) == 0x22
        ? _parseQuotedString()
        : _readKeyBeforeColon();
    _skipHorizontalWhitespace();
    _expect(0x3A, 'Expected a colon after the object key');
    return key;
  }

  String _parseObjectKey() {
    _skipWhitespace();
    if (_isAtEnd) {
      _fail('Expected an object key');
    }

    final key = source.codeUnitAt(_offset) == 0x22
        ? _parseQuotedString()
        : _readKeyBeforeColon();
    _skipWhitespace();
    _expect(0x3A, 'Expected a colon after the object key');
    return key;
  }

  String _readKeyBeforeColon() {
    final source = this.source;
    final length = source.length;
    final start = _offset;
    var offset = start;
    while (offset < length) {
      final code = source.codeUnitAt(offset);
      if (code == 0x3A || isLonWhitespace(code)) {
        break;
      }
      if (code == 0x28 ||
          code == 0x29 ||
          code == 0x2C ||
          code == 0x3B ||
          code == 0x5B ||
          code == 0x5D ||
          code == 0x7B ||
          code == 0x7D) {
        _offset = offset;
        _fail('Invalid character in bare object key');
      }
      offset++;
    }
    _offset = offset;
    if (start == offset) {
      _fail('Expected an object key');
    }
    final key = source.substring(start, offset);
    if (!canUseBareLonKey(key)) {
      _failAt('Invalid bare object key must be quoted', start);
    }
    return key;
  }

  String _parseQuotedString() {
    final parsed = parseJsonStringAt(
      source,
      _offset,
      requireVisibleLiterals: true,
    );
    _offset = parsed.nextOffset;
    return parsed.value;
  }

  String _readBareToken() {
    final source = this.source;
    final length = source.length;
    final start = _offset;
    var offset = start;
    while (offset < length && !isLonTokenDelimiter(source.codeUnitAt(offset))) {
      offset++;
    }
    _offset = offset;
    if (start == offset) {
      _fail('Expected a LON token');
    }
    return source.substring(start, offset);
  }

  bool _skipWhitespace() {
    final source = this.source;
    final length = source.length;
    final start = _offset;
    var offset = start;
    while (offset < length && isLonWhitespace(source.codeUnitAt(offset))) {
      offset++;
    }
    _offset = offset;
    return offset != start;
  }

  bool _skipHorizontalWhitespace() {
    final source = this.source;
    final length = source.length;
    final start = _offset;
    var offset = start;
    while (offset < length &&
        isLonHorizontalWhitespace(source.codeUnitAt(offset))) {
      offset++;
    }
    _offset = offset;
    return offset != start;
  }

  bool _consumeIf(int code) {
    if (!_isAtEnd && source.codeUnitAt(_offset) == code) {
      _offset++;
      return true;
    }
    return false;
  }

  void _expect(int code, String message) {
    if (!_consumeIf(code)) {
      _fail(message);
    }
  }

  void _reserveSchemaField(int tableOffset) {
    if (_schemaFields >= maxExpandedElements) {
      _failAt(
        'Schema field limit of $maxExpandedElements exceeded',
        tableOffset,
      );
    }
    _schemaFields++;
  }

  void _reserve(int count) {
    if (count > maxExpandedElements - _expandedElements) {
      _fail('Expanded element limit of $maxExpandedElements exceeded');
    }
    _expandedElements += count;
  }

  Never _fail(String message) {
    throw FormatException(message, source, _offset);
  }

  Never _failAt(String message, int offset) {
    throw FormatException(message, source, offset);
  }

  bool get _isAtEnd => _offset >= source.length;
}

enum _TableSeparator { row, end, none }

final class _RecordSchema {
  _RecordSchema(this.fields)
      : fieldCount = _countFields(fields),
        valueCount = _countValues(fields),
        maxPathDepth = _calculateMaxPathDepth(fields);

  final List<_SchemaField> fields;
  final int fieldCount;
  final int valueCount;
  final int maxPathDepth;

  static int _countFields(List<_SchemaField> fields) {
    var count = fields.length;
    for (final field in fields) {
      count += field.nested?.fieldCount ?? 0;
    }
    return count;
  }

  static int _countValues(List<_SchemaField> fields) {
    var count = 0;
    for (final field in fields) {
      final nested = field.nested;
      count += nested?.valueCount ?? 1;
    }
    return count;
  }

  static int _calculateMaxPathDepth(List<_SchemaField> fields) {
    var depth = fields.isEmpty ? 0 : 1;
    for (final field in fields) {
      final nested = field.nested;
      if (nested == null) {
        continue;
      }
      final candidate = nested.maxPathDepth + 1;
      if (candidate > depth) {
        depth = candidate;
      }
    }
    return depth;
  }
}

final class _SchemaField {
  const _SchemaField(this.key, this.nested);

  final String key;
  final _RecordSchema? nested;
}
