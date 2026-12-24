use std::fmt::Debug;
use std::path::Path;

use peroun_cli::mcp::{
    MASK, McpList, McpScope, McpServer, McpServerDetails, McpStatus, Transport, holds_secret,
    parse_mcp_get, parse_mcp_list, redact_args, redact_detail, redact_url, status_from_text,
};
use serde::Serialize;

const FIXTURE_SECRETS: &[&str] = &[
    "fake-token-1234",
    "fake-plain-5678",
    "fake-header-9012",
    "fake-pass",
    "[REDACTED]",
    "/home/demo/logs/stdio.log",
    "fake-part-2",
    "fake-part-3",
    "mcp-0123456789abcdef01234567",
];

const REDACTION_SECRETS: &[&str] = &[
    "fake-token-1234",
    "fake-pass",
    "fake-plain-5678",
    "fake-header-9012",
    "ghp_fakeFAKEfake0000",
    "sk-fake0000",
    "abcdefghijklmnop0123456789ABCDEFGH",
    "fake-part-2",
    "fake-part-3",
];

const GET_FIXTURES: &[&str] = &[
    "mcp-get-args-quotes.txt",
    "mcp-get-args-spaces.txt",
    "mcp-get-helper.txt",
    "mcp-get-http.txt",
    "mcp-get-plugin.txt",
    "mcp-get-project.txt",
    "mcp-get-stdio.txt",
    "mcp-get-wrapper.txt",
];

const LIST_FIXTURES: &[&str] = &[
    "mcp-list.txt",
    "mcp-list-redaction.txt",
    "mcp-list-empty.txt",
];

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/cli")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn strs(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_string()).collect()
}

fn assert_no_secrets<T: Debug + Serialize>(value: &T, secrets: &[&str]) {
    let debug = format!("{value:?}");
    let json = serde_json::to_string(value).unwrap();
    for secret in secrets {
        assert!(!debug.contains(secret), "{secret} in Debug: {debug}");
        assert!(!json.contains(secret), "{secret} in JSON: {json}");
    }
}

fn server<'a>(list: &'a McpList, name: &str) -> &'a McpServer {
    list.servers
        .iter()
        .find(|s| s.name == name)
        .unwrap_or_else(|| panic!("no server {name} in {list:?}"))
}

fn one_line(line: &str) -> McpServer {
    let list = parse_mcp_list(&format!("{line}\n"));
    assert_eq!(list.servers.len(), 1, "{list:?}");
    list.servers.into_iter().next().unwrap()
}

fn get_with(body: &str) -> String {
    format!(
        "demo-inline:\n  Scope: User config (available in all your projects)\n  Status: ✔ Connected\n  Type: stdio\n{body}\nTo remove this server, run: claude mcp remove demo-inline -s user\n"
    )
}

fn get_args(args_line: &str) -> Vec<String> {
    let text = get_with(&format!("  Command: node\n  Args: {args_line}\n"));
    parse_mcp_get(&text).unwrap().args
}

fn redact_one(arg: &str) -> String {
    let out = redact_args(&[arg.to_string()]);
    assert_eq!(out.len(), 1, "{out:?}");
    out.into_iter().next().unwrap()
}

type ListRow<'a> = (
    &'a str,
    Transport,
    &'a str,
    McpStatus,
    Option<McpScope>,
    bool,
    &'a str,
);

#[test]
fn list_fixture_parses() {
    let list = parse_mcp_list(&fixture("mcp-list.txt"));
    assert_eq!(list.skipped, 1);
    let connection_closed = "Failed to connect — CONNECTION_CLOSED: Connection closed";
    let http_detail = "Failed to connect — Server rejected the configured Authorization header (HTTP 401). Check that the token is valid for this MCP endpoint — OAuth fallback is disabled when headers.Authorization is set. Error detail: {\"error\":\"unauthorized\"}";
    assert_eq!(http_detail.len(), 242);
    let helper_detail = "Failed to connect — Server rejected the Authorization header minted by the configured headers[redacted] (HTTP 401). Check that the [redacted] command returns a valid credential for this MCP endpoint — OAuth fallback is disabled when the [redacted] supplies Authorization. Error detail: Error POST…";
    let expected: &[ListRow<'_>] = &[
        (
            "plugin:demo-tools:demo-echo",
            Transport::Stdio,
            "/usr/bin/true --demo",
            McpStatus::Failed,
            Some(McpScope::Plugin),
            true,
            connection_closed,
        ),
        (
            "demo-stdio",
            Transport::Stdio,
            "node /home/demo/servers/stdio-server.mjs --api-key •••",
            McpStatus::Connected,
            None,
            false,
            "Connected",
        ),
        (
            "demo-fail",
            Transport::Stdio,
            "/usr/bin/false",
            McpStatus::Failed,
            None,
            false,
            connection_closed,
        ),
        (
            "demo-http",
            Transport::Http,
            "http://•••@127.0.0.1:47001/mcp?token=•••&x=•••",
            McpStatus::Failed,
            None,
            false,
            http_detail,
        ),
        (
            "demo-down",
            Transport::Sse,
            "http://127.0.0.1:9/sse",
            McpStatus::Failed,
            None,
            false,
            "Failed to connect — SSE error: ECONNREFUSED: Unable to connect. Is the computer able to access the url?",
        ),
        (
            "demo-helper",
            Transport::Http,
            "http://127.0.0.1:47001/helper",
            McpStatus::Failed,
            None,
            false,
            helper_detail,
        ),
        (
            "demo-oauth",
            Transport::Http,
            "http://127.0.0.1:47001/oauth",
            McpStatus::NeedsAuth,
            None,
            false,
            "Needs authentication",
        ),
        (
            "demo-project",
            Transport::Stdio,
            "node /home/demo/servers/stdio-server.mjs",
            McpStatus::NeedsApproval,
            None,
            false,
            "Pending approval (run `claude` here and approve when asked)",
        ),
        (
            "demo-later",
            Transport::Stdio,
            "/usr/bin/true",
            McpStatus::NotChecked,
            None,
            false,
            "Not checked (folder not trusted; run `claude` here)",
        ),
        (
            "demo-off",
            Transport::Stdio,
            "node /home/demo/servers/stdio-server.mjs",
            McpStatus::Disabled,
            None,
            false,
            "Disabled for this project (re-enable via /mcp)",
        ),
        (
            "demo-wrapper",
            Transport::Stdio,
            "node /home/demo/servers/stdio-server.mjs",
            McpStatus::Connected,
            None,
            false,
            "Connected",
        ),
    ];
    assert_eq!(list.servers.len(), expected.len(), "{list:?}");
    for (row, (got, want)) in list.servers.iter().zip(expected).enumerate() {
        let (name, transport, target, status, scope, read_only, detail) = want;
        let row = row + 1;
        assert_eq!(got.name, *name, "row {row}");
        assert_eq!(got.transport, *transport, "row {row}");
        assert_eq!(got.target, *target, "row {row}");
        assert_eq!(got.status, *status, "row {row}");
        assert_eq!(got.scope, *scope, "row {row}");
        assert_eq!(got.read_only, *read_only, "row {row}");
        assert_eq!(got.in_keychain, row == 11, "row {row}");
        assert_eq!(got.detail.as_deref(), Some(*detail), "row {row}");
        assert!(got.detail.as_ref().unwrap().len() <= 300 + '…'.len_utf8());
    }
    assert_no_secrets(&list, FIXTURE_SECRETS);
    assert!(!format!("{list:?}").contains("local-copy"));

    let json = serde_json::to_value(&list.servers[6]).unwrap();
    assert_eq!(json["name"], "demo-oauth");
    assert_eq!(json["transport"], "http");
    assert_eq!(json["status"], "needsAuth");
    assert_eq!(json["readOnly"], false);
    assert_eq!(json["inKeychain"], false);
    assert!(json["scope"].is_null());
    let json = serde_json::to_value(&list.servers[0]).unwrap();
    assert_eq!(json["scope"], "plugin");
    assert_eq!(json["readOnly"], true);
    assert_eq!(
        serde_json::to_value(&list).unwrap()["skipped"],
        serde_json::json!(1)
    );
    assert_eq!(
        serde_json::to_value(McpStatus::NeedsApproval).unwrap(),
        "needsApproval"
    );
    assert_eq!(
        serde_json::to_value(McpStatus::NotChecked).unwrap(),
        "notChecked"
    );

    let empty = parse_mcp_list(&fixture("mcp-list-empty.txt"));
    assert!(empty.servers.is_empty());
    assert_eq!(empty.skipped, 1);
}

#[test]
fn wrapper_hidden_in_list() {
    let list = parse_mcp_list(&fixture("mcp-list.txt"));
    let row = &list.servers[10];
    assert_eq!(row.name, "demo-wrapper");
    assert_eq!(row.target, "node /home/demo/servers/stdio-server.mjs");
    assert!(row.in_keychain);
    let keychain_rows: Vec<&str> = list
        .servers
        .iter()
        .filter(|s| s.in_keychain)
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(keychain_rows, ["demo-wrapper"]);
    for s in &list.servers {
        assert!(!s.target.contains("peroun-mcp-env"), "{s:?}");
        assert!(!s.target.contains("mcp-0123456789abcdef01234567"), "{s:?}");
    }
    assert_no_secrets(&list, &["peroun-mcp-env", "mcp-0123456789abcdef01234567"]);
}

#[test]
fn status_words_mapped() {
    let cases: &[(&str, McpStatus)] = &[
        ("Failed to connect", McpStatus::Failed),
        ("SSE error: ECONNREFUSED", McpStatus::Failed),
        ("Needs authentication", McpStatus::NeedsAuth),
        ("! Needs authentication", McpStatus::NeedsAuth),
        ("Sign in required", McpStatus::NeedsAuth),
        ("Log in to continue", McpStatus::NeedsAuth),
        ("login required", McpStatus::NeedsAuth),
        (
            "⏸ Pending approval (run `claude` here and approve when asked)",
            McpStatus::NeedsApproval,
        ),
        ("Waiting for approval", McpStatus::NeedsApproval),
        ("Approve this server first", McpStatus::NeedsApproval),
        ("Not checked (untrusted folder)", McpStatus::NotChecked),
        (
            "- Not checked (folder not trusted; run `claude` here)",
            McpStatus::NotChecked,
        ),
        ("Untrusted", McpStatus::NotChecked),
        ("Folder not trusted", McpStatus::NotChecked),
        ("Skipped", McpStatus::NotChecked),
        (
            "⊘ Disabled for this project (re-enable via /mcp)",
            McpStatus::Disabled,
        ),
        ("Turned off", McpStatus::Disabled),
        ("Pending", McpStatus::Pending),
        ("Connecting…", McpStatus::Pending),
        ("Starting", McpStatus::Pending),
        ("Connected", McpStatus::Connected),
        ("✔ CONNECTED", McpStatus::Connected),
        ("✓ Connected", McpStatus::Connected),
        ("✓", McpStatus::Connected),
        ("  \u{1b}[32m✔ Connected\u{1b}[0m  ", McpStatus::Connected),
        ("???", McpStatus::Unknown),
        ("", McpStatus::Unknown),
    ];
    for (text, want) in cases {
        assert_eq!(status_from_text(text), *want, "{text:?}");
    }
}

#[test]
fn failed_wins_over_connected() {
    assert_eq!(status_from_text("✗ Failed to connect"), McpStatus::Failed);
    assert_eq!(
        status_from_text("Connected, then failed"),
        McpStatus::Failed
    );
    assert_eq!(
        status_from_text("Failed: Authorization rejected, sign in again"),
        McpStatus::Failed
    );
    assert_eq!(
        status_from_text("Error while connecting"),
        McpStatus::Failed
    );
}

#[test]
fn transport_from_suffix() {
    let http = one_line("a: https://x.invalid/mcp (HTTP) - ✔ Connected");
    assert_eq!(http.transport, Transport::Http);
    assert_eq!(http.target, "https://x.invalid/mcp");
    let sse = one_line("b: https://x.invalid/sse (SSE) - ✔ Connected");
    assert_eq!(sse.transport, Transport::Sse);
    assert_eq!(sse.target, "https://x.invalid/sse");
    let stdio = one_line("c: node server.js - ✔ Connected");
    assert_eq!(stdio.transport, Transport::Stdio);
    assert_eq!(stdio.target, "node server.js");
    let tagged = one_line("d: node server.js (stdio) - ✔ Connected");
    assert_eq!(tagged.transport, Transport::Stdio);
    assert_eq!(tagged.target, "node server.js");
    let bare = one_line("e: https://x.invalid - ✔ Connected");
    assert_eq!(bare.transport, Transport::Http);
    assert_eq!(bare.target, "https://x.invalid");
    for s in [&http, &sse, &stdio, &tagged, &bare] {
        assert_eq!(s.status, McpStatus::Connected);
        assert_eq!(s.detail.as_deref(), Some("Connected"));
        assert!(!s.in_keychain);
        assert!(!s.read_only);
        assert_eq!(s.scope, None);
    }
}

#[test]
fn list_ignores_banner_and_blank_lines() {
    let text = "Checking MCP server health…\n\n\ndemo: node server.js - ✔ Connected\n\n";
    let list = parse_mcp_list(text);
    assert_eq!(list.servers.len(), 1);
    assert_eq!(list.servers[0].name, "demo");
    assert_eq!(list.skipped, 1);

    let text = "Checking MCP server health…\n\n-bad: node x.js - ✔ Connected\nbad name: node y.js - ✔ Connected\nok: node z.js - ✔ Connected\n";
    let list = parse_mcp_list(text);
    assert_eq!(list.servers.len(), 1, "{list:?}");
    assert_eq!(list.servers[0].name, "ok");
    assert_eq!(list.skipped, 3);

    let list = parse_mcp_list("");
    assert!(list.servers.is_empty());
    assert_eq!(list.skipped, 0);
}

#[test]
fn list_redaction_fixture() {
    let list = parse_mcp_list(&fixture("mcp-list-redaction.txt"));
    assert_eq!(list.skipped, 1);
    let names: Vec<&str> = list.servers.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "demo-flags",
            "demo-shapes",
            "demo-url",
            "demo-echoed",
            "demo-db",
            "demo-header",
            "demo-eq",
            "demo-unbal",
            "demo-paren",
        ]
    );

    let flags = server(&list, "demo-flags");
    let prefix = "node /home/demo/srv.mjs --api-key ••• --password=••• ";
    assert!(flags.target.starts_with(prefix), "{}", flags.target);
    assert!(
        matches!(&flags.target[prefix.len()..], "API_KEY=•••" | "•••"),
        "{}",
        flags.target
    );

    let expected: &[(&str, Transport, &str, McpStatus)] = &[
        (
            "demo-shapes",
            Transport::Stdio,
            "/home/demo/bin/srv ••• ••• •••",
            McpStatus::Connected,
        ),
        (
            "demo-url",
            Transport::Http,
            "https://•••@remote.example.invalid:8443/mcp?key=•••&mode=•••",
            McpStatus::Failed,
        ),
        (
            "demo-echoed",
            Transport::Stdio,
            "/usr/bin/true",
            McpStatus::Failed,
        ),
        (
            "demo-db",
            Transport::Stdio,
            "node /home/demo/db.mjs postgresql://•••@localhost/db redis://•••@cache.example.invalid:6379",
            McpStatus::Connected,
        ),
        (
            "demo-header",
            Transport::Stdio,
            "npx -y remote-proxy --header ••• ••• ••• •••",
            McpStatus::Connected,
        ),
        (
            "demo-eq",
            Transport::Stdio,
            "node /home/demo/srv.mjs --token=••• ••• --verbose",
            McpStatus::Connected,
        ),
        (
            "demo-unbal",
            Transport::Stdio,
            "node /home/demo/srv.mjs --name •••",
            McpStatus::Connected,
        ),
        (
            "demo-paren",
            Transport::Stdio,
            "/usr/bin/true",
            McpStatus::Failed,
        ),
    ];
    assert_eq!(flags.transport, Transport::Stdio);
    assert_eq!(flags.status, McpStatus::Connected);
    for (name, transport, target, status) in expected {
        let s = server(&list, name);
        assert_eq!(s.transport, *transport, "{name}");
        assert_eq!(s.target, *target, "{name}");
        assert_eq!(s.status, *status, "{name}");
        assert!(!s.in_keychain, "{name}");
    }

    assert_eq!(
        server(&list, "demo-url").detail.as_deref(),
        Some(
            "Failed to connect — Could not reach https://•••@remote.example.invalid:8443/mcp?key=••• (ECONNREFUSED)"
        )
    );
    assert_eq!(
        server(&list, "demo-echoed").detail.as_deref(),
        Some("Failed to connect — Server said: Bearer ••• is not valid")
    );
    assert_eq!(
        server(&list, "demo-paren").detail.as_deref(),
        Some(
            "Failed to connect — (https://•••@remote.example.invalid/mcp?key=•••) \"https://•••@other.example.invalid/?t=•••\","
        )
    );

    assert_no_secrets(&list, REDACTION_SECRETS);
    assert_no_secrets(&list, &["#", "--token fake", "local ("]);
}

#[test]
fn redact_detail_masks_free_text() {
    let out =
        redact_detail("Failed https://u:p@h.invalid/?k=fake-token-1234 Bearer fake-token-1234");
    assert!(!out.contains("fake-token-1234"), "{out}");
    assert!(!out.contains("fake-token"), "{out}");
    assert!(!out.contains("u:p@"), "{out}");
    assert_eq!(out, "Failed https://•••@h.invalid/?k=••• Bearer •••");

    let out = redact_detail(
        "Error:\u{1b}[31m see\n\tpostgresql://admin:fake-pass-long@db.invalid/x  now",
    );
    assert_eq!(out, "Error: see postgresql://•••@db.invalid/x now");
    assert!(!out.contains("fake"), "{out}");

    let long = format!(
        "{} https://u:fake-pass-long@h.invalid/",
        "word ".repeat(300)
    );
    let out = redact_detail(&long);
    assert!(out.len() > 300, "redact_detail does not bound its result");
    assert!(!out.contains("fake"));
    assert!(out.ends_with("https://•••@h.invalid/"), "{out}");
}

#[test]
fn detail_bracketed_urls_redacted() {
    assert_eq!(
        redact_detail("(https://u:p@h.invalid/?t=x)"),
        "(https://•••@h.invalid/?t=•••)"
    );
    assert_eq!(
        redact_detail("\"https://u:p@h.invalid/?k=v\","),
        "\"https://•••@h.invalid/?k=•••\","
    );
    assert_eq!(
        redact_detail("see <https://u:p@h.invalid/a?k=v>."),
        "see <https://•••@h.invalid/a?k=•••>."
    );
    let s = one_line("demo: /usr/bin/true - ✘ Failed to connect — (https://u:p@h.invalid/?t=x)");
    assert_eq!(
        s.detail.as_deref(),
        Some("Failed to connect — (https://•••@h.invalid/?t=•••)")
    );
}

#[test]
fn detail_words_redacted() {
    let s = one_line("demo: /usr/bin/true - ✘ Failed to connect — https://u:p@h.invalid/?t=abc");
    assert_eq!(s.status, McpStatus::Failed);
    assert_eq!(
        s.detail.as_deref(),
        Some("Failed to connect — https://•••@h.invalid/?t=•••")
    );
    let s = one_line("demo: /usr/bin/true - ✘ Failed — Bearer abc --token xyz");
    assert_eq!(s.status, McpStatus::Failed);
    assert_eq!(s.detail.as_deref(), Some("Failed — Bearer ••• --token •••"));
    assert_no_secrets(&s, &["abc", "xyz"]);
}

#[test]
fn args_value_with_spaces_masked() {
    let details = parse_mcp_get(&fixture("mcp-get-args-spaces.txt")).unwrap();
    assert_eq!(details.name, "demo-spaced");
    assert_eq!(details.scope, McpScope::User);
    assert_eq!(details.transport, Transport::Stdio);
    assert_eq!(details.command.as_deref(), Some("node"));
    assert_eq!(
        details.args,
        strs(&["/home/demo/srv.mjs", "--api-key", "•••", "•••", "--verbose"])
    );
    assert_eq!(details.status, Some(McpStatus::Connected));
    assert_no_secrets(&details, FIXTURE_SECRETS);

    assert_eq!(
        redact_args(&strs(&["--token", "a", "b", "-v", "c"])),
        strs(&["--token", "•••", "•••", "-v", "c"])
    );
}

#[test]
fn unbalanced_quotes_without_flag_masked() {
    let args = get_args("/srv.mjs --name \"fake-plain-5678 more");
    assert_eq!(args, strs(&["/srv.mjs", "--name", "•••"]));
    let args = get_args("/srv.mjs --name 'fake-plain-5678 more");
    assert_eq!(args, strs(&["/srv.mjs", "--name", "•••"]));
    let args = get_args("/srv.mjs --name fake-plain-5678 more");
    assert_eq!(
        args,
        strs(&["/srv.mjs", "--name", "fake-plain-5678", "more"])
    );

    let s = one_line("demo-unbal: node /srv.mjs --name \"fake-plain-5678 more - ✔ Connected");
    assert_eq!(s.target, "node /srv.mjs --name •••");
    assert_no_secrets(&s, &["fake-plain-5678", "more"]);
}

#[test]
fn args_unbalanced_quotes_masked() {
    let details = parse_mcp_get(&fixture("mcp-get-args-quotes.txt")).unwrap();
    assert_eq!(details.name, "demo-quoted");
    assert_eq!(details.scope, McpScope::User);
    assert_eq!(details.transport, Transport::Stdio);
    assert_eq!(details.command.as_deref(), Some("node"));
    assert_eq!(
        details.args,
        strs(&["/home/demo/srv.mjs", "--token", "•••"])
    );
    assert_eq!(details.status, Some(McpStatus::Connected));
    assert_no_secrets(&details, &["fake-token-1234", "fake-part-3", "--verbose"]);

    let s = one_line(
        "demo-quoted: node /home/demo/srv.mjs --token \"fake-token-1234 fake-part-3 --verbose - ✔ Connected",
    );
    assert_eq!(s.target, "node /home/demo/srv.mjs --token •••");
    assert_eq!(s.status, McpStatus::Connected);
    assert_no_secrets(&s, &["fake-token-1234", "fake-part-3", "--verbose"]);
}

#[test]
fn get_stdio_fixture_parses() {
    let details = parse_mcp_get(&fixture("mcp-get-stdio.txt")).unwrap();
    assert_eq!(
        details,
        McpServerDetails {
            name: "demo-stdio".into(),
            scope: McpScope::User,
            transport: Transport::Stdio,
            command: Some("node".into()),
            args: strs(&["/home/demo/servers/stdio-server.mjs", "--api-key", "•••"]),
            url: None,
            env_names: strs(&["FAKE_TOKEN", "FAKE_LOG", "FAKE_PLAIN"]),
            header_names: vec![],
            in_keychain: false,
            status: Some(McpStatus::Connected),
            read_only: false,
        }
    );

    let plugin = parse_mcp_get(&fixture("mcp-get-plugin.txt")).unwrap();
    assert_eq!(
        plugin,
        McpServerDetails {
            name: "plugin:demo-tools:demo-echo".into(),
            scope: McpScope::Plugin,
            transport: Transport::Stdio,
            command: Some("stdio".into()),
            args: vec![],
            url: None,
            env_names: strs(&["CLAUDE_PLUGIN_ROOT", "CLAUDE_PLUGIN_DATA"]),
            header_names: vec![],
            in_keychain: false,
            status: Some(McpStatus::Failed),
            read_only: true,
        }
    );

    let project = parse_mcp_get(&fixture("mcp-get-project.txt")).unwrap();
    assert_eq!(
        project,
        McpServerDetails {
            name: "demo-project".into(),
            scope: McpScope::Project,
            transport: Transport::Stdio,
            command: Some("node".into()),
            args: strs(&["/home/demo/servers/stdio-server.mjs"]),
            url: None,
            env_names: strs(&["FAKE_PROJECT"]),
            header_names: vec![],
            in_keychain: false,
            status: Some(McpStatus::NeedsApproval),
            read_only: false,
        }
    );

    let json = serde_json::to_value(&details).unwrap();
    assert_eq!(
        json["envNames"],
        serde_json::json!(["FAKE_TOKEN", "FAKE_LOG", "FAKE_PLAIN"])
    );
    assert_eq!(json["scope"], "user");
    assert_eq!(json["inKeychain"], false);
    assert_eq!(json["readOnly"], false);

    assert_eq!(parse_mcp_get(""), None);
}

#[test]
fn get_http_fixture_parses() {
    let details = parse_mcp_get(&fixture("mcp-get-http.txt")).unwrap();
    assert_eq!(
        details,
        McpServerDetails {
            name: "demo-http".into(),
            scope: McpScope::User,
            transport: Transport::Http,
            command: None,
            args: vec![],
            url: Some("http://•••@127.0.0.1:47001/mcp?token=•••&x=•••".into()),
            env_names: vec![],
            header_names: strs(&["Authorization", "X-Demo"]),
            in_keychain: false,
            status: Some(McpStatus::Failed),
            read_only: false,
        }
    );
    let json = serde_json::to_value(&details).unwrap();
    assert_eq!(
        json["headerNames"],
        serde_json::json!(["Authorization", "X-Demo"])
    );
    assert_eq!(json["transport"], "http");

    let helper = parse_mcp_get(&fixture("mcp-get-helper.txt")).unwrap();
    assert_eq!(
        helper,
        McpServerDetails {
            name: "demo-helper".into(),
            scope: McpScope::User,
            transport: Transport::Http,
            command: None,
            args: vec![],
            url: Some("http://127.0.0.1:47001/helper".into()),
            env_names: vec![],
            header_names: vec![],
            in_keychain: false,
            status: Some(McpStatus::Failed),
            read_only: false,
        }
    );
}

#[test]
fn values_never_kept() {
    for name in GET_FIXTURES {
        let details =
            parse_mcp_get(&fixture(name)).unwrap_or_else(|| panic!("{name} did not parse"));
        assert_no_secrets(&details, FIXTURE_SECRETS);
        assert_no_secrets(&details, &["#frag", "demo:"]);
    }

    let inline = get_with("  Command: node\n  Environment:\n    API_KEY=fake-token-1234\n");
    let details = parse_mcp_get(&inline).unwrap();
    assert_eq!(details.env_names, strs(&["API_KEY"]));
    assert_no_secrets(&details, &["fake-token-1234", "fake-token", "1234"]);

    let inline = "demo-inline:\n  Scope: User config (available in all your projects)\n  Status: ✘ Failed to connect\n  Type: sse\n  URL: https://h.invalid/sse\n  Headers:\n    X-Api-Key: fake-header-9012\n    Cookie: session=fake-pass-long; other=fake-plain-5678\n    Authorization: Bearer fake-token-1234\n";
    let details = parse_mcp_get(inline).unwrap();
    assert_eq!(details.transport, Transport::Sse);
    assert_eq!(details.url.as_deref(), Some("https://h.invalid/sse"));
    assert_eq!(
        details.header_names,
        strs(&["X-Api-Key", "Cookie", "Authorization"])
    );
    assert_no_secrets(
        &details,
        &[
            "fake-header-9012",
            "fake-pass",
            "fake-plain-5678",
            "fake-token-1234",
            "Bearer",
            "session=",
        ],
    );
}

#[test]
fn redact_url_hides_userinfo_query_fragment() {
    assert_eq!(MASK, "•••");
    assert_eq!(
        redact_url("https://user:pw@h.invalid:8443/p?token=abc&x#frag"),
        "https://•••@h.invalid:8443/p?token=•••&x"
    );
    assert_eq!(
        redact_url("redis://:fake-pass@h.invalid:6379"),
        "redis://•••@h.invalid:6379"
    );
    assert_eq!(
        redact_url("https://a@b:fake-pass@h.invalid/p"),
        "https://•••@h.invalid/p"
    );
    assert_eq!(
        redact_url("mongodb+srv://u:fake-pass@h.invalid/x?retryWrites=true&w=majority"),
        "mongodb+srv://•••@h.invalid/x?retryWrites=•••&w=•••"
    );
    assert_eq!(redact_url("https://h.invalid/mcp"), "https://h.invalid/mcp");
    assert_eq!(
        redact_url("http://127.0.0.1:9/sse"),
        "http://127.0.0.1:9/sse"
    );
    assert_eq!(redact_url("https://h.invalid/#top"), "https://h.invalid/");
    assert_eq!(redact_url("ghp_fakeFAKEfake0000"), "•••");
    assert_eq!(redact_url("server.js"), "server.js");
    for out in [
        redact_url("https://user:pw@h.invalid:8443/p?token=abc&x#frag"),
        redact_url("redis://:fake-pass@h.invalid:6379"),
        redact_url("https://a@b:fake-pass@h.invalid/p"),
    ] {
        assert!(!out.contains("pw"), "{out}");
        assert!(!out.contains("fake"), "{out}");
        assert!(!out.contains("abc"), "{out}");
        assert!(!out.contains("frag"), "{out}");
    }
}

#[test]
fn redact_args_masks_secret_flags() {
    assert_eq!(
        redact_args(&strs(&[
            "--token",
            "abc",
            "--api-key=xyz",
            "--verbose",
            "-p",
            "8080",
            "API_KEY=abc",
        ])),
        strs(&[
            "--token",
            "•••",
            "--api-key=•••",
            "--verbose",
            "-p",
            "8080",
            "API_KEY=•••",
        ])
    );
    assert_eq!(
        redact_args(&strs(&[
            "-Password=fake-pass",
            "--client-secret",
            "fake-pass",
            "-x"
        ])),
        strs(&["-Password=•••", "--client-secret", "•••", "-x"])
    );
    assert_eq!(
        redact_args(&strs(&[
            "--CREDENTIALS",
            "fake-pass",
            "--cookie-jar",
            "fake-plain-5678"
        ])),
        strs(&["--CREDENTIALS", "•••", "--cookie-jar", "•••"])
    );
    assert_eq!(
        redact_args(&strs(&["LOG_LEVEL=debug", "1BAD=plain"])),
        strs(&["LOG_LEVEL=•••", "1BAD=plain"])
    );
    assert_eq!(redact_args(&[]), Vec::<String>::new());
}

#[test]
fn redact_args_masks_token_shapes() {
    for secret in [
        "ghp_abc",
        "gho_abc",
        "github_pat_11ABC",
        "sk-abc",
        "SK-abc",
        "xoxb-1-2",
        "glpat-abc",
        "AKIAFAKE0000",
        "Bearer abc",
        "bearer abc",
        "eyJhbGciOi.e30.sig",
        "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6Q7r8S9t0",
        "abcdefghijklmnop0123456789ABCDEF",
    ] {
        assert_eq!(redact_one(secret), "•••", "{secret}");
    }
    for plain in [
        "/usr/local/bin/server",
        "server.js",
        "-y",
        "abcdefghijklmnopqrstuvwxyzABCDEFGHIJ",
        "0123456789012345678901234567890123",
        "abcdefghijklmnop0123456789ABCDE",
    ] {
        assert_eq!(redact_one(plain), plain, "{plain}");
    }
}

#[test]
fn redact_args_masks_connection_strings() {
    let cases = [
        (
            "postgresql://demo:fake-pass@localhost/db",
            "postgresql://•••@localhost/db",
        ),
        (
            "redis://:fake-pass@h.invalid:6379",
            "redis://•••@h.invalid:6379",
        ),
        (
            "mongodb+srv://u:p@h.invalid/x",
            "mongodb+srv://•••@h.invalid/x",
        ),
        ("wss://u:p@h.invalid/s?k=v", "wss://•••@h.invalid/s?k=•••"),
        ("redis://h.invalid:6379", "redis://h.invalid:6379"),
    ];
    for (input, want) in cases {
        let out = redact_one(input);
        assert_eq!(out, want, "{input}");
        assert!(!out.contains("fake-pass"), "{out}");
        assert!(!out.contains("u:p"), "{out}");
    }
    let out = redact_args(&strs(&[
        "--db",
        "postgresql://demo:fake-pass@localhost/db",
        "--cache",
        "redis://:fake-pass@h.invalid:6379",
    ]));
    assert_eq!(
        out,
        strs(&[
            "--db",
            "postgresql://•••@localhost/db",
            "--cache",
            "redis://•••@h.invalid:6379",
        ])
    );
}

#[test]
fn redact_args_masks_header_values() {
    assert_eq!(
        redact_args(&strs(&[
            "--header",
            "\"Authorization:",
            "Bearer",
            "x\"",
            "-v"
        ])),
        strs(&["--header", "•••", "•••", "•••", "-v"])
    );
    assert_eq!(
        redact_args(&strs(&["-H", "Cookie:", "a=b"])),
        strs(&["-H", "•••", "•••"])
    );
    assert_eq!(
        redact_args(&strs(&["Authorization:", "Bearer", "x"])),
        strs(&["Authorization:", "•••", "•••"])
    );
    assert_eq!(
        redact_args(&strs(&["Bearer", "x"])),
        strs(&["Bearer", "•••"])
    );
    assert_eq!(
        redact_args(&strs(&["basic", "fake-pass", "plain"])),
        strs(&["basic", "•••", "plain"])
    );
    assert_eq!(
        redact_args(&strs(&[
            "'Proxy-Authorization:'",
            "fake-pass",
            "more",
            "-v",
            "x"
        ])),
        strs(&["'Proxy-Authorization:'", "•••", "•••", "-v", "x"])
    );
    assert_eq!(
        redact_args(&strs(&["X-Api-Key:", "fake-header-9012", "-v"])),
        strs(&["X-Api-Key:", "•••", "-v"])
    );
    assert_eq!(
        redact_args(&strs(&["Note:", "plain"])),
        strs(&["Note:", "plain"])
    );
}

#[test]
fn redact_args_flag_with_equals_masks_following() {
    assert_eq!(
        redact_args(&strs(&["--token=a", "b", "--verbose"])),
        strs(&["--token=•••", "•••", "--verbose"])
    );
    assert_eq!(
        redact_args(&strs(&[
            "--token=fake-part-2",
            "fake-part-3",
            "x",
            "-v",
            "y"
        ])),
        strs(&["--token=•••", "•••", "•••", "-v", "y"])
    );
    assert_eq!(
        redact_args(&strs(&["--mode=fast", "b"])),
        strs(&["--mode=fast", "b"])
    );
}

#[test]
fn wrapper_recognised() {
    let details = parse_mcp_get(&fixture("mcp-get-wrapper.txt")).unwrap();
    assert_eq!(
        details,
        McpServerDetails {
            name: "demo-wrapper".into(),
            scope: McpScope::Local,
            transport: Transport::Stdio,
            command: Some("node".into()),
            args: strs(&["/home/demo/servers/stdio-server.mjs", "--token", "•••"]),
            url: None,
            env_names: vec![],
            header_names: vec![],
            in_keychain: true,
            status: Some(McpStatus::Connected),
            read_only: false,
        }
    );
    assert_no_secrets(
        &details,
        &[
            "mcp-0123456789abcdef01234567",
            "0123456789abcdef01234567",
            "peroun-mcp-env",
            "fake-token-1234",
        ],
    );

    let other_case = get_with(
        "  Command: /opt/Peroun/Peroun-MCP-Env.exe\n  Args: run mcp-0123456789abcdef01234567 -- node /srv.mjs --token fake-token-1234\n",
    );
    let details = parse_mcp_get(&other_case).unwrap();
    assert!(details.in_keychain);
    assert_eq!(details.command.as_deref(), Some("node"));
    assert_eq!(details.args, strs(&["/srv.mjs", "--token", "•••"]));
    assert_no_secrets(
        &details,
        &[
            "0123456789abcdef01234567",
            "Peroun-MCP-Env",
            "fake-token-1234",
        ],
    );

    let not_wrapped: &[(&str, &str)] = &[
        (
            "/opt/peroun/peroun-mcp-env",
            "run profile1 -- node /srv.mjs",
        ),
        (
            "/opt/peroun/peroun-mcp-env",
            "run mcp-0123456789abcdef0123456 -- node /srv.mjs",
        ),
        (
            "/opt/peroun/peroun-mcp-env",
            "run mcp-0123456789ABCDEF01234567 -- node /srv.mjs",
        ),
        (
            "/opt/peroun/peroun-mcp-env",
            "run mcp-0123456789abcdef012345678 -- node /srv.mjs",
        ),
        (
            "/opt/peroun/peroun-mcp-env",
            "exec mcp-0123456789abcdef01234567 -- node /srv.mjs",
        ),
        (
            "/opt/peroun/other-helper",
            "run mcp-0123456789abcdef01234567 -- node /srv.mjs",
        ),
    ];
    for (command, args) in not_wrapped {
        let text = get_with(&format!("  Command: {command}\n  Args: {args}\n"));
        let details = parse_mcp_get(&text).unwrap();
        assert!(!details.in_keychain, "{command} {args}");
        assert_eq!(details.command.as_deref(), Some(*command), "{args}");
        let want: Vec<String> = args.split(' ').map(String::from).collect();
        assert_eq!(details.args, want, "{args}");
    }

    let row = one_line(
        "demo-w: /opt/Peroun/PEROUN-MCP-ENV.exe run mcp-0123456789abcdef01234567 -- node /srv.mjs --token fake-token-1234 - ✔ Connected",
    );
    assert!(row.in_keychain);
    assert_eq!(row.target, "node /srv.mjs --token •••");
    assert_no_secrets(&row, &["0123456789abcdef01234567", "fake-token-1234"]);

    let row =
        one_line("demo-w: /opt/peroun/peroun-mcp-env run profile1 -- node /srv.mjs - ✔ Connected");
    assert!(!row.in_keychain);
    assert_eq!(
        row.target,
        "/opt/peroun/peroun-mcp-env run profile1 -- node /srv.mjs"
    );
}

#[test]
fn holds_secret_only_for_masked_secrets() {
    let url_true = [
        "https://u:p@h.invalid/mcp",
        "https://h.invalid/mcp?api_key=x",
    ];
    for url in url_true {
        assert!(holds_secret(Some(url), &[]), "{url}");
    }
    let args_true: &[&[&str]] = &[
        &["--api-key", "x"],
        &["--token=x"],
        &["Bearer", "x"],
        &["ghp_x"],
        &["postgresql://u:p@h.invalid/db"],
        &["https://h.invalid/?api_key=x"],
        &["GITHUB_TOKEN=x"],
        &["-H", "X-Demo: y"],
        &["Authorization:", "x"],
    ];
    for args in args_true {
        assert!(holds_secret(None, &strs(args)), "{args:?}");
    }

    assert!(!holds_secret(Some("https://h.invalid/mcp?page=2#top"), &[]));
    assert!(!holds_secret(Some("https://h.invalid/mcp"), &[]));
    let args_false: &[&[&str]] = &[
        &["--verbose", "-p", "8080"],
        &["redis://h.invalid:6379"],
        &["LOG_LEVEL=debug"],
        &["my-long-server-name-with-digits-2026-ab"],
        &["https://h.invalid/mcp?page=2#top"],
        &[],
    ];
    for args in args_false {
        assert!(!holds_secret(None, &strs(args)), "{args:?}");
    }
    assert!(!holds_secret(None, &[]));
    assert!(holds_secret(
        Some("https://h.invalid/mcp?page=2"),
        &strs(&["--token", "x"])
    ));
    assert!(holds_secret(
        Some("https://u:p@h.invalid/mcp"),
        &strs(&["--verbose"])
    ));

    let long = "my-long-server-name-with-digits-2026-ab";
    assert_eq!(long.len(), 39);
    assert_eq!(redact_one(long), "•••");
}

#[test]
fn crlf_tolerated() {
    fn variants(text: &str) -> [String; 2] {
        let crlf = text.replace('\n', "\r\n");
        let spaced: String = text
            .split('\n')
            .map(|line| format!("{line}  "))
            .collect::<Vec<_>>()
            .join("\r\n");
        [crlf, spaced]
    }
    for name in LIST_FIXTURES {
        let text = fixture(name);
        let plain = parse_mcp_list(&text);
        for variant in variants(&text) {
            assert_eq!(parse_mcp_list(&variant), plain, "{name}");
        }
    }
    for name in GET_FIXTURES {
        let text = fixture(name);
        let plain = parse_mcp_get(&text);
        assert!(plain.is_some(), "{name}");
        for variant in variants(&text) {
            assert_eq!(parse_mcp_get(&variant), plain, "{name}");
        }
    }
}

struct Noise(u64);

impl Noise {
    fn step(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        (self.step() % n as u64) as usize
    }
}

const PIECES: &[&str] = &[
    ": ",
    " - ",
    "✔ ",
    "✘ ",
    "⏸ ",
    "⊘ ",
    "- ",
    "--",
    "-",
    "\n",
    "\r\n",
    "\r",
    "  ",
    "    ",
    "\t",
    "\"",
    "'",
    "@",
    "://",
    "?",
    "=",
    "&",
    "#",
    "(",
    ")",
    "<",
    ">",
    ",",
    "(HTTP)",
    "(SSE)",
    "(stdio)",
    "Scope: ",
    "Status: ",
    "Type: ",
    "Command: ",
    "Args: ",
    "URL: ",
    "Issue: ",
    "Environment:",
    "Headers:",
    "User config",
    "Dynamic config",
    "plugin:",
    "peroun-mcp-env",
    "peroun-mcp-env.exe",
    "run ",
    "mcp-0123456789abcdef01234567",
    " -- ",
    "Bearer",
    "basic",
    "--token",
    "--api-key=",
    "-H",
    "Authorization:",
    "API_KEY=",
    "https",
    "postgresql",
    "mongodb+srv",
    "ghp_",
    "eyJ",
    "é",
    "…",
    "\u{202e}",
    "\u{1b}[",
    "\u{1b}]",
    "MCP config diagnostics",
    "Checking MCP server health…",
    "No MCP servers configured.",
    "To remove this server, run: ",
    "A1b2C3d4E5f6G7h8I9j0K1l2M3n4O5p6",
];

fn exercise(text: &str) {
    let _ = parse_mcp_list(text);
    let _ = parse_mcp_get(text);
    let _ = status_from_text(text);
    let _ = redact_detail(text);
    let _ = redact_url(text);
    let args: Vec<String> = text.split_whitespace().map(String::from).collect();
    assert_eq!(redact_args(&args).len(), args.len());
    let parts: Vec<String> = text.split(' ').map(String::from).collect();
    assert_eq!(redact_args(&parts).len(), parts.len());
    let _ = holds_secret(Some(text), &args);
    let _ = holds_secret(None, &parts);
}

#[test]
fn never_panics_on_noise() {
    let fixtures: Vec<Vec<u8>> = LIST_FIXTURES
        .iter()
        .chain(GET_FIXTURES)
        .map(|name| fixture(name).into_bytes())
        .collect();
    let mut noise = Noise(0x9e37_79b9_7f4a_7c15);
    for i in 0..1000 {
        let mut bytes = Vec::new();
        if i % 4 == 0 {
            let source = &fixtures[noise.below(fixtures.len())];
            let start = noise.below(source.len() + 1);
            let end = start + noise.below(source.len() - start + 1);
            bytes.extend_from_slice(&source[start..end]);
            for _ in 0..noise.below(8) {
                let at = noise.below(bytes.len() + 1);
                bytes.insert(at, noise.step() as u8);
            }
        } else {
            for _ in 0..noise.below(96) {
                if noise.below(3) == 0 {
                    bytes.push(noise.step() as u8);
                } else {
                    bytes.extend_from_slice(PIECES[noise.below(PIECES.len())].as_bytes());
                }
            }
        }
        let text = String::from_utf8_lossy(&bytes);
        exercise(&text);
    }
}
