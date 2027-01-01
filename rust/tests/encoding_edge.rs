//! Ports of `dart/test/encoding_edges_test.dart`.

use lon::{json_to_lon, lon_to_json, LonCodec};
use serde_json::json;

fn expect_format_error<T: std::fmt::Debug>(result: Result<T, lon::LonError>, context: &str) {
    let Err(error) = result else {
        panic!("expected a format error for {context:?}, got {result:?}")
    };
    assert_eq!(error.kind(), lon::ErrorKind::Format, "context: {context:?}");
}

// ------------------------------------------------ table selection thresholds

#[test]
fn two_row_arrays_stay_explicit_while_three_row_arrays_use_tables() {
    assert_eq!(
        json_to_lon(r#"[{"a":1,"b":2},{"a":3,"b":4}]"#).unwrap(),
        "[{a:1 b:2},{a:3 b:4}]"
    );
    assert_eq!(
        json_to_lon(r#"[{"a":1,"b":2,"c":3},{"a":4,"b":5,"c":6}]"#).unwrap(),
        "[{a:1 b:2 c:3},{a:4 b:5 c:6}]"
    );
    assert_eq!(
        json_to_lon(r#"[{"a":1,"b":2},{"a":3,"b":4},{"a":5,"b":6}]"#).unwrap(),
        "[{a b};1 2;3 4;5 6]"
    );
    assert_eq!(
        json_to_lon(r#"[{"简":1,"体":2},{"简":3,"体":4},{"简":5,"体":6}]"#).unwrap(),
        "[{简 体};1 2;3 4;5 6]"
    );
    let heavy = serde_json::to_string(&json!([
        {"a": "x".repeat(60), "b": "y".repeat(60)},
        {"a": "z".repeat(60), "b": "w".repeat(60)},
        {"a": "p".repeat(60), "b": "q".repeat(60)},
    ]))
    .unwrap();
    assert!(json_to_lon(&heavy).unwrap().starts_with("[{a b};"));
}

#[test]
fn nested_uniform_objects_factor_into_parenthesized_tuples() {
    assert_eq!(
        json_to_lon(
            r#"[{"id":1,"m":{"x":2,"y":3}},{"id":4,"m":{"x":5,"y":6}},{"id":7,"m":{"x":8,"y":9}}]"#
        )
        .unwrap(),
        "[{id m(x y)};1 (2 3);4 (5 6);7 (8 9)]"
    );
    assert_eq!(
        json_to_lon(
            r#"[{"a":{"x":{"p":1,"q":2}},"b":3},{"a":{"x":{"p":4,"q":5}},"b":6},{"a":{"x":{"p":7,"q":8}},"b":9}]"#
        )
        .unwrap(),
        "[{a(x(p q)) b};((1 2)) 3;((4 5)) 6;((7 8)) 9]"
    );
    assert_eq!(
        json_to_lon(
            r#"[{"u":{"id":1,"name":"Ada"}},{"u":{"id":2,"name":"Bob"}},{"u":{"id":3,"name":"Lin"}}]"#
        )
        .unwrap(),
        "[{u(id name)};(1 Ada);(2 Bob);(3 Lin)]"
    );
}

#[test]
fn single_field_or_single_leaf_schemas_never_select_a_table() {
    assert_eq!(
        json_to_lon(r#"[{"a":1},{"a":2},{"a":3}]"#).unwrap(),
        "[{a:1},{a:2},{a:3}]"
    );
    assert_eq!(
        json_to_lon(r#"[{"a":{"b":1}},{"a":{"b":2}},{"a":{"b":3}}]"#).unwrap(),
        "[{a:{b:1}},{a:{b:2}},{a:{b:3}}]"
    );
    assert_eq!(
        json_to_lon(r#"[{"a":{"b":{"c":1}}},{"a":{"b":{"c":2}}},{"a":{"b":{"c":3}}}]"#).unwrap(),
        "[{a:{b:{c:1}}},{a:{b:{c:2}}},{a:{b:{c:3}}}]"
    );
}

#[test]
fn semi_uniform_tables_handle_heterogeneous_cells_and_row_tails() {
    assert_eq!(
        json_to_lon(r#"[{"a":1,"m":{"x":1}},{"a":2,"m":{"x":1,"y":2}},{"a":3,"m":{"z":3}}]"#)
            .unwrap(),
        "[{a m};1 {x:1};2 {x:1 y:2};3 {z:3}]"
    );
    assert_eq!(
        json_to_lon(r#"[{"a":1,"m":{"x":1}},{"a":2,"m":null},{"a":3,"m":7}]"#).unwrap(),
        "[{a m};1 {x:1};2 null;3 7]"
    );
    assert_eq!(
        json_to_lon(r#"[{"a":{},"c":2},{"a":{},"c":4},{"a":{},"c":6}]"#).unwrap(),
        "[{a c};{} 2;{} 4;{} 6]"
    );
    assert_eq!(
        json_to_lon(
            r#"[{"id":1,"name":"Ada"},{"id":2,"name":"Bob","note":null},{"id":3,"name":"Lin","note":"ok","extra":1}]"#
        )
        .unwrap(),
        "[{id name};1 Ada;2 Bob note:null;3 Lin note:ok extra:1]"
    );
    assert_eq!(
        json_to_lon(
            r#"[{"id":1,"name":"Ada","m":{"x":1}},{"id":2,"name":"Bob","m":{"y":2},"err":"bad"},{"id":3,"name":"Lin","m":null}]"#
        )
        .unwrap(),
        "[{id name};1 Ada m:{x:1};2 Bob m:{y:2} err:bad;3 Lin m:null]"
    );
    assert_eq!(
        json_to_lon(
            r#"[{"id":1,"name":"Ada","m1":{"a":1},"m2":{"b":2}},{"id":2,"name":"Bob","m1":null,"m2":{"c":3},"err":"x"},{"id":3,"name":"Lin","m1":{"d":4},"m2":null}]"#
        )
        .unwrap(),
        "[{id name};1 Ada m1:{a:1} m2:{b:2};2 Bob m1:null m2:{c:3} err:x;3 Lin m1:{d:4} m2:null]"
    );
    assert_eq!(
        json_to_lon(
            r#"[{"id":1,"m1":{"x":10},"m2":{"b":2}},{"id":2,"m1":{"x":20},"m2":{"c":3},"err":"x"},{"id":3,"m1":{"x":30},"m2":null}]"#
        )
        .unwrap(),
        "[{id m1(x)};1 (10) m2:{b:2};2 (20) m2:{c:3} err:x;3 (30) m2:null]"
    );
    assert_eq!(
        json_to_lon(
            r#"[{"id":1,"a":{"b":1,"c":{"x":1}}},{"id":2,"a":{"b":2,"c":null}},{"id":3,"a":{"b":3,"c":{"y":2}}}]"#
        )
        .unwrap(),
        "[{id a(b c)};1 (1 {x:1});2 (2 null);3 (3 {y:2})]"
    );
    let dup_table = r#"[{"a":1,"a":2,"b":3},{"a":4,"a":5},{"a":6,"a":7,"a":8}]"#;
    assert_eq!(
        json_to_lon(dup_table).unwrap(),
        "[{a a};1 2 b:3;4 5;6 7 a:8]"
    );
    assert_eq!(
        lon_to_json("[{a a};1 2 b:3;4 5;6 7 a:8]").unwrap(),
        dup_table
    );
    let exotic_tails = r#"[{"id":1,"name":"Ada","":10,"a:b":20},{"id":2,"name":"Bob","a|b":30,"don't":40},{"id":3,"name":"Lin","null":50,"01":60,"a\nb":70}]"#;
    let exotic_lon = json_to_lon(exotic_tails).unwrap();
    assert_eq!(
        exotic_lon,
        r#"[{id name};1 Ada "":10 "a:b":20;2 Bob a|b:30 don't:40;3 Lin null:50 01:60 "a\nb":70]"#
    );
    assert_eq!(lon_to_json(&exotic_lon).unwrap(), exotic_tails);
    let nested_table_tail = r#"[{"id":1,"items":[{"k":1,"v":2},{"k":3,"v":4},{"k":5,"v":6}],"note":"ok"},{"id":2,"items":[]},{"id":3,"items":[]}]"#;
    let nested_table_tail_lon = json_to_lon(nested_table_tail).unwrap();
    assert_eq!(
        nested_table_tail_lon,
        "[{id items};1 [{k v};1 2;3 4;5 6] note:ok;2 [];3 []]"
    );
    assert_eq!(
        lon_to_json(&nested_table_tail_lon).unwrap(),
        nested_table_tail
    );
    assert_eq!(
        lon_to_json(
            &LonCodec::new()
                .pretty(true)
                .json_to_lon(nested_table_tail)
                .unwrap()
        )
        .unwrap(),
        nested_table_tail
    );
    assert_eq!(
        json_to_lon(r#"[{"id":1,"m":{"x":1}},{"id":2,"m":{"y":2},"err":"bad"},{"id":3,"m":null}]"#)
            .unwrap(),
        "[{id:1 m:{x:1}},{id:2 m:{y:2} err:bad},{id:3 m:null}]"
    );
    assert_eq!(
        json_to_lon(r#"[{"a":1,"b":2},3,{"a":4,"b":5}]"#).unwrap(),
        "[{a:1 b:2},3,{a:4 b:5}]"
    );
    assert_eq!(json_to_lon(r#"[{"a":1,"b":2}]"#).unwrap(), "[{a:1 b:2}]");
    assert_eq!(
        json_to_lon(r#"{"r":[{"a":1,"b":2},{"a":3,"b":4},{"a":5,"b":6}]}"#).unwrap(),
        "{r:[{a b};1 2;3 4;5 6]}"
    );
}

// -------------------------------------------------------- text API fidelity

#[test]
fn preserves_repeated_members_three_or_more_times_in_order() {
    let source = r#"{"a":1,"b":2,"a":3,"a":4,"c":5,"a":6}"#;
    let lon = json_to_lon(source).unwrap();
    assert_eq!(lon, "{a:1 b:2 a:3 a:4 c:5 a:6}");
    assert_eq!(lon_to_json(&lon).unwrap(), source);
    assert_eq!(json_to_lon(&lon_to_json(&lon).unwrap()).unwrap(), lon);
    assert_eq!(
        lon_to_json("{a:1 a:2 a:3}").unwrap(),
        r#"{"a":1,"a":2,"a":3}"#
    );
    assert_eq!(
        LonCodec::new().decode("{a:1 b:2 a:3}").unwrap(),
        json!({"a": 3, "b": 2})
    );
}

#[test]
fn preserves_extreme_number_lexemes_verbatim() {
    let source = r#"[{"a":-0,"b":0.0e0,"c":1e+09,"d":-0.0,"e":1E-3},{"a":1e+09,"b":-0,"c":0.0e0,"d":-0.0,"e":1E-3},{"a":0,"b":1,"c":2,"d":3,"e":4}]"#;
    let lon = json_to_lon(source).unwrap();
    assert_eq!(
        lon,
        "[{a b c d e};-0 0.0e0 1e+09 -0.0 1E-3;1e+09 -0 0.0e0 -0.0 1E-3;0 1 2 3 4]"
    );
    assert_eq!(lon_to_json(&lon).unwrap(), source);
}

#[test]
fn preserves_a_huge_integer_lexeme_through_the_text_pipeline() {
    let source = r#"{"n":123456789012345678901234567890}"#;
    let lon = json_to_lon(source).unwrap();
    assert_eq!(lon, "{n:123456789012345678901234567890}");
    assert_eq!(lon_to_json(&lon).unwrap(), source);
    assert_eq!(json_to_lon(&lon_to_json(&lon).unwrap()).unwrap(), lon);
    assert_eq!(
        LonCodec::new().decode(&lon).unwrap(),
        json!({"n": 1.2345678901234568e29})
    );
}

#[test]
fn preserves_empty_member_names() {
    let source = r#"{"":1,"a":{"":2}}"#;
    let lon = json_to_lon(source).unwrap();
    assert_eq!(lon, r#"{"":1 a:{"":2}}"#);
    assert_eq!(lon_to_json(&lon).unwrap(), source);
    assert_eq!(json_to_lon(&lon_to_json(&lon).unwrap()).unwrap(), lon);
    assert_eq!(
        LonCodec::new().decode(&lon).unwrap(),
        json!({"": 1, "a": {"": 2}})
    );
}

#[test]
fn preserves_escaped_and_surrogate_pair_member_names() {
    let source = r#"{"\ud800":1,"a\u0000b":2,"😀":3}"#;
    let lon = json_to_lon(source).unwrap();
    assert_eq!(lon, "{\"\\ud800\":1 \"a\\u0000b\":2 😀:3}");
    assert_eq!(lon_to_json(&lon).unwrap(), source);
    assert_eq!(json_to_lon(&lon_to_json(&lon).unwrap()).unwrap(), lon);
}

#[test]
fn interleaves_escaped_strings_across_nested_object_in_array_members() {
    let source = r#"[{"a":"x\ty","b":{"c":"u\nv"},"d":[1,{"e":"q\"r"}],"f":2},{"a":"x\ty","b":{"c":"u\nv"},"d":[2,{"e":"q\"r"}],"f":3},{"a":"x\ty","b":{"c":"u\nv"},"d":[3,{"e":"q\"r"}],"f":4}]"#;
    let lon = json_to_lon(source).unwrap();
    assert_eq!(
        lon,
        r#"[{a b(c) d f};"x\ty" ("u\nv") [1,{e:"q\"r"}] 2;"x\ty" ("u\nv") [2,{e:"q\"r"}] 3;"x\ty" ("u\nv") [3,{e:"q\"r"}] 4]"#
    );
    assert_eq!(lon_to_json(&lon).unwrap(), source);
    assert_eq!(json_to_lon(&lon_to_json(&lon).unwrap()).unwrap(), lon);
}

// -------------------------------------------------- ambiguity quoting rules

#[test]
fn quotes_every_json_adjacent_literal_and_dot_as_a_string_value() {
    const TOKENS: [&str; 33] = [
        "NaN",
        "nan",
        "Infinity",
        "inf",
        "-Infinity",
        "+Infinity",
        "-inf",
        ".NaN",
        "+.inf",
        "undefined",
        "null",
        "NULL",
        "true",
        "TRUE",
        "false",
        "False",
        "None",
        "none",
        "nil",
        "yes",
        "YES",
        "no",
        "NO",
        "on",
        "ON",
        "off",
        "OFF",
        "y",
        "Y",
        "n",
        "N",
        "~",
        ".",
    ];
    for token in TOKENS {
        let json = serde_json::to_string(token).unwrap();
        assert_eq!(json_to_lon(&json).unwrap(), json, "token {token}");
    }
    assert_eq!(json_to_lon("\"T\"").unwrap(), "T");
    assert_eq!(json_to_lon("\"F\"").unwrap(), "F");
    assert_eq!(json_to_lon("\"x\"").unwrap(), "x");
    assert_eq!(json_to_lon("\"..\"").unwrap(), "..");
}

#[test]
fn applies_the_apostrophe_colon_and_pipe_rules() {
    assert_eq!(json_to_lon("\"don't\"").unwrap(), "don't");
    assert_eq!(json_to_lon("\"O'Reilly\"").unwrap(), "O'Reilly");
    assert_eq!(
        json_to_lon("\"https://lon.dev/docs\"").unwrap(),
        "https://lon.dev/docs"
    );
    assert_eq!(
        json_to_lon("\"2026-08-02T12:30:00Z\"").unwrap(),
        "2026-08-02T12:30:00Z"
    );
    assert_eq!(json_to_lon("\"a|b\"").unwrap(), "a|b");
    assert_eq!(json_to_lon("\"std::io::Error\"").unwrap(), "std::io::Error");
    assert_eq!(json_to_lon("\"简:体\"").unwrap(), "简:体");
    assert_eq!(json_to_lon("\"😀:😀\"").unwrap(), "😀:😀");

    assert_eq!(json_to_lon("\"'abc\"").unwrap(), "\"'abc\"");
    assert_eq!(json_to_lon("\"abc'\"").unwrap(), "\"abc'\"");
    assert_eq!(json_to_lon("\"'abc'\"").unwrap(), "\"'abc'\"");
    assert_eq!(json_to_lon("\"'\"").unwrap(), "\"'\"");
    assert_eq!(json_to_lon("\":8080\"").unwrap(), "\":8080\"");
    assert_eq!(json_to_lon("\"foo:\"").unwrap(), "\"foo:\"");
    assert_eq!(json_to_lon("\":\"").unwrap(), "\":\"");
    assert_eq!(json_to_lon("\":简\"").unwrap(), "\":简\"");
    assert_eq!(json_to_lon("\"简:\"").unwrap(), "\"简:\"");
    assert_eq!(json_to_lon("\"😀:\"").unwrap(), "\"😀:\"");
    assert_eq!(
        json_to_lon(r#"{"a:b":1,"a|b":2}"#).unwrap(),
        "{\"a:b\":1 a|b:2}"
    );

    assert_eq!(lon_to_json("don't").unwrap(), "\"don't\"");
    assert_eq!(
        lon_to_json("https://lon.dev").unwrap(),
        "\"https://lon.dev\""
    );
    assert_eq!(lon_to_json("a|b").unwrap(), "\"a|b\"");
    expect_format_error(lon_to_json("'abc"), "leading apostrophe");
    expect_format_error(lon_to_json("abc'"), "trailing apostrophe");
    expect_format_error(lon_to_json(":8080"), "leading colon");
    expect_format_error(lon_to_json("foo:"), "trailing colon");
}

#[test]
fn quotes_strings_containing_structural_punctuation() {
    for punctuation in ["(", ")", "[", "]", "{", "}", ",", ";", "\"", "\\"] {
        let value = format!("a{punctuation}b");
        let json = serde_json::to_string(&value).unwrap();
        assert_eq!(json_to_lon(&json).unwrap(), json, "token {value}");
    }
    assert_eq!(json_to_lon("\",\"").unwrap(), "\",\"");
    assert_eq!(json_to_lon("\"()\"").unwrap(), "\"()\"");
    assert_eq!(
        json_to_lon("\"a:b;c,d|e[f]g{h}(i)\"").unwrap(),
        "\"a:b;c,d|e[f]g{h}(i)\""
    );
}

#[test]
fn quotes_numeric_looking_strings_that_json_would_misread() {
    const QUOTED: [&str; 14] = [
        "1e", "1e+", "1.", ".5", "._", "0x10", "0X10", "0b101", "0o77", "+1", "-01", "01", "1_000",
        "1.e3",
    ];
    for token in QUOTED {
        let json = serde_json::to_string(token).unwrap();
        assert_eq!(json_to_lon(&json).unwrap(), json, "token {token}");
    }
    for token in ["1e", ".5", "0x10", "+1", "01", "1_000"] {
        let source = format!("[{token}]");
        expect_format_error(lon_to_json(&source), &format!("bare {token}"));
    }
    for lexeme in ["0", "-0", "1", "-12.5e+2", "1e+02", "10"] {
        assert_eq!(json_to_lon(lexeme).unwrap(), lexeme, "lexeme {lexeme}");
    }
    for token in [
        "1-2",
        "e",
        "0x",
        "Infinityx",
        "1x",
        "x1",
        "a1e",
        "1_",
        "1_.5",
        "1__2",
    ] {
        let json = serde_json::to_string(token).unwrap();
        assert_eq!(json_to_lon(&json).unwrap(), token, "token {token}");
    }
}
