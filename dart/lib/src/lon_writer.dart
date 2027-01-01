import 'json_node.dart';
import 'json_writer.dart';
import 'lon_syntax.dart';

const _minTableRows = 3;
const _maxInlinePrettyMembers = 6;
const _maxInlinePrettyArrayItems = 6;
const _maxInlinePrettyBytes = 100;

final class LonWriter {
  const LonWriter({
    this.useTables = true,
    this.pretty = false,
    required this.maxOutputCodeUnits,
  });

  final bool useTables;

  /// Renders containers across lines, indented two spaces per nesting depth:
  /// root and nested structured objects expand across lines while compact
  /// flat nested objects stay inline, multiline record tables omit trailing
  /// semicolons, and container-valued arrays place one element per line.
  /// Table rows and scalar arrays stay inline. The output decodes to exactly
  /// the same value as the single-line form.
  final bool pretty;
  final int maxOutputCodeUnits;

  String write(JsonNode node) {
    final buffer = CodeUnitLimitedStringBuffer(maxOutputCodeUnits);
    _writeValue(buffer, node, 0, false);
    return buffer.toString();
  }

  void _writeValue(
    StringSink buffer,
    JsonNode node,
    int depth,
    bool inline,
  ) {
    switch (node) {
      case JsonNullNode():
        buffer.write('null');
      case JsonBooleanNode(:final value):
        buffer.write(value ? 'true' : 'false');
      case JsonNumberNode(:final lexeme):
        buffer.write(lexeme);
      case JsonStringNode(:final value):
        _writeString(buffer, value);
      case JsonArrayNode():
        if (useTables && _writeRecordTable(buffer, node, depth, inline)) {
          return;
        }
        _writeArray(buffer, node, depth, inline);
      case JsonObjectNode():
        _writeObject(buffer, node, depth, inline);
    }
  }

  void _writeArray(
    StringSink buffer,
    JsonArrayNode node,
    int depth,
    bool inline,
  ) {
    buffer.writeCharCode(0x5B);
    var allSpaceScalars = node.values.isNotEmpty;
    for (final value in node.values) {
      if (value is JsonNullNode ||
          value is JsonBooleanNode ||
          (value is JsonStringNode && canUseBareLonString(value.value))) {
        continue;
      }
      allSpaceScalars = false;
      break;
    }
    if (allSpaceScalars) {
      // Space-separated bare strings, booleans, and nulls; every item is
      // already validated, so values are written without revalidation.
      for (var index = 0; index < node.values.length; index++) {
        if (index != 0) {
          buffer.writeCharCode(0x20);
        }
        switch (node.values[index]) {
          case JsonNullNode():
            buffer.write('null');
          case JsonBooleanNode(:final value):
            buffer.write(value ? 'true' : 'false');
          case JsonStringNode(:final value):
            buffer.write(value);
          default:
            throw StateError('Unexpected non-scalar in space-separated array');
        }
      }
      buffer.writeCharCode(0x5D);
      return;
    }

    final multiline = pretty && !inline && node.values.any(_isContainer);
    for (var index = 0; index < node.values.length; index++) {
      if (multiline) {
        _writeLineBreak(buffer, depth + 1);
      } else if (index != 0) {
        buffer.writeCharCode(0x2C);
      }
      _writeValue(buffer, node.values[index], depth + 1, inline);
      if (multiline && index != node.values.length - 1) {
        buffer.writeCharCode(0x2C);
      }
    }
    if (multiline) {
      _writeLineBreak(buffer, depth);
    }
    buffer.writeCharCode(0x5D);
  }

  void _writeObject(
    StringSink buffer,
    JsonObjectNode node,
    int depth,
    bool inline,
  ) {
    buffer.writeCharCode(0x7B);
    final multiline = pretty &&
        !inline &&
        node.members.isNotEmpty &&
        !(depth > 0 && _isInlinePrettyObject(node));
    final childInline = inline || (pretty && !multiline);
    for (var index = 0; index < node.members.length; index++) {
      if (multiline) {
        _writeLineBreak(buffer, depth + 1);
      } else if (index != 0) {
        buffer.writeCharCode(0x20);
      }
      final member = node.members[index];
      _writeKey(buffer, member.key);
      buffer.writeCharCode(0x3A);
      if (multiline) {
        buffer.writeCharCode(0x20);
      }
      _writeValue(buffer, member.value, depth + 1, childInline);
    }
    if (multiline) {
      _writeLineBreak(buffer, depth);
    }
    buffer.writeCharCode(0x7D);
  }

  bool _writeRecordTable(
    StringSink buffer,
    JsonArrayNode node,
    int depth,
    bool inline,
  ) {
    final values = node.values;
    if (values.length < _minTableRows || values.first is! JsonObjectNode) {
      return false;
    }
    final rows = List<JsonObjectNode>.filled(
      values.length,
      values.first as JsonObjectNode,
      growable: false,
    );
    for (var index = 1; index < values.length; index++) {
      final value = values[index];
      if (value is! JsonObjectNode) {
        return false;
      }
      rows[index] = value;
    }

    final schema = _RecordSchema.inferTopLevel(rows);
    if (schema == null ||
        schema.fields.isEmpty ||
        schema.valueCount < 2 ||
        !_shouldUseTable(rows.length, schema)) {
      return false;
    }

    buffer.writeCharCode(0x5B);
    if (pretty && !inline) {
      _writeLineBreak(buffer, depth + 1);
      buffer.writeCharCode(0x7B);
      _writeSchema(buffer, schema);
      buffer.writeCharCode(0x7D);
      for (final row in rows) {
        _writeLineBreak(buffer, depth + 1);
        _writeRow(buffer, schema, row, depth + 1);
      }
      _writeLineBreak(buffer, depth);
      buffer.writeCharCode(0x5D);
      return true;
    }

    buffer.writeCharCode(0x7B);
    _writeSchema(buffer, schema);
    buffer.writeCharCode(0x7D);
    for (final row in rows) {
      buffer.writeCharCode(0x3B);
      _writeRow(buffer, schema, row, depth + 1);
    }
    buffer.writeCharCode(0x5D);
    return true;
  }

  bool _shouldUseTable(int rowCount, _RecordSchema schema) {
    final ordinaryBytes =
        rowCount + 1 + rowCount * schema.objectStructuralByteLength;
    final tableBytes = 4 +
        schema.encodedByteLength +
        rowCount * (1 + schema.rowStructuralByteLength);
    return tableBytes <= ordinaryBytes;
  }

  void _writeSchema(StringSink buffer, _RecordSchema schema) {
    for (var index = 0; index < schema.fields.length; index++) {
      if (index != 0) {
        buffer.writeCharCode(0x20);
      }
      final field = schema.fields[index];
      _writeKey(buffer, field.key);
      final nested = field.nested;
      if (nested != null) {
        buffer.writeCharCode(0x28);
        _writeSchema(buffer, nested);
        buffer.writeCharCode(0x29);
      }
    }
  }

  // Row cells always render inline: a table row stays on one line even when
  // a cell holds a nested table, object, or tail extension.
  void _writeRow(
    StringSink buffer,
    _RecordSchema schema,
    JsonObjectNode row,
    int depth,
  ) {
    _writeTupleCells(buffer, schema, row, depth);
    for (var index = schema.fields.length;
        index < row.members.length;
        index++) {
      buffer.writeCharCode(0x20);
      final member = row.members[index];
      _writeKey(buffer, member.key);
      buffer.writeCharCode(0x3A);
      _writeValue(buffer, member.value, depth, true);
    }
  }

  void _writeTupleCells(
    StringSink buffer,
    _RecordSchema schema,
    JsonObjectNode value,
    int depth,
  ) {
    for (var index = 0; index < schema.fields.length; index++) {
      if (index != 0) {
        buffer.writeCharCode(0x20);
      }
      final field = schema.fields[index];
      final memberValue = value.members[index].value;
      final nested = field.nested;
      if (nested == null) {
        _writeValue(buffer, memberValue, depth, true);
      } else {
        buffer.writeCharCode(0x28);
        _writeTupleCells(buffer, nested, memberValue as JsonObjectNode, depth);
        buffer.writeCharCode(0x29);
      }
    }
  }

  void _writeLineBreak(StringSink buffer, int depth) {
    buffer.writeCharCode(0x0A);
    for (var index = 0; index < depth; index++) {
      buffer.write('  ');
    }
  }

  void _writeString(StringSink buffer, String value) {
    if (canUseBareLonString(value)) {
      buffer.write(value);
    } else {
      writeJsonString(buffer, value);
    }
  }

  void _writeKey(StringSink buffer, String value) {
    if (canUseBareLonKey(value)) {
      buffer.write(value);
    } else {
      writeJsonString(buffer, value);
    }
  }
}

bool _isContainer(JsonNode node) =>
    node is JsonArrayNode || node is JsonObjectNode;

bool _isInlinePrettyObject(JsonObjectNode node) {
  final members = node.members;
  if (members.isEmpty || members.length > _maxInlinePrettyMembers) {
    return false;
  }
  var total = 2; // `{` + `}`
  for (var index = 0; index < members.length; index++) {
    if (index != 0) {
      total += 1;
    }
    final member = members[index];
    total += _lonKeyByteLength(member.key) + 1;
    final valueLen = _inlinePrettyValueByteLength(member.value);
    if (valueLen == null) {
      return false;
    }
    total += valueLen;
    if (total > _maxInlinePrettyBytes) {
      return false;
    }
  }
  return true;
}

int? _inlinePrettyValueByteLength(JsonNode node) {
  switch (node) {
    case JsonNullNode():
      return 4;
    case JsonBooleanNode(:final value):
      return value ? 4 : 5;
    case JsonNumberNode(:final lexeme):
      return lexeme.length;
    case JsonStringNode(:final value):
      return _lonStringByteLength(value);
    case JsonObjectNode(:final members):
      return members.isEmpty ? 2 : null;
    case JsonArrayNode(:final values):
      if (values.isEmpty) {
        return 2;
      }
      if (values.length > _maxInlinePrettyArrayItems) {
        return null;
      }
      var total = 2 + values.length - 1;
      for (final item in values) {
        final scalarLen = _inlinePrettyScalarByteLength(item);
        if (scalarLen == null) {
          return null;
        }
        total += scalarLen;
        if (total > _maxInlinePrettyBytes) {
          return null;
        }
      }
      return total;
  }
}

int? _inlinePrettyScalarByteLength(JsonNode node) => switch (node) {
      JsonNullNode() => 4,
      JsonBooleanNode(:final value) => value ? 4 : 5,
      JsonNumberNode(:final lexeme) => lexeme.length,
      JsonStringNode(:final value) => _lonStringByteLength(value),
      _ => null,
    };

int _lonKeyByteLength(String value) =>
    canUseBareLonKey(value) ? utf8Length(value) : jsonStringUtf8Length(value);

int _lonStringByteLength(String value) => canUseBareLonString(value)
    ? utf8Length(value)
    : jsonStringUtf8Length(value);

final class _RecordSchema {
  factory _RecordSchema(List<_SchemaField> fields) {
    var fieldCount = fields.length;
    var encodedByteLength = fields.isEmpty ? 0 : fields.length - 1;
    var rowStructuralByteLength = fields.isEmpty ? 0 : fields.length - 1;
    var objectStructuralByteLength = 2;
    var valueCount = 0;

    for (var index = 0; index < fields.length; index++) {
      final field = fields[index];
      final keyLength = _lonKeyByteLength(field.key);
      encodedByteLength += keyLength;
      objectStructuralByteLength += keyLength + 1;
      if (index != 0) {
        objectStructuralByteLength++;
      }

      final nested = field.nested;
      if (nested == null) {
        valueCount++;
      } else {
        fieldCount += nested.fieldCount;
        encodedByteLength += 2 + nested.encodedByteLength;
        rowStructuralByteLength += 2 + nested.rowStructuralByteLength;
        objectStructuralByteLength += nested.objectStructuralByteLength;
        valueCount += nested.valueCount;
      }
    }

    return _RecordSchema._(
      fields,
      fieldCount,
      encodedByteLength,
      rowStructuralByteLength,
      objectStructuralByteLength,
      valueCount,
    );
  }

  const _RecordSchema._(
    this.fields,
    this.fieldCount,
    this.encodedByteLength,
    this.rowStructuralByteLength,
    this.objectStructuralByteLength,
    this.valueCount,
  );

  /// Infers a top-level table schema from the common ordered key prefix of
  /// [values]. Columns holding uniform non-empty nested objects factor into
  /// parenthesized nested schemas; heterogeneous or nullable object columns
  /// stay as leaf cells. When any row carries tail members beyond the prefix,
  /// trailing unfactored object-bearing leaf columns are popped back into row
  /// tails so an explicit `{...}` cell never precedes tail `k:v` pairs.
  static _RecordSchema? inferTopLevel(List<JsonObjectNode> values) {
    if (values.isEmpty) {
      return null;
    }
    final first = values.first;
    var prefixLen = first.members.length;
    var maxLen = prefixLen;
    for (var row = 1; row < values.length; row++) {
      final members = values[row].members;
      if (members.length > maxLen) {
        maxLen = members.length;
      }
      if (members.length < prefixLen) {
        prefixLen = members.length;
      }
      for (var index = 0; index < prefixLen; index++) {
        if (members[index].key != first.members[index].key) {
          prefixLen = index;
          break;
        }
      }
      if (prefixLen == 0) {
        return null;
      }
    }

    final fields = <_SchemaField>[];
    for (var index = 0; index < prefixLen; index++) {
      final nested = _tryInferNestedColumn(values, index);
      fields.add(_SchemaField(first.members[index].key, nested));
    }

    if (maxLen > prefixLen) {
      while (fields.isNotEmpty && fields.last.nested == null) {
        final colIndex = fields.length - 1;
        var hasObjectCell = false;
        for (final row in values) {
          if (row.members[colIndex].value is JsonObjectNode) {
            hasObjectCell = true;
            break;
          }
        }
        if (hasObjectCell) {
          fields.removeLast();
        } else {
          break;
        }
      }
    }

    if (fields.isEmpty) {
      return null;
    }
    return _RecordSchema(fields);
  }

  static _RecordSchema? _tryInferNestedColumn(
    List<JsonObjectNode> values,
    int columnIndex,
  ) {
    final firstCandidate = values.first.members[columnIndex].value;
    if (firstCandidate is! JsonObjectNode || firstCandidate.members.isEmpty) {
      return null;
    }
    final nestedValues = List<JsonObjectNode>.filled(
      values.length,
      firstCandidate,
      growable: false,
    );
    for (var row = 1; row < values.length; row++) {
      final candidate = values[row].members[columnIndex].value;
      if (candidate is! JsonObjectNode || candidate.members.isEmpty) {
        return null;
      }
      nestedValues[row] = candidate;
    }
    return _inferUniformNested(nestedValues);
  }

  static _RecordSchema? _inferUniformNested(List<JsonObjectNode> values) {
    final first = values.first;
    final memberCount = first.members.length;
    if (memberCount == 0) {
      return null;
    }
    for (var row = 1; row < values.length; row++) {
      final members = values[row].members;
      if (members.length != memberCount) {
        return null;
      }
      for (var index = 0; index < memberCount; index++) {
        if (members[index].key != first.members[index].key) {
          return null;
        }
      }
    }
    final fields = <_SchemaField>[];
    for (var index = 0; index < memberCount; index++) {
      final nested = _tryInferNestedColumn(values, index);
      fields.add(_SchemaField(first.members[index].key, nested));
    }
    return _RecordSchema(fields);
  }

  final List<_SchemaField> fields;
  final int fieldCount;
  final int encodedByteLength;
  final int rowStructuralByteLength;
  final int objectStructuralByteLength;
  final int valueCount;
}

final class _SchemaField {
  const _SchemaField(this.key, this.nested);

  final String key;
  final _RecordSchema? nested;
}
