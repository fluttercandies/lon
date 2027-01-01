//! Strict LON v2 text parser producing node trees (port of `lon_parser.dart`).

use crate::error::LonError;
use crate::json_string::{parse_json_string_at, units_from_str};
use crate::node::{Member, Node};
use crate::syntax::{
    can_use_bare_lon_key, can_use_bare_lon_string, is_ascii_bare_forbidden, is_ascii_lon_delimiter,
    is_ascii_lon_horizontal_whitespace, is_ascii_lon_line_break, is_ascii_lon_whitespace,
    is_json_number_token, is_lon_horizontal_whitespace, is_lon_line_break, is_lon_whitespace,
    is_reserved_ascii_bytes,
};

enum TableSeparator {
    Row,
    End,
    None,
}

pub(crate) struct LonTextParser<'a> {
    source: &'a str,
    bytes: &'a [u8],
    pos: usize,
    max_depth: usize,
    max_expanded_elements: usize,
    expanded_elements: usize,
    schema_fields: usize,
}

impl<'a> LonTextParser<'a> {
    pub(crate) fn new(source: &'a str, max_depth: usize, max_expanded_elements: usize) -> Self {
        Self {
            source,
            bytes: source.as_bytes(),
            pos: 0,
            max_depth,
            max_expanded_elements,
            expanded_elements: 0,
            schema_fields: 0,
        }
    }

    pub(crate) fn parse(mut self) -> Result<Node, LonError> {
        self.skip_whitespace();
        if self.is_at_end() {
            return Err(LonError::format_at("Expected a LON value", self.pos));
        }
        let value = self.parse_value(0)?;
        self.skip_whitespace();
        if !self.is_at_end() {
            return Err(LonError::format_at("Unexpected trailing content", self.pos));
        }
        Ok(value)
    }

    fn parse_value(&mut self, depth: usize) -> Result<Node, LonError> {
        self.skip_whitespace();
        self.parse_value_at_cursor(depth)
    }

    fn parse_value_at_cursor(&mut self, depth: usize) -> Result<Node, LonError> {
        if depth > self.max_depth {
            return Err(LonError::format_at(
                format!("Maximum nesting depth of {} exceeded", self.max_depth),
                self.pos,
            ));
        }
        let Some(&first) = self.bytes.get(self.pos) else {
            return Err(LonError::format_at("Expected a LON value", self.pos));
        };
        match first {
            b'"' => return Ok(Node::String(self.parse_quoted_string()?)),
            b'[' => return self.parse_array(depth),
            b'{' => return self.parse_object(depth),
            _ => {}
        }

        // Single-pass scan for bare tokens: classifies literals, numbers, and
        // ASCII bare-string eligibility without rescanning the token.
        let start = self.pos;
        let bytes = self.bytes;
        let mut pos = start;
        let mut all_bare_safe_ascii = true;
        while pos < bytes.len() {
            let byte = bytes[pos];
            if byte < 0x80 {
                if is_ascii_lon_delimiter(byte) {
                    break;
                }
                if is_ascii_bare_forbidden(byte) {
                    all_bare_safe_ascii = false;
                }
                pos += 1;
                continue;
            }
            let c = self.char_at(pos);
            if is_lon_whitespace(c as u32) {
                break;
            }
            all_bare_safe_ascii = false;
            pos += c.len_utf8();
        }
        self.pos = pos;
        if pos == start {
            return Err(LonError::format_at("Expected a LON token", start));
        }

        let token = &self.source[start..pos];
        let token_bytes = &bytes[start..pos];
        match first {
            b'n' if token == "null" => return Ok(Node::Null),
            b't' if token == "true" => return Ok(Node::Bool(true)),
            b'f' if token == "false" => return Ok(Node::Bool(false)),
            b'-' | b'0'..=b'9' if is_json_number_token(token) => {
                return Ok(Node::Number(token.to_string()));
            }
            _ => {}
        }

        if all_bare_safe_ascii {
            let last = bytes[pos - 1];
            if first == b'\''
                || last == b'\''
                || first == b':'
                || last == b':'
                || is_reserved_ascii_bytes(token_bytes)
            {
                return Err(LonError::format_at(
                    "Ambiguous or invalid bare string must be quoted",
                    start,
                ));
            }
            return Ok(Node::String(
                token_bytes.iter().copied().map(u16::from).collect(),
            ));
        }

        if !can_use_bare_lon_string(token) {
            return Err(LonError::format_at(
                "Ambiguous or invalid bare string must be quoted",
                start,
            ));
        }
        Ok(Node::String(units_from_str(token)))
    }

    /// LL(2) record-table discriminator called right after consuming `[`.
    fn is_record_table_start(&self) -> bool {
        let bytes = self.bytes;
        let mut cursor = self.skip_whitespace_at(self.pos);
        if bytes.get(cursor) != Some(&b'{') {
            return false;
        }
        cursor = self.skip_whitespace_at(cursor + 1);
        if cursor >= bytes.len() || bytes[cursor] == b'}' {
            return false;
        }

        if bytes[cursor] == b'"' {
            cursor += 1;
            let mut closed = false;
            while cursor < bytes.len() {
                let quoted = bytes[cursor];
                cursor += 1;
                if quoted == b'\\' {
                    if cursor >= bytes.len() {
                        return false;
                    }
                    cursor += 1;
                } else if quoted == b'"' {
                    closed = true;
                    break;
                }
            }
            if !closed {
                return false;
            }
        } else {
            let key_start = cursor;
            while cursor < bytes.len() {
                let byte = bytes[cursor];
                if byte == b':' {
                    return false;
                }
                if byte < 0x80 {
                    if byte == b'(' || byte == b'}' || is_ascii_lon_whitespace(byte) {
                        break;
                    }
                    if matches!(byte, b'"' | b')' | b',' | b';' | b'[' | b']' | b'{') {
                        return false;
                    }
                    cursor += 1;
                    continue;
                }
                let c = self.char_at(cursor);
                if is_lon_whitespace(c as u32) {
                    break;
                }
                cursor += c.len_utf8();
            }
            if cursor == key_start {
                return false;
            }
        }

        cursor = self.skip_whitespace_at(cursor);
        bytes.get(cursor).is_some_and(|&byte| byte != b':')
    }

    fn skip_whitespace_at(&self, mut pos: usize) -> usize {
        let bytes = self.bytes;
        while pos < bytes.len() {
            let byte = bytes[pos];
            if is_ascii_lon_whitespace(byte) {
                pos += 1;
                continue;
            }
            if byte < 0x80 {
                break;
            }
            let c = self.char_at(pos);
            if !is_lon_whitespace(c as u32) {
                break;
            }
            pos += c.len_utf8();
        }
        pos
    }

    fn parse_array(&mut self, depth: usize) -> Result<Node, LonError> {
        let table_offset = self.pos;
        self.pos += 1;
        if self.is_record_table_start() {
            return self.parse_record_table(depth, table_offset);
        }

        self.skip_whitespace();
        if self.consume(b']') {
            return Ok(Node::Array(Vec::new()));
        }
        let mut values = Vec::new();
        loop {
            self.reserve(1)?;
            values.push(self.parse_value(depth + 1)?);

            let had_whitespace = self.skip_whitespace();
            if self.consume(b']') {
                return Ok(Node::Array(values));
            }
            if self.consume(b',') {
                self.skip_whitespace();
                if self.is_at_end() || self.bytes[self.pos] == b']' {
                    return Err(LonError::format_at(
                        "Expected an array value after comma",
                        self.pos,
                    ));
                }
                continue;
            }
            if !had_whitespace {
                return Err(LonError::format_at(
                    "Expected whitespace, comma, or ] after array value",
                    self.pos,
                ));
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<Node, LonError> {
        self.pos += 1;
        self.skip_whitespace();
        if self.consume(b'}') {
            return Ok(Node::Object(Vec::new()));
        }
        let mut members = Vec::new();
        loop {
            let key = self.parse_object_key()?;
            self.reserve(1)?;
            let value = self.parse_value(depth + 1)?;
            members.push(Member { key, value });

            let had_whitespace = self.skip_whitespace();
            if self.consume(b'}') {
                return Ok(Node::Object(members));
            }
            if !had_whitespace {
                return Err(LonError::format_at(
                    "Expected whitespace or } after object field",
                    self.pos,
                ));
            }
        }
    }

    fn parse_record_table(&mut self, depth: usize, table_offset: usize) -> Result<Node, LonError> {
        self.skip_whitespace();
        self.expect(b'{', "Expected { to open table header")?;
        let schema = self.parse_schema_header(depth, table_offset)?;

        match self.read_table_separator()? {
            TableSeparator::End => {
                return Err(LonError::format_at(
                    "A table must contain at least two rows",
                    table_offset,
                ));
            }
            TableSeparator::None => {
                return Err(LonError::format_at(
                    "Expected a semicolon or line break after table header",
                    self.pos,
                ));
            }
            TableSeparator::Row => {}
        }

        let mut rows = Vec::new();
        loop {
            self.reserve(schema.field_count.saturating_add(1))?;
            rows.push(self.parse_schema_row(&schema, depth + 1)?);

            match self.read_table_separator()? {
                TableSeparator::End => {
                    if rows.len() < 2 {
                        return Err(LonError::format_at(
                            "A table must contain at least two rows",
                            table_offset,
                        ));
                    }
                    return Ok(Node::Array(rows));
                }
                TableSeparator::None => {
                    return Err(LonError::format_at(
                        "Expected a semicolon, line break, or ] after table row",
                        self.pos,
                    ));
                }
                TableSeparator::Row => {}
            }
        }
    }

    fn read_table_separator(&mut self) -> Result<TableSeparator, LonError> {
        self.skip_horizontal_whitespace();
        let Some(&byte) = self.bytes.get(self.pos) else {
            return Ok(TableSeparator::None);
        };
        if byte == b']' {
            self.pos += 1;
            return Ok(TableSeparator::End);
        }
        if byte == b';' {
            self.pos += 1;
            self.skip_whitespace();
            if self.is_at_end() || self.bytes[self.pos] == b']' {
                return Err(LonError::format_at(
                    "Expected a table row after semicolon",
                    self.pos,
                ));
            }
            return Ok(TableSeparator::Row);
        }
        if self.is_at_line_break() {
            self.skip_whitespace();
            if self.consume(b']') {
                return Ok(TableSeparator::End);
            }
            if self.is_at_end() {
                return Ok(TableSeparator::None);
            }
            return Ok(TableSeparator::Row);
        }
        Ok(TableSeparator::None)
    }

    fn parse_schema_header(
        &mut self,
        depth: usize,
        table_offset: usize,
    ) -> Result<RecordSchema, LonError> {
        let schema = self.parse_schema_fields(b'}', depth, 1, table_offset)?;
        if schema.fields.is_empty() || schema.value_count < 2 {
            return Err(LonError::format_at(
                "A table header must contain at least two value fields",
                table_offset,
            ));
        }
        if depth + schema.max_path_depth + 1 > self.max_depth {
            return Err(LonError::format_at(
                format!("Maximum nesting depth of {} exceeded", self.max_depth),
                table_offset,
            ));
        }
        Ok(schema)
    }

    fn parse_schema_fields(
        &mut self,
        terminator: u8,
        table_depth: usize,
        path_depth: usize,
        table_offset: usize,
    ) -> Result<RecordSchema, LonError> {
        if table_depth + path_depth > self.max_depth {
            return Err(LonError::format_at(
                format!("Maximum nesting depth of {} exceeded", self.max_depth),
                table_offset,
            ));
        }

        let mut fields = Vec::new();
        self.skip_whitespace();

        while self.bytes.get(self.pos) != Some(&terminator) && !self.is_at_end() {
            self.reserve_schema_field(table_offset)?;
            let key = self.parse_schema_key()?;
            let nested = if self.bytes.get(self.pos) == Some(&b'(') {
                let nested_offset = self.pos;
                self.pos += 1;
                let sub =
                    self.parse_schema_fields(b')', table_depth, path_depth + 1, table_offset)?;
                if sub.fields.is_empty() {
                    return Err(LonError::format_at(
                        "Nested table schema cannot be empty",
                        nested_offset,
                    ));
                }
                Some(sub)
            } else {
                None
            };
            fields.push(SchemaField { key, nested });

            let had_whitespace = self.skip_whitespace();
            if self.bytes.get(self.pos) == Some(&terminator) {
                break;
            }
            if !had_whitespace {
                return Err(LonError::format_at(
                    "Schema fields must be separated by whitespace",
                    self.pos,
                ));
            }
        }

        self.expect(terminator, "Unterminated table schema")?;
        Ok(RecordSchema::new(fields))
    }

    fn parse_schema_key(&mut self) -> Result<Vec<u16>, LonError> {
        self.skip_whitespace();
        if self.is_at_end() {
            return Err(LonError::format_at("Expected a table field name", self.pos));
        }
        if self.bytes.get(self.pos) == Some(&b'"') {
            return self.parse_quoted_string();
        }

        let key_offset = self.pos;
        let key = self.read_bare_token()?;
        if !can_use_bare_lon_key(key) {
            return Err(LonError::format_at(
                "Invalid bare table field name must be quoted",
                key_offset,
            ));
        }
        Ok(units_from_str(key))
    }

    fn parse_schema_row(
        &mut self,
        schema: &RecordSchema,
        row_depth: usize,
    ) -> Result<Node, LonError> {
        let mut members = Vec::with_capacity(schema.fields.len());
        for (index, field) in schema.fields.iter().enumerate() {
            if index > 0 {
                if !self.skip_horizontal_whitespace() {
                    return Err(LonError::format_at(
                        "Table fields must be separated by whitespace",
                        self.pos,
                    ));
                }
            } else {
                self.skip_horizontal_whitespace();
            }
            self.ensure_same_row_value()?;
            let value = match &field.nested {
                None => self.parse_value_at_cursor(row_depth + 1)?,
                Some(nested) => self.parse_nested_tuple(nested, row_depth + 1)?,
            };
            members.push(Member {
                key: field.key.clone(),
                value,
            });
        }

        // Fast path for uniform rows (no trailing whitespace or tail extensions).
        if matches!(
            self.bytes.get(self.pos),
            Some(&b';') | Some(&b']') | Some(&b'\n') | Some(&b'\r')
        ) {
            return Ok(Node::Object(members));
        }

        loop {
            let had_whitespace = self.skip_horizontal_whitespace();
            let Some(&byte) = self.bytes.get(self.pos) else {
                break;
            };
            if byte == b';' || byte == b']' || self.is_at_line_break() {
                break;
            }
            if !had_whitespace {
                return Err(LonError::format_at(
                    "Expected whitespace, semicolon, line break, or ] after table cell",
                    self.pos,
                ));
            }
            let key = self.parse_row_tail_key()?;
            self.reserve(1)?;
            self.skip_horizontal_whitespace();
            self.ensure_same_row_value()?;
            let value = self.parse_value_at_cursor(row_depth + 1)?;
            members.push(Member { key, value });
        }

        Ok(Node::Object(members))
    }

    fn parse_nested_tuple(
        &mut self,
        schema: &RecordSchema,
        depth: usize,
    ) -> Result<Node, LonError> {
        self.expect(b'(', "Expected ( to open nested table tuple")?;
        self.skip_horizontal_whitespace();
        let mut members = Vec::with_capacity(schema.fields.len());
        for (index, field) in schema.fields.iter().enumerate() {
            if index > 0 && !self.skip_horizontal_whitespace() {
                return Err(LonError::format_at(
                    "Table fields must be separated by whitespace",
                    self.pos,
                ));
            }
            self.ensure_same_row_value()?;
            let value = match &field.nested {
                None => self.parse_value_at_cursor(depth + 1)?,
                Some(nested) => self.parse_nested_tuple(nested, depth + 1)?,
            };
            members.push(Member {
                key: field.key.clone(),
                value,
            });
        }
        self.skip_horizontal_whitespace();
        self.expect(b')', "Expected ) to close nested table tuple")?;
        Ok(Node::Object(members))
    }

    fn ensure_same_row_value(&self) -> Result<(), LonError> {
        if self.is_at_end() || self.is_at_line_break() {
            return Err(LonError::format_at("Expected a table cell value", self.pos));
        }
        Ok(())
    }

    fn parse_row_tail_key(&mut self) -> Result<Vec<u16>, LonError> {
        if self.is_at_end() {
            return Err(LonError::format_at("Expected an object key", self.pos));
        }
        let key = if self.bytes.get(self.pos) == Some(&b'"') {
            self.parse_quoted_string()?
        } else {
            units_from_str(self.read_key_before_colon()?)
        };
        self.skip_horizontal_whitespace();
        self.expect(b':', "Expected a colon after the object key")?;
        Ok(key)
    }

    fn parse_object_key(&mut self) -> Result<Vec<u16>, LonError> {
        self.skip_whitespace();
        if self.is_at_end() {
            return Err(LonError::format_at("Expected an object key", self.pos));
        }

        let key = if self.bytes.get(self.pos) == Some(&b'"') {
            self.parse_quoted_string()?
        } else {
            units_from_str(self.read_key_before_colon()?)
        };
        self.skip_whitespace();
        self.expect(b':', "Expected a colon after the object key")?;
        Ok(key)
    }

    fn read_key_before_colon(&mut self) -> Result<&'a str, LonError> {
        let start = self.pos;
        let bytes = self.bytes;
        let mut pos = self.pos;
        while pos < bytes.len() {
            let byte = bytes[pos];
            if byte == b':' || is_ascii_lon_whitespace(byte) {
                break;
            }
            if byte < 0x80 {
                if matches!(byte, b'(' | b')' | b',' | b';' | b'[' | b']' | b'{' | b'}') {
                    self.pos = pos;
                    return Err(LonError::format_at(
                        "Invalid character in bare object key",
                        pos,
                    ));
                }
                pos += 1;
                continue;
            }
            let c = self.char_at(pos);
            if is_lon_whitespace(c as u32) {
                break;
            }
            pos += c.len_utf8();
        }
        self.pos = pos;
        if pos == start {
            return Err(LonError::format_at("Expected an object key", start));
        }
        let key = &self.source[start..pos];
        if !can_use_bare_lon_key(key) {
            return Err(LonError::format_at(
                "Invalid bare object key must be quoted",
                start,
            ));
        }
        Ok(key)
    }

    fn parse_quoted_string(&mut self) -> Result<Vec<u16>, LonError> {
        let parsed = parse_json_string_at(self.source, self.pos, true)?;
        self.pos = parsed.next_offset;
        Ok(parsed.units)
    }

    fn read_bare_token(&mut self) -> Result<&'a str, LonError> {
        let start = self.pos;
        let bytes = self.bytes;
        let mut pos = self.pos;
        while pos < bytes.len() {
            let byte = bytes[pos];
            if byte < 0x80 {
                if is_ascii_lon_delimiter(byte) {
                    break;
                }
                pos += 1;
                continue;
            }
            let c = self.char_at(pos);
            if is_lon_whitespace(c as u32) {
                break;
            }
            pos += c.len_utf8();
        }
        self.pos = pos;
        if pos == start {
            return Err(LonError::format_at("Expected a LON token", pos));
        }
        Ok(&self.source[start..pos])
    }

    /// The character starting at `pos`, which must be a UTF-8 boundary holding
    /// a non-ASCII lead byte.
    fn char_at(&self, pos: usize) -> char {
        self.source[pos..]
            .chars()
            .next()
            .expect("pos is on a UTF-8 boundary")
    }

    fn is_at_line_break(&self) -> bool {
        let Some(&byte) = self.bytes.get(self.pos) else {
            return false;
        };
        if byte < 0x80 {
            return is_ascii_lon_line_break(byte);
        }
        is_lon_line_break(self.char_at(self.pos) as u32)
    }

    fn skip_whitespace(&mut self) -> bool {
        let start = self.pos;
        self.pos = self.skip_whitespace_at(start);
        self.pos != start
    }

    fn skip_horizontal_whitespace(&mut self) -> bool {
        let start = self.pos;
        let bytes = self.bytes;
        let mut pos = self.pos;
        while pos < bytes.len() {
            let byte = bytes[pos];
            if is_ascii_lon_horizontal_whitespace(byte) {
                pos += 1;
                continue;
            }
            if byte < 0x80 {
                break;
            }
            let c = self.char_at(pos);
            if !is_lon_horizontal_whitespace(c as u32) {
                break;
            }
            pos += c.len_utf8();
        }
        self.pos = pos;
        pos != start
    }

    fn consume(&mut self, code: u8) -> bool {
        if self.bytes.get(self.pos) == Some(&code) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, code: u8, message: &str) -> Result<(), LonError> {
        if !self.consume(code) {
            return Err(LonError::format_at(message, self.pos));
        }
        Ok(())
    }

    fn reserve_schema_field(&mut self, table_offset: usize) -> Result<(), LonError> {
        if self.schema_fields >= self.max_expanded_elements {
            return Err(LonError::format_at(
                format!(
                    "Schema field limit of {} exceeded",
                    self.max_expanded_elements
                ),
                table_offset,
            ));
        }
        self.schema_fields += 1;
        Ok(())
    }

    fn reserve(&mut self, count: usize) -> Result<(), LonError> {
        if count > self.max_expanded_elements - self.expanded_elements {
            return Err(LonError::format(format!(
                "Expanded element limit of {} exceeded",
                self.max_expanded_elements
            )));
        }
        self.expanded_elements += count;
        Ok(())
    }

    fn is_at_end(&self) -> bool {
        self.pos >= self.bytes.len()
    }
}

struct RecordSchema {
    fields: Vec<SchemaField>,
    field_count: usize,
    value_count: usize,
    max_path_depth: usize,
}

struct SchemaField {
    key: Vec<u16>,
    nested: Option<RecordSchema>,
}

impl RecordSchema {
    fn new(fields: Vec<SchemaField>) -> Self {
        let mut field_count = fields.len();
        let mut value_count = 0;
        let mut max_path_depth = usize::from(!fields.is_empty());
        for field in &fields {
            match &field.nested {
                None => value_count += 1,
                Some(nested) => {
                    field_count += nested.field_count;
                    value_count += nested.value_count;
                    max_path_depth = max_path_depth.max(nested.max_path_depth + 1);
                }
            }
        }
        Self {
            fields,
            field_count,
            value_count,
            max_path_depth,
        }
    }
}
