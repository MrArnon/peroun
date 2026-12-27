use peroun_config::document::{apply, parse};
use peroun_config::limits::{MAX_JSON_DEPTH, MAX_SETTINGS_BYTES};
use peroun_config::{Edit, Problem};
use serde_json::{Value, json};

const PARSABLE: &[&str] = &[
    "indent-two.json",
    "indent-four.json",
    "indent-tab.json",
    "crlf.json",
    "bom.json",
    "no-final-newline.json",
    "code-keys.json",
    "hooks-each-type.json",
    "secrets.json",
    "unknown-key.json",
    "wrong-type.json",
    "deep-64.json",
];

fn fixture(name: &str) -> String {
    let path = format!(
        "{}/../../fixtures/config/settings/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn p(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| s.to_string()).collect()
}

fn lf(lines: &[&str]) -> String {
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn n<T: TryInto<usize>>(x: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    x.try_into().unwrap()
}

fn ok(text: &str, edits: &[Edit]) -> String {
    match apply(text, edits) {
        Ok(out) => out,
        Err(e) => panic!("refused at {:?}: {}", e.path, e.message),
    }
}

fn refused(text: &str, edits: &[Edit]) -> Problem {
    match apply(text, edits) {
        Ok(out) => panic!("applied: {out:?}"),
        Err(e) => e,
    }
}

fn value_of(text: &str) -> Value {
    match parse(text) {
        Ok(doc) => doc.value().clone(),
        Err(e) => panic!("{}:{} {}", e.line, e.column, e.message),
    }
}

fn walk(value: &Value, at: &[String], out: &mut Vec<(Vec<String>, Value)>) {
    let children: Vec<(String, &Value)> = match value {
        Value::Object(map) => map.iter().map(|(k, v)| (k.clone(), v)).collect(),
        Value::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v))
            .collect(),
        _ => Vec::new(),
    };
    for (key, child) in children {
        let mut next = at.to_vec();
        next.push(key);
        out.push((next.clone(), child.clone()));
        walk(child, &next, out);
    }
}

// Setting a value to one whose first and last bytes differ from the old span's makes the changed
// region exactly the old value's span.
fn span_by_set(text: &str, path: &[String], old: &Value) -> String {
    let sentinel = match old {
        Value::Null => json!(7),
        _ => Value::Null,
    };
    let new = ok(text, &[Edit::Set(path.to_vec(), sentinel.clone())]);
    let (a, b) = (text.as_bytes(), new.as_bytes());
    let pre = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let room = a.len().min(b.len()) - pre;
    let suf = a
        .iter()
        .rev()
        .zip(b.iter().rev())
        .take(room)
        .take_while(|(x, y)| x == y)
        .count();
    assert_eq!(&new[pre..new.len() - suf], sentinel.to_string(), "{path:?}");
    text[pre..text.len() - suf].to_string()
}

#[test]
fn spans_cover_every_value() {
    for name in PARSABLE {
        let text = fixture(name);
        let value = value_of(&text);
        let mut all = Vec::new();
        walk(&value, &[], &mut all);
        assert!(!all.is_empty(), "{name}");
        for (path, old) in all {
            let span = span_by_set(&text, &path, &old);
            let cut: Value = serde_json::from_str(&span)
                .unwrap_or_else(|e| panic!("{name} {path:?}: {span:?} {e}"));
            assert_eq!(cut, old, "{name} {path:?}");
        }
    }
}

#[test]
fn set_replaces_only_the_value() {
    for name in [
        "indent-two.json",
        "indent-four.json",
        "indent-tab.json",
        "crlf.json",
        "bom.json",
        "no-final-newline.json",
        "unknown-key.json",
        "wrong-type.json",
    ] {
        let text = fixture(name);
        let key = "\"model\": ";
        let at = text.find(key).unwrap() + key.len();
        let old = if name == "wrong-type.json" {
            "5"
        } else {
            "\"sample-model\""
        };
        assert!(text[at..].starts_with(old), "{name}");
        let want = format!("{}\"sample-other\"{}", &text[..at], &text[at + old.len()..]);
        let edit = Edit::Set(p(&["model"]), json!("sample-other"));
        assert_eq!(ok(&text, &[edit]), want, "{name}");
    }

    let text = fixture("indent-two.json");
    let edit = Edit::Set(p(&["sampleOuter", "sampleInner", "leaf"]), json!("x"));
    let want = text.replace(
        "    \"SAMPLE_VAR\": \"sample\"\n  }\n}\n",
        &lf(&[
            "    \"SAMPLE_VAR\": \"sample\"",
            "  },",
            "  \"sampleOuter\": {",
            "    \"sampleInner\": {",
            "      \"leaf\": \"x\"",
            "    }",
            "  }",
            "}",
        ]),
    );
    assert_ne!(want, text);
    assert_eq!(ok(&text, &[edit]), want);
}

#[test]
fn new_members_use_the_file_indent() {
    for (name, unit) in [
        ("indent-two.json", "  "),
        ("indent-four.json", "    "),
        ("indent-tab.json", "\t"),
    ] {
        let text = fixture(name);
        let (i1, i2, i3) = (unit.to_string(), unit.repeat(2), unit.repeat(3));
        let tail = format!("{i2}\"SAMPLE_VAR\": \"sample\"\n{i1}}}\n}}\n");
        assert!(text.ends_with(&tail), "{name}");
        let member = Edit::Set(p(&["env", "SAMPLE_NEW"]), json!("new"));
        let want = text.replace(
            &tail,
            &format!("{i2}\"SAMPLE_VAR\": \"sample\",\n{i2}\"SAMPLE_NEW\": \"new\"\n{i1}}}\n}}\n"),
        );
        assert_eq!(ok(&text, &[member]), want, "{name}");

        let object = Edit::Set(p(&["sampleObject"]), json!({ "a": [1, 2] }));
        let want = text.replace(
            &format!("{i1}}}\n}}\n"),
            &format!(
                "{i1}}},\n{i1}\"sampleObject\": {{\n{i2}\"a\": [\n{i3}1,\n{i3}2\n{i2}]\n{i1}}}\n}}\n"
            ),
        );
        assert_eq!(ok(&text, &[object]), want, "{name}");
    }

    let none = Edit::Set(p(&["model"]), json!("x"));
    assert_eq!(ok("{}\n", &[none]), lf(&["{", "  \"model\": \"x\"", "}"]));

    let four = lf(&["{", "    \"env\": {},", "    \"model\": \"x\"", "}"]);
    let empty_object = Edit::Set(p(&["env", "A"]), json!("b"));
    let want = lf(&[
        "{",
        "    \"env\": {",
        "        \"A\": \"b\"",
        "    },",
        "    \"model\": \"x\"",
        "}",
    ]);
    assert_eq!(ok(&four, &[empty_object]), want);

    let tab = lf(&["{", "\t\"permissions\": {", "\t\t\"allow\": []", "\t}", "}"]);
    let empty_list = Edit::Insert(p(&["permissions", "allow"]), 0, json!("Read"));
    let want = lf(&[
        "{",
        "\t\"permissions\": {",
        "\t\t\"allow\": [",
        "\t\t\t\"Read\"",
        "\t\t]",
        "\t}",
        "}",
    ]);
    assert_eq!(ok(&tab, &[empty_list]), want);
}

const MODEL: &str = "  \"model\": \"sample-model\",\n";
const PERMISSIONS: &str = "  \"permissions\": {\n    \"allow\": [\n      \"Bash(echo sample)\"\n    ],\n    \"deny\": [\n      \"Read(./secrets/**)\"\n    ]\n  },\n";
const ENV: &str = "  \"env\": {\n    \"SAMPLE_VAR\": \"sample\"\n  }\n";

fn list(items: &[&str]) -> String {
    let body: Vec<String> = items.iter().map(|i| format!("    {i}")).collect();
    format!("{{\n  \"allow\": [\n{}\n  ]\n}}\n", body.join(",\n"))
}

#[test]
fn remove_takes_its_comma() {
    let text = fixture("indent-two.json");
    assert_eq!(text, format!("{{\n{MODEL}{PERMISSIONS}{ENV}}}\n"));
    let first = ok(&text, &[Edit::Remove(p(&["model"]))]);
    assert_eq!(first, format!("{{\n{PERMISSIONS}{ENV}}}\n"));
    let middle = ok(&text, &[Edit::Remove(p(&["permissions"]))]);
    assert_eq!(middle, format!("{{\n{MODEL}{ENV}}}\n"));
    let last = ok(&text, &[Edit::Remove(p(&["env"]))]);
    let permissions = PERMISSIONS.strip_suffix(",\n").unwrap();
    assert_eq!(last, format!("{{\n{MODEL}{permissions}\n}}\n"));
    let nested = ok(&text, &[Edit::Remove(p(&["permissions", "deny"]))]);
    let allow =
        "  \"permissions\": {\n    \"allow\": [\n      \"Bash(echo sample)\"\n    ]\n  },\n";
    assert_eq!(nested, format!("{{\n{MODEL}{allow}{ENV}}}\n"));

    let only = ok(
        &lf(&["{", "  \"model\": \"x\"", "}"]),
        &[Edit::Remove(p(&["model"]))],
    );
    assert!(only == "{\n}\n" || only == "{}\n", "{only:?}");

    let three = list(&["\"a\"", "\"b\"", "\"c\""]);
    let at = |i| ok(&three, &[Edit::RemoveAt(p(&["allow"]), i)]);
    assert_eq!(at(0), list(&["\"b\"", "\"c\""]));
    assert_eq!(at(1), list(&["\"a\"", "\"c\""]));
    assert_eq!(at(2), list(&["\"a\"", "\"b\""]));
    let one = ok(&list(&["\"a\""]), &[Edit::RemoveAt(p(&["allow"]), 0)]);
    let shapes = ["{\n  \"allow\": [\n  ]\n}\n", "{\n  \"allow\": []\n}\n"];
    assert!(shapes.contains(&one.as_str()), "{one:?}");
}

#[test]
fn insert_and_remove_at_in_lists() {
    let three = list(&["\"a\"", "\"b\"", "\"c\""]);
    let insert = |i| ok(&three, &[Edit::Insert(p(&["allow"]), i, json!("x"))]);
    assert_eq!(insert(0), list(&["\"x\"", "\"a\"", "\"b\"", "\"c\""]));
    assert_eq!(insert(1), list(&["\"a\"", "\"x\"", "\"b\"", "\"c\""]));
    assert_eq!(insert(3), list(&["\"a\"", "\"b\"", "\"c\"", "\"x\""]));

    let past = refused(&three, &[Edit::Insert(p(&["allow"]), 4, json!("x"))]);
    assert!(past.path.contains("allow"), "{:?}", past.path);
    let gone = refused(&three, &[Edit::RemoveAt(p(&["allow"]), 3)]);
    assert!(gone.path.contains("allow"), "{:?}", gone.path);
    let missing = refused(
        &three,
        &[Edit::Insert(p(&["sampleMissing"]), 0, json!("x"))],
    );
    assert!(missing.path.contains("sampleMissing"), "{:?}", missing.path);
    let not_object = refused(&three, &[Edit::Set(p(&["allow", "a", "b"]), json!(1))]);
    assert!(not_object.path.contains("allow"), "{:?}", not_object.path);
}

#[test]
fn move_keeps_the_item_bytes() {
    let items = ["\"a\"", "{\"k\": 1.0}", "\"c\\u00e9\"", "1e3"];
    let text = list(&items);
    let moved = |from: usize, to: usize| {
        let mut order: Vec<&str> = items.to_vec();
        let item = order.remove(from);
        order.insert(to, item);
        list(&order)
    };
    for (from, to) in [(0, 3), (3, 0), (1, 2), (2, 1), (0, 1), (2, 2), (0, 0)] {
        let out = ok(&text, &[Edit::Move(p(&["allow"]), from, to)]);
        assert_eq!(out, moved(from, to), "{from} to {to}");
        assert_eq!(out.matches(items[from]).count(), 1, "{from} to {to}");
    }
    assert_eq!(ok(&text, &[Edit::Move(p(&["allow"]), 2, 2)]), text);

    for (from, to) in [(4, 0), (0, 4), (9, 9)] {
        let problem = refused(&text, &[Edit::Move(p(&["allow"]), from, to)]);
        assert!(problem.path.contains("allow"), "{:?}", problem.path);
    }

    let inline = "{\"allow\": [\"a\", \"b\", \"c\"]}\n";
    let out = ok(inline, &[Edit::Move(p(&["allow"]), 0, 2)]);
    assert_eq!(out, "{\"allow\": [\"b\", \"c\", \"a\"]}\n");
}

#[test]
fn line_ends_and_final_newline_are_kept() {
    let add = || Edit::Set(p(&["env", "SAMPLE_NEW"]), json!("new"));
    let added = |text: &str, nl: &str| {
        let old = format!("    \"SAMPLE_VAR\": \"sample\"{nl}  }}");
        assert!(text.contains(&old));
        text.replace(
            &old,
            &format!("    \"SAMPLE_VAR\": \"sample\",{nl}    \"SAMPLE_NEW\": \"new\"{nl}  }}"),
        )
    };

    let crlf = fixture("crlf.json");
    assert_eq!(ok(&crlf, &[add()]), added(&crlf, "\r\n"));
    let removed = crlf.replace("  \"model\": \"sample-model\",\r\n", "");
    assert_eq!(ok(&crlf, &[Edit::Remove(p(&["model"]))]), removed);

    let two = fixture("indent-two.json");
    assert_eq!(ok(&two, &[add()]), added(&two, "\n"));

    let mixed = two.replacen("{\n", "{\r\n", 1);
    let out = ok(&mixed, &[add()]);
    assert_eq!(out, added(&mixed, "\n"));
    assert!(out.starts_with("{\r\n"));

    let bare = fixture("no-final-newline.json");
    assert!(bare.ends_with('}'));
    let out = ok(&bare, &[add()]);
    assert_eq!(out, added(&bare, "\n"));
    assert!(out.ends_with('}'));
    assert!(ok(&two, &[add()]).ends_with("}\n"));

    let new_file = ok("{}\n", &[Edit::Set(p(&["model"]), json!("x"))]);
    assert_eq!(new_file, "{\n  \"model\": \"x\"\n}\n");
}

#[test]
fn bom_is_kept() {
    let text = fixture("bom.json");
    assert!(text.starts_with('\u{feff}'));
    let set = ok(&text, &[Edit::Set(p(&["model"]), json!("sample-other"))]);
    assert_eq!(set, text.replace("\"sample-model\"", "\"sample-other\""));
    let removed = ok(&text, &[Edit::Remove(p(&["model"]))]);
    assert_eq!(removed, text.replace(MODEL, ""));
    assert!(removed.starts_with("\u{feff}{\n"));
}

#[test]
fn unknown_keys_survive_byte_for_byte() {
    let text = lf(&[
        "{",
        "  \"sampleNumbers\": {\"one\": 1.0, \"big\": 1e3, \"neg\": -0.50, \"exp\": 2E-2},",
        "  \"sampleText\": \"caf\\u00e9 \\\"quoted\\\" \\/ tab\\t\",",
        "  \"model\": \"sample-model\",",
        "  \"sampleList\" : [ true,false , null ],",
        "  \"env\": {",
        "    \"SAMPLE_VAR\": \"sample\"",
        "  }",
        "}",
    ]);
    let out = ok(&text, &[Edit::Set(p(&["model"]), json!("sample-other"))]);
    assert_eq!(out, text.replace("\"sample-model\"", "\"sample-other\""));
    let out = ok(
        &text,
        &[Edit::Set(p(&["env", "SAMPLE_VAR"]), json!("other"))],
    );
    assert_eq!(
        out,
        text.replace("\"SAMPLE_VAR\": \"sample\"", "\"SAMPLE_VAR\": \"other\"")
    );
    let out = ok(&text, &[Edit::Remove(p(&["model"]))]);
    assert_eq!(out, text.replace("  \"model\": \"sample-model\",\n", ""));
    for kept in [
        "1.0",
        "1e3",
        "-0.50",
        "2E-2",
        "\\u00e9",
        "\\/",
        "[ true,false , null ]",
    ] {
        assert!(out.contains(kept), "{kept}");
    }
}

#[test]
fn apply_refuses_an_edit_that_means_something_else() {
    let text = fixture("duplicate-key.json");
    for edit in [
        Edit::Set(p(&["model"]), json!("sample-other")),
        Edit::Remove(p(&["model"])),
        Edit::Set(p(&["sampleOther"]), json!(1)),
    ] {
        let problem = refused(&text, &[edit]);
        assert!(
            problem.path == "model" || problem.message.contains("model"),
            "{:?}",
            problem.path
        );
    }
    assert_eq!(text, fixture("duplicate-key.json"));

    let nested = lf(&[
        "{",
        "  \"env\": {\"A\": \"1\", \"A\": \"2\"},",
        "  \"model\": \"x\"",
        "}",
    ]);
    let problem = refused(&nested, &[Edit::Set(p(&["model"]), json!("y"))]);
    assert!(
        problem.path.contains("env") || problem.message.contains("env"),
        "{:?}",
        problem.path
    );
}

fn nested(depth: usize) -> String {
    format!(
        "{}{{\"leaf\": \"sample\"}}{}\n",
        "{\"k\": ".repeat(depth - 1),
        "}".repeat(depth - 1)
    )
}

fn sized(bytes: usize) -> String {
    let shell = "{\"pad\": \"\"}\n";
    format!("{{\"pad\": \"{}\"}}\n", "a".repeat(bytes - shell.len()))
}

#[test]
fn depth_and_size_are_capped() {
    let max = n(MAX_JSON_DEPTH);
    assert!(parse(&nested(max)).is_ok());
    assert!(parse(&nested(max + 1)).is_err());
    let deep = apply(&nested(max + 1), &[Edit::Set(p(&["model"]), json!("x"))]);
    assert!(deep.is_err());
    assert!(parse(&fixture("deep-64.json")).is_ok());

    let max = n(MAX_SETTINGS_BYTES);
    assert_eq!(sized(max).len(), max);
    assert!(parse(&sized(max)).is_ok());
    assert!(parse(&sized(max + 1)).is_err());
    assert!(apply(&sized(max + 1), &[Edit::Remove(p(&["pad"]))]).is_err());

    for top in ["[]\n", "\"sample\"\n", "1\n", "null\n", "true\n", ""] {
        assert!(parse(top).is_err(), "{top:?}");
    }
}

#[test]
fn duplicate_keys_are_found() {
    let top = parse(&fixture("duplicate-key.json")).unwrap();
    assert_eq!(top.duplicate_key().as_deref(), Some("model"));

    let text = lf(&[
        "{",
        "  \"a\": {\"b\": 1, \"c\": {\"d\": 1, \"d\": 2}},",
        "  \"e\": {\"f\": 1, \"f\": 2},",
        "  \"g\": 1,",
        "  \"g\": 2",
        "}",
    ]);
    let doc = parse(&text).unwrap();
    assert_eq!(doc.duplicate_key().as_deref(), Some("a.c.d"));

    let same_name_apart = "{\"a\": {\"x\": 1}, \"b\": {\"x\": 1}, \"x\": 1}\n";
    assert_eq!(parse(same_name_apart).unwrap().duplicate_key(), None);
    for name in PARSABLE {
        let doc = parse(&fixture(name)).unwrap();
        assert_eq!(doc.duplicate_key(), None, "{name}");
    }
}

fn error_at(text: &str) -> (usize, usize) {
    match parse(text) {
        Ok(_) => panic!("parsed: {text:?}"),
        Err(e) => {
            assert!(!e.message.is_empty());
            assert!(!e.message.contains('\n'), "{:?}", e.message);
            (e.line, e.column)
        }
    }
}

#[test]
fn parse_errors_name_line_and_column() {
    assert_eq!(error_at(&fixture("unparsable.json")), (3, 1));
    assert_eq!(error_at("{\r\n  \"a\": 1,\r\n}\r\n"), (3, 1));
    assert_eq!(error_at("{\n  // sample\n  \"a\": 1\n}\n"), (2, 3));
    assert_eq!(error_at("{\r\n  // sample\r\n  \"a\": 1\r\n}\r\n"), (2, 3));
    assert_eq!(error_at("{\n  \"model: \"x\"\n}\n"), (2, 12));
    assert_eq!(error_at("{\r\n  \"model: \"x\"\r\n}\r\n"), (2, 12));
    assert_eq!(error_at("{\n  \"\u{e9}\u{e9}\" 2\n}\n"), (2, 8));
    assert_eq!(error_at("\u{feff}{\n  \"a\": 1,\n}\n"), (3, 1));
    for bad in [
        "{'a': 1}\n",
        "{\"a\": NaN}\n",
        "{\"a\": [1, 2,]}\n",
        "{\"a\": 1} /* tail */\n",
        "{\"a\": 01}\n",
        "{\"a\": \"tab\there\"}\n",
    ] {
        error_at(bad);
    }
    assert!(parse(&fixture("crlf.json")).is_ok());
    assert!(parse(&fixture("bom.json")).is_ok());
}
