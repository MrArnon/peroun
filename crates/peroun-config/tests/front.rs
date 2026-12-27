use peroun_config::ItemKind;
use peroun_config::front::{check_markdown, front_matter};
use peroun_config::limits::{MAX_FRONT_MATTER_BYTES, MAX_FRONT_MATTER_FIELDS};

fn read(name: &str) -> String {
    let path = format!(
        "{}/../../fixtures/config/front-matter/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn n<T: TryInto<usize>>(x: T) -> usize
where
    T::Error: std::fmt::Debug,
{
    x.try_into().unwrap()
}

fn fields(text: &str) -> (Vec<(String, String)>, usize) {
    match front_matter(text) {
        Ok(Some(found)) => (found.fields, found.body_start),
        Ok(None) => panic!("no front matter in {text:?}"),
        Err(e) => panic!("{e}: {text:?}"),
    }
}

fn field<'a>(found: &'a [(String, String)], key: &str) -> Option<&'a str> {
    found
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn front_matter_rules() {
    assert!(matches!(front_matter(&read("command-plain.md")), Ok(None)));
    assert!(matches!(
        front_matter("Text\n---\nname: x\n---\n"),
        Ok(None)
    ));
    assert!(matches!(front_matter("\n---\nname: x\n---\n"), Ok(None)));
    assert!(matches!(front_matter(""), Ok(None)));

    let (found, body) = fields("---\n---\nBody.\n");
    assert!(found.is_empty());
    assert_eq!(body, 8);

    let text = "---\nname: sample\ndescription:   Says  sample: twice  \n---\nBody.\n";
    let (found, body) = fields(text);
    assert_eq!(
        found,
        pairs(&[("name", "sample"), ("description", "Says  sample: twice")])
    );
    assert_eq!(&text[body..], "Body.\n");

    let text = "---\nallowed-tools:\n  - Read\n  - Bash(echo sample)\nname: sample\n---\n";
    let (found, body) = fields(text);
    assert_eq!(body, text.len());
    let listed: Vec<&str> = found
        .iter()
        .filter(|(k, _)| k == "allowed-tools")
        .map(|(_, v)| v.as_str())
        .collect();
    let joined = listed.join("\n");
    assert!(
        joined.contains("Read") && joined.contains("Bash(echo sample)"),
        "{found:?}"
    );
    assert!(!joined.contains("- "), "{found:?}");
    assert_eq!(field(&found, "name"), Some("sample"));
    assert!(found.iter().all(|(k, _)| !k.starts_with('-')), "{found:?}");

    let text = "---\nname: \"sample-quoted\"\ndescription: 'single'\ntwice: \"\"inner\"\"\nopen: \"half\n---\n";
    let (found, _) = fields(text);
    assert_eq!(field(&found, "name"), Some("sample-quoted"));
    assert_eq!(field(&found, "description"), Some("single"));
    assert_eq!(field(&found, "twice"), Some("\"inner\""));
    assert_eq!(field(&found, "open"), Some("\"half"));

    let text = read("crlf.md");
    let (found, body) = fields(&text);
    assert_eq!(
        found,
        pairs(&[("name", "sample-crlf"), ("description", "CRLF line ends")])
    );
    assert_eq!(&text[body..], "Body.\r\n");

    let text = read("bom.md");
    assert!(text.starts_with('\u{feff}'));
    let (found, body) = fields(&text);
    assert_eq!(
        found,
        pairs(&[("name", "sample-bom"), ("description", "Starts with a BOM")])
    );
    assert_eq!(&text[body..], "Body.\n");

    let (found, body) = fields(&read("agent.md"));
    assert_eq!(field(&found, "name"), Some("sample-reviewer"));
    assert_eq!(field(&found, "permissionMode"), Some("plan"));
    assert_eq!(&read("agent.md")[body..], "Body of the sample agent.\n");

    assert!(front_matter(&read("unterminated.md")).is_err());
    assert!(front_matter("---\nname: sample\n").is_err());
    assert!(front_matter("---\nname: sample\nnot a field line\n---\nBody.\n").is_err());
}

#[test]
fn agents_need_name_and_description() {
    let agent = |head: &str| format!("---\n{head}---\nBody.\n");
    let good = agent("name: sample-agent\ndescription: Sample\n");
    assert_eq!(
        check_markdown(ItemKind::Agent, "sample-agent", &good)
            .0
            .len(),
        0
    );
    assert!(
        check_markdown(ItemKind::Agent, "sample-agent", &good)
            .1
            .is_empty()
    );

    let problem_about = |text: &str, word: &str| {
        let (problems, _) = check_markdown(ItemKind::Agent, "sample-agent", text);
        assert!(
            problems
                .iter()
                .any(|p| p.path.contains(word) || p.message.contains(word)),
            "{word}: {text:?}"
        );
    };
    problem_about(&read("agent-no-name.md"), "name");
    problem_about(&read("agent-no-description.md"), "description");
    problem_about(&agent("name:\ndescription: Sample\n"), "name");
    problem_about(
        &agent("name: sample-agent\ndescription: \"\"\n"),
        "description",
    );
    problem_about(
        &agent("name: sample-agent\ndescription:   \n"),
        "description",
    );
    assert!(
        !check_markdown(ItemKind::Agent, "sample-agent", "Body only.\n")
            .0
            .is_empty()
    );

    let other = agent("name: other-agent\ndescription: Sample\n");
    let (problems, warnings) = check_markdown(ItemKind::Agent, "sample-agent", &other);
    assert!(problems.is_empty());
    assert!(!warnings.is_empty());
    let (_, warnings) = check_markdown(ItemKind::Agent, "sample-reviewer", &read("agent.md"));
    assert!(
        warnings.iter().all(|w| !w.contains("sample-reviewer")),
        "{warnings:?}"
    );

    let open = read("unterminated.md");
    for kind in [
        ItemKind::Agent,
        ItemKind::Command,
        ItemKind::Skill,
        ItemKind::OutputStyle,
    ] {
        assert!(!check_markdown(kind, "sample-open", &open).0.is_empty());
    }
    let bad = "---\ndescription: Sample\nnot a field line\n---\nBody.\n";
    let (problems, warnings) = check_markdown(ItemKind::Command, "sample", bad);
    assert!(problems.is_empty());
    assert!(!warnings.is_empty());
    let (problems, _) = check_markdown(ItemKind::Command, "sample", &read("command-plain.md"));
    assert!(problems.is_empty());
    let (problems, _) = check_markdown(ItemKind::Command, "command", &read("command.md"));
    assert!(problems.is_empty());
}

fn block_of(bytes: usize) -> String {
    let shell = "---\npad: \n---\n";
    format!("---\npad: {}\n---\n", "a".repeat(bytes - shell.len()))
}

fn block_with(count: usize) -> String {
    let lines: String = (0..count).map(|i| format!("field{i}: value\n")).collect();
    format!("---\n{lines}---\nBody.\n")
}

#[test]
fn front_matter_caps() {
    let max = n(MAX_FRONT_MATTER_BYTES);
    let at = block_of(max);
    assert_eq!(at.len(), max);
    let (found, body) = fields(&at);
    assert_eq!(found.len(), 1);
    assert_eq!(body, max);
    let with_body = format!("{at}{}", "Body.\n".repeat(20_000));
    assert_eq!(fields(&with_body).1, max);
    let past = format!("{}Body.\n", block_of(max + 1));
    assert!(front_matter(&past).is_err());

    let max = n(MAX_FRONT_MATTER_FIELDS);
    let (found, _) = fields(&block_with(max));
    assert_eq!(found.len(), max);
    assert!(front_matter(&block_with(max + 1)).is_err());
}
