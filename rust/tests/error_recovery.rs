//! Ports of `dart/test/error_recovery_test.dart`: rejection coverage for
//! malformed table rows, unterminated structures, and truncated input.

use lon::{json_to_lon, lon_to_json, ErrorKind, LonError};

fn expect_format_error<T: std::fmt::Debug>(result: Result<T, LonError>, context: &str) {
    let Err(error) = result else {
        panic!("expected a format error for {context:?}, got {result:?}")
    };
    assert_eq!(error.kind(), ErrorKind::Format, "context: {context:?}");
}

#[test]
fn rejects_table_row_width_mismatches() {
    for source in [
        "[{a b};1 2;3]",
        "[{a b};1;2 3]",
        "[{a b c};1 2 3;4 5]",
        "[{a(x y) b};(1) 2;(3 4) 5]",
        "[{a(x y) b};1 2 3;4 5 6]",
        "[{a(x y) b};(1 2 3) 4;(5 6) 7]",
        "[{a b};1 2;3 4 5]",
        "[{a b};1 2 3;4 5]",
        "[{a b};;1 2;3 4]",
        "[{a b};1 2;;3 4]",
        "[{a b};1 2;3 4;]",
        "[{a b};1 2;\n]",
        "[{a b}\n1\n2 3\n]",
        "[{a b}\n1   \n2 3\n]",
        "[{a b}\n1\u{2028}2\n3 4\n]",
        "[{a b}\n1 \u{2028}2\n3 4\n]",
        "[{a b}\n1\u{0085}2\n3 4\n]",
        "[{a b}\n1 2 c\n:3\n4 5\n]",
        "[{a b}\n1 2 \"c\"\n:3\n4 5\n]",
        "[{a b}\n1 2 c:\n3\n4 5\n]",
        "[{a(x y) b}\n(1\n2) 3\n(4 5) 6\n]",
        "[{a b}\n;1 2\n3 4\n]",
        "[{a b};1 \"x\"c:2;3 \"y\"]",
        "[{a(x y)};(1 2)c:3;(4 5)]",
        "[{a(x y) b};(1 2)3;(4 5) 6]",
        "[{a b};[1 2];[3 4]]",
        "[{a b};{x:1} {y:2}]",
    ] {
        expect_format_error(lon_to_json(source), source);
    }
}

#[test]
fn rejects_unterminated_structures() {
    for source in [
        "[{a b};]",
        "[{a b};1 2;]",
        "[{a(x y) b};]",
        "[{a b}]",
        "[{a b};1 2",
        "[{a b};1 2;3 4",
        "[{a(x y) b};(1 2) 3",
        "[{a b}\n1 2\n3 4\n",
        "{a:1",
        "{a:1 b:2",
        "[1,2",
        "[[1],[2",
        "{a:{b:{c:1}}",
        "[1 2}3]",
        "{a:1,b:2}",
        "{a:1;b:2}",
        "[1;2]",
    ] {
        expect_format_error(lon_to_json(source), source);
    }
}

#[test]
fn rejects_malformed_quoted_strings() {
    for source in [
        "{a:\"unterminated",
        "[{a b};\"x\" 1;\"y 2]",
        "\"unterminated",
        "{\"key\":",
        r#"{a:"bad\x"}"#,
        r#"[{a b};"x\x" 1;"y" 2]"#,
        r#""bad\q""#,
        r#""\u12""#,
        r#""\uzzzz""#,
        "\"trailing\\",
    ] {
        expect_format_error(lon_to_json(source), source);
    }
    expect_format_error(lon_to_json("\"raw\nnewline\""), "raw newline");
    expect_format_error(lon_to_json("\"raw\u{0}control\""), "raw control");
}

#[test]
fn rejects_every_prefix_of_a_deep_container() {
    let encoded = json_to_lon(
        r#"{"a":{"b":{"c":{"d":{"e":[1,{"f":{"g":2}}],"h":[{"i":1,"j":2},{"i":3,"j":4},{"i":5,"j":6}]}}}}}"#,
    )
    .unwrap();
    for end in 0..encoded.len() {
        expect_format_error(
            lon_to_json(&encoded[..end]),
            &format!("prefix of length {end} of {encoded}"),
        );
    }
    assert!(lon_to_json(&encoded).is_ok());
}

#[test]
fn rejects_every_prefix_of_a_nested_table_header() {
    let source = "[{a(b(c(x))) y};(((0))) 1;(((4))) 5]";
    for end in 0..source.len() {
        expect_format_error(
            lon_to_json(&source[..end]),
            &format!("prefix of length {end} of {source}"),
        );
    }
    assert_eq!(
        lon_to_json(source).unwrap(),
        r#"[{"a":{"b":{"c":{"x":0}}},"y":1},{"a":{"b":{"c":{"x":4}}},"y":5}]"#,
    );
}
