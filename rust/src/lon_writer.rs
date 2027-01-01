//! Canonical LON v2 serialization of node trees (port of `lon_writer.dart`).

use crate::error::LonError;
use crate::json_string::{
    exact_string_from_units, json_string_utf8_length, utf8_length, write_json_string,
};
use crate::json_writer::LimitedWriter;
use crate::node::{Member, Node};
use crate::syntax::{bare_eligible_units, is_reserved_ascii_bytes, is_reserved_lon_token};

const MIN_TABLE_ROWS: usize = 3;
const MAX_INLINE_PRETTY_MEMBERS: usize = 6;
const MAX_INLINE_PRETTY_ARRAY_ITEMS: usize = 6;
const MAX_INLINE_PRETTY_BYTES: usize = 100;

pub(crate) struct LonWriter {
    use_tables: bool,
    pretty: bool,
    max_output_code_units: usize,
    /// Reused widening scratch for bare ASCII strings, so the hot path never
    /// allocates a `String` per value.
    scratch: Vec<u8>,
}

impl LonWriter {
    pub(crate) fn new(use_tables: bool, pretty: bool, max_output_code_units: usize) -> Self {
        Self {
            use_tables,
            pretty,
            max_output_code_units,
            scratch: Vec::new(),
        }
    }

    pub(crate) fn write(&mut self, node: &Node) -> Result<String, LonError> {
        let capacity = crate::json_writer::estimate_output_bytes(node);
        let mut out = LimitedWriter::with_capacity(self.max_output_code_units, capacity);
        self.write_value(&mut out, node, 0, false)?;
        Ok(out.into_string())
    }

    fn write_value(
        &mut self,
        out: &mut LimitedWriter,
        node: &Node,
        depth: usize,
        inline: bool,
    ) -> Result<(), LonError> {
        match node {
            Node::Null => out.push_str("null"),
            Node::Bool(true) => out.push_str("true"),
            Node::Bool(false) => out.push_str("false"),
            Node::Number(lexeme) => out.push_str(lexeme),
            Node::String(units) => self.write_string(out, units),
            Node::Array(values) => {
                if self.use_tables && self.write_record_table(out, values, depth, inline)? {
                    return Ok(());
                }
                self.write_array(out, values, depth, inline)
            }
            Node::Object(members) => self.write_object(out, members, depth, inline),
        }
    }

    /// Spaces separate array items when non-empty and every item is `null`,
    /// `true`, `false`, or a safely bare string.
    fn write_array(
        &mut self,
        out: &mut LimitedWriter,
        values: &[Node],
        depth: usize,
        inline: bool,
    ) -> Result<(), LonError> {
        out.push_byte(b'[')?;
        let use_spaces = !values.is_empty()
            && values.iter().all(|value| match value {
                Node::Null | Node::Bool(_) => true,
                Node::String(units) => self.is_bare_string(units),
                _ => false,
            });
        if use_spaces {
            for (index, value) in values.iter().enumerate() {
                if index > 0 {
                    out.push_byte(b' ')?;
                }
                match value {
                    Node::Null => out.push_str("null")?,
                    Node::Bool(true) => out.push_str("true")?,
                    Node::Bool(false) => out.push_str("false")?,
                    Node::String(units) => {
                        if self.fill_ascii_scratch(units) {
                            out.push_ascii_bytes(&self.scratch)?;
                        } else {
                            let text = exact_string_from_units(units)
                                .expect("a bare string has scalar values");
                            out.push_str(&text)?;
                        }
                    }
                    _ => unreachable!("checked above"),
                }
            }
            return out.push_byte(b']');
        }
        let multiline = self.pretty && !inline && values.iter().any(is_container);
        for (index, value) in values.iter().enumerate() {
            if multiline {
                self.write_line_break(out, depth + 1)?;
            } else if index > 0 {
                out.push_byte(b',')?;
            }
            self.write_value(out, value, depth + 1, inline)?;
            if multiline && index + 1 != values.len() {
                out.push_byte(b',')?;
            }
        }
        if multiline {
            self.write_line_break(out, depth)?;
        }
        out.push_byte(b']')
    }

    fn write_object(
        &mut self,
        out: &mut LimitedWriter,
        members: &[Member],
        depth: usize,
        inline: bool,
    ) -> Result<(), LonError> {
        out.push_byte(b'{')?;
        let multiline = self.pretty
            && !inline
            && !members.is_empty()
            && !(depth > 0 && self.is_inline_pretty_object(members));
        let child_inline = inline || (self.pretty && !multiline);
        for (index, member) in members.iter().enumerate() {
            if multiline {
                self.write_line_break(out, depth + 1)?;
            } else if index > 0 {
                out.push_byte(b' ')?;
            }
            self.write_key(out, &member.key)?;
            out.push_byte(b':')?;
            if multiline {
                out.push_byte(b' ')?;
            }
            self.write_value(out, &member.value, depth + 1, child_inline)?;
        }
        if multiline {
            self.write_line_break(out, depth)?;
        }
        out.push_byte(b'}')
    }

    fn is_inline_pretty_object(&mut self, members: &[Member]) -> bool {
        if members.is_empty() || members.len() > MAX_INLINE_PRETTY_MEMBERS {
            return false;
        }
        let mut total = 2usize; // `{` + `}`
        for (index, member) in members.iter().enumerate() {
            if index > 0 {
                total += 1;
            }
            total += key_byte_length(&member.key) + 1;
            let Some(value_len) = self.inline_pretty_value_byte_len(&member.value) else {
                return false;
            };
            total += value_len;
            if total > MAX_INLINE_PRETTY_BYTES {
                return false;
            }
        }
        true
    }

    fn inline_pretty_value_byte_len(&mut self, node: &Node) -> Option<usize> {
        match node {
            Node::Null => Some(4),
            Node::Bool(true) => Some(4),
            Node::Bool(false) => Some(5),
            Node::Number(lexeme) => Some(lexeme.len()),
            Node::String(units) => Some(self.string_byte_length(units)),
            Node::Object(members) => members.is_empty().then_some(2),
            Node::Array(values) => {
                if values.is_empty() {
                    return Some(2);
                }
                if values.len() > MAX_INLINE_PRETTY_ARRAY_ITEMS {
                    return None;
                }
                let mut total = 2 + values.len() - 1;
                for item in values {
                    total += self.inline_pretty_scalar_byte_len(item)?;
                    if total > MAX_INLINE_PRETTY_BYTES {
                        return None;
                    }
                }
                Some(total)
            }
        }
    }

    fn inline_pretty_scalar_byte_len(&mut self, node: &Node) -> Option<usize> {
        match node {
            Node::Null => Some(4),
            Node::Bool(true) => Some(4),
            Node::Bool(false) => Some(5),
            Node::Number(lexeme) => Some(lexeme.len()),
            Node::String(units) => Some(self.string_byte_length(units)),
            Node::Array(_) | Node::Object(_) => None,
        }
    }

    fn write_record_table(
        &mut self,
        out: &mut LimitedWriter,
        values: &[Node],
        depth: usize,
        inline: bool,
    ) -> Result<bool, LonError> {
        if values.len() < MIN_TABLE_ROWS {
            return Ok(false);
        }
        let Node::Object(first_members) = &values[0] else {
            return Ok(false);
        };
        let mut rows = Vec::with_capacity(values.len());
        rows.push(first_members.as_slice());
        for value in &values[1..] {
            let Node::Object(members) = value else {
                return Ok(false);
            };
            rows.push(members.as_slice());
        }

        let Some(schema) = Schema::infer_top_level(&rows) else {
            return Ok(false);
        };
        if schema.fields.is_empty()
            || schema.value_count < 2
            || !self.should_use_table(rows.len(), &schema)
        {
            return Ok(false);
        }

        out.push_byte(b'[')?;
        if self.pretty && !inline {
            self.write_line_break(out, depth + 1)?;
            out.push_byte(b'{')?;
            self.write_schema(out, &schema)?;
            out.push_byte(b'}')?;
            for members in rows {
                self.write_line_break(out, depth + 1)?;
                self.write_row(out, &schema, members, depth + 1)?;
            }
            self.write_line_break(out, depth)?;
            out.push_byte(b']')?;
            return Ok(true);
        }

        out.push_byte(b'{')?;
        self.write_schema(out, &schema)?;
        out.push_byte(b'}')?;
        for members in rows {
            out.push_byte(b';')?;
            self.write_row(out, &schema, members, depth + 1)?;
        }
        out.push_byte(b']')?;
        Ok(true)
    }

    /// Deterministic UTF-8 byte-cost gate comparing prefix table structure
    /// against the ordinary object-array prefix structure.
    fn should_use_table(&self, row_count: usize, schema: &Schema) -> bool {
        let ordinary_bytes = row_count
            .saturating_add(1)
            .saturating_add(row_count.saturating_mul(schema.object_structural_len));
        let table_bytes = 4usize.saturating_add(schema.encoded_len).saturating_add(
            row_count.saturating_mul(1usize.saturating_add(schema.row_structural_len)),
        );
        table_bytes <= ordinary_bytes
    }

    /// Row cells and tail extensions always render inline on a single line.
    fn write_row(
        &mut self,
        out: &mut LimitedWriter,
        schema: &Schema,
        members: &[Member],
        depth: usize,
    ) -> Result<(), LonError> {
        self.write_tuple_cells(out, schema, members, depth)?;
        for member in &members[schema.fields.len()..] {
            out.push_byte(b' ')?;
            self.write_key(out, &member.key)?;
            out.push_byte(b':')?;
            self.write_value(out, &member.value, depth, true)?;
        }
        Ok(())
    }

    fn write_tuple_cells(
        &mut self,
        out: &mut LimitedWriter,
        schema: &Schema,
        members: &[Member],
        depth: usize,
    ) -> Result<(), LonError> {
        for (index, field) in schema.fields.iter().enumerate() {
            if index > 0 {
                out.push_byte(b' ')?;
            }
            let member = &members[index];
            match &field.nested {
                None => self.write_value(out, &member.value, depth, true)?,
                Some(nested) => {
                    let Node::Object(nested_members) = &member.value else {
                        unreachable!(
                            "schema inference keeps nested fields aligned with object cells"
                        );
                    };
                    out.push_byte(b'(')?;
                    self.write_tuple_cells(out, nested, nested_members, depth)?;
                    out.push_byte(b')')?;
                }
            }
        }
        Ok(())
    }

    fn write_line_break(&self, out: &mut LimitedWriter, depth: usize) -> Result<(), LonError> {
        out.push_byte(b'\n')?;
        for _ in 0..depth {
            out.push_str("  ")?;
        }
        Ok(())
    }

    /// Whether the string value can render unquoted, without building it.
    fn is_bare_string(&mut self, units: &[u16]) -> bool {
        if !bare_eligible_units(units, true) {
            return false;
        }
        if self.fill_ascii_scratch(units) {
            !is_reserved_ascii_bytes(&self.scratch)
        } else {
            match exact_string_from_units(units) {
                Some(text) => !is_reserved_lon_token(&text),
                None => false,
            }
        }
    }

    fn string_byte_length(&mut self, units: &[u16]) -> usize {
        if self.is_bare_string(units) {
            utf8_length(units)
        } else {
            json_string_utf8_length(units)
        }
    }

    /// Widens `units` into the scratch buffer when they are all ASCII.
    /// Returns false for non-ASCII input, which needs exact decoding.
    fn fill_ascii_scratch(&mut self, units: &[u16]) -> bool {
        if !units.iter().all(|&u| u < 0x80) {
            return false;
        }
        self.scratch.clear();
        self.scratch.extend(units.iter().map(|&u| u as u8));
        true
    }

    /// Writes a string value bare when allowed, quoted JSON otherwise.
    fn write_string(&mut self, out: &mut LimitedWriter, units: &[u16]) -> Result<(), LonError> {
        if bare_eligible_units(units, true) {
            if self.fill_ascii_scratch(units) {
                if !is_reserved_ascii_bytes(&self.scratch) {
                    return out.push_ascii_bytes(&self.scratch);
                }
            } else if let Some(text) = exact_string_from_units(units) {
                if !is_reserved_lon_token(&text) {
                    return out.push_str(&text);
                }
            }
        }
        write_json_string(out, units)
    }

    /// Writes an object key bare when allowed, quoted JSON otherwise.
    /// Reserved spellings stay bare in the key position; colons always quote.
    fn write_key(&mut self, out: &mut LimitedWriter, units: &[u16]) -> Result<(), LonError> {
        if bare_eligible_units(units, false) {
            if self.fill_ascii_scratch(units) {
                return out.push_ascii_bytes(&self.scratch);
            }
            if let Some(text) = exact_string_from_units(units) {
                return out.push_str(&text);
            }
        }
        write_json_string(out, units)
    }

    fn write_schema(
        &mut self,
        out: &mut LimitedWriter,
        schema: &Schema<'_>,
    ) -> Result<(), LonError> {
        for (index, field) in schema.fields.iter().enumerate() {
            if index > 0 {
                out.push_byte(b' ')?;
            }
            self.write_key(out, field.key)?;
            if let Some(nested) = &field.nested {
                out.push_byte(b'(')?;
                self.write_schema(out, nested)?;
                out.push_byte(b')')?;
            }
        }
        Ok(())
    }
}

fn is_container(node: &Node) -> bool {
    matches!(node, Node::Array(_) | Node::Object(_))
}

struct Schema<'a> {
    fields: Vec<SchemaField<'a>>,
    encoded_len: usize,
    row_structural_len: usize,
    object_structural_len: usize,
    value_count: usize,
}

struct SchemaField<'a> {
    key: &'a [u16],
    nested: Option<Schema<'a>>,
}

impl<'a> Schema<'a> {
    fn new(fields: Vec<SchemaField<'a>>) -> Self {
        let mut encoded_len = fields.len().saturating_sub(1);
        let mut row_structural_len = fields.len().saturating_sub(1);
        let mut object_structural_len = 2;
        let mut value_count = 0;

        for (index, field) in fields.iter().enumerate() {
            let key_len = key_byte_length(field.key);
            encoded_len += key_len;
            object_structural_len += key_len + 1 + usize::from(index != 0);
            match &field.nested {
                None => value_count += 1,
                Some(nested) => {
                    encoded_len += 2 + nested.encoded_len;
                    row_structural_len += 2 + nested.row_structural_len;
                    object_structural_len += nested.object_structural_len;
                    value_count += nested.value_count;
                }
            }
        }

        Self {
            fields,
            encoded_len,
            row_structural_len,
            object_structural_len,
            value_count,
        }
    }

    /// Infers a top-level table schema from the common ordered key prefix of
    /// `rows`, factoring uniform non-empty nested objects into parenthesized
    /// tuples while keeping heterogeneous or nullable object columns as leaf
    /// cells and applying the trailing object-leaf guardrail before row tails.
    fn infer_top_level(rows: &[&'a [Member]]) -> Option<Self> {
        let first = rows.first()?;
        let mut prefix_len = first.len();
        let mut max_len = prefix_len;
        for row in &rows[1..] {
            if row.len() > max_len {
                max_len = row.len();
            }
            if row.len() < prefix_len {
                prefix_len = row.len();
            }
            for index in 0..prefix_len {
                if row[index].key != first[index].key {
                    prefix_len = index;
                    break;
                }
            }
            if prefix_len == 0 {
                return None;
            }
        }

        let mut fields = Vec::with_capacity(prefix_len);
        for index in 0..prefix_len {
            let nested = Self::try_infer_nested_column(rows, index);
            fields.push(SchemaField {
                key: first[index].key.as_slice(),
                nested,
            });
        }

        if max_len > prefix_len {
            while let Some(last) = fields.last() {
                if last.nested.is_some() {
                    break;
                }
                let col_index = fields.len() - 1;
                if rows
                    .iter()
                    .any(|row| matches!(row[col_index].value, Node::Object(_)))
                {
                    fields.pop();
                } else {
                    break;
                }
            }
        }

        if fields.is_empty() {
            return None;
        }
        Some(Self::new(fields))
    }

    fn try_infer_nested_column(rows: &[&'a [Member]], column_index: usize) -> Option<Self> {
        let Node::Object(first_members) = &rows[0][column_index].value else {
            return None;
        };
        if first_members.is_empty() {
            return None;
        }
        let mut nested_rows = Vec::with_capacity(rows.len());
        nested_rows.push(first_members.as_slice());
        for row in &rows[1..] {
            let Node::Object(members) = &row[column_index].value else {
                return None;
            };
            if members.is_empty() {
                return None;
            }
            nested_rows.push(members.as_slice());
        }
        Self::infer_uniform_nested(&nested_rows)
    }

    fn infer_uniform_nested(rows: &[&'a [Member]]) -> Option<Self> {
        let first = rows.first()?;
        if first.is_empty() {
            return None;
        }
        for row in &rows[1..] {
            if row.len() != first.len() {
                return None;
            }
            if row.iter().zip(first.iter()).any(|(a, b)| a.key != b.key) {
                return None;
            }
        }

        let mut fields = Vec::with_capacity(first.len());
        for (index, member) in first.iter().enumerate() {
            let nested = Self::try_infer_nested_column(rows, index);
            fields.push(SchemaField {
                key: member.key.as_slice(),
                nested,
            });
        }
        Some(Self::new(fields))
    }
}

fn key_byte_length(key: &[u16]) -> usize {
    if bare_eligible_units(key, false) {
        utf8_length(key)
    } else {
        json_string_utf8_length(key)
    }
}
