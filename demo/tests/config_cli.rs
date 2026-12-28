//! The ui-config options on the demo hosts' command line (ledger #5204, Brian's request of
//! 2026-12-27): `--config-list` names the configs that can be chosen here and exits; `--config
//! NAME` (or `--config=NAME`) opens one run in a config without writing anything. The parsing,
//! the list's text and the refusals are `ikigai_ui_demo`'s, shared by the HTML demo and the
//! native one; the built HTML demo runs here as a child process for the list and a selection.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;

use futures::executor::block_on;
use ikigai_core::{
    Capability, EndpointSpace, Exact, Fallback, FnEndpoint, Invocation, Iri, ReprType,
    Representation, Request, Scope, Space, Verb,
};
use ikigai_ui::config::{Policy, Switch};
use ikigai_ui_demo::{command_from_args, Host};

const DEMO: &str = env!("CARGO_BIN_EXE_ikigai-ui-demo");

/// The list's exact text for the seven shipped configs, switching on.
const SHIPPED_LIST: &str = "\
default (default): Default. Today's screens.
compact: Compact. The same tasks with less on each screen.
simplified: Simplified. One task per screen, in plain words, with a step counter.
focus: Focus. Only the current task: no counters or secondary panels.
board: Status board. What is waiting, at a glance, above the pages.
rail: Side rail. Pages down the side, with room for the page.
place: One place at a time. The places first, then the pages of the one you are in.
";

/// The list with switching off: the default alone, and a line that says switching is off.
const OFF_LIST: &str = "\
default (default): Default. Today's screens.
Switching is off (ui.config.switch = \"off\"): this host opens only `default`.
";

const UNKNOWN: &str = "ikigai-ui demo: --config: the ui-config `sepia` is not one this host \
offers; the ones it offers are: default, compact, simplified, focus, board, rail, place\n";

const OFF_REFUSED: &str = "ikigai-ui demo: --config: the ui-config `compact` cannot be chosen: \
switching is off (ui.config.switch = \"off\"), so this host opens only `default`\n";

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn shipped() -> Policy {
    Policy::new("default", Switch::Shipped).unwrap()
}

/// The built HTML demo with `a`, to its exit: (code, stdout, stderr).
fn demo(a: &[&str]) -> (i32, String, String) {
    let out = Command::new(DEMO).args(a).output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

#[test]
fn the_list_names_the_seven_shipped_configs_and_exits_0_without_serving() {
    // An address that is in use would fail a start that listens: the list never listens.
    let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = taken.local_addr().unwrap().to_string();
    let (code, out, err) = demo(&[&addr, "--config-switch", "shipped", "--config-list"]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, SHIPPED_LIST, ""));
    // In process, through the same function both hosts call.
    let host = Host::new(shipped()).unwrap();
    let kernel = ikigai_ui_demo::kernel(ikigai_ui_demo::root_with(Arc::default(), &host));
    let (text, warnings) = block_on(ikigai_ui_demo::list(&host, &kernel)).unwrap();
    assert_eq!(text, SHIPPED_LIST);
    assert!(warnings.is_empty());
}

#[test]
fn the_list_with_switching_off_names_the_default_alone_and_says_so() {
    // Off is the host's default policy, and the flag says it too.
    assert_eq!(
        demo(&["--config-list"]),
        (0, OFF_LIST.into(), String::new())
    );
    let (code, out, _) = demo(&["--config-list", "--config-switch=off"]);
    assert_eq!((code, out.as_str()), (0, OFF_LIST));
}

#[test]
fn the_list_reads_the_host_s_configuration_file() {
    let dir = scratch("list-file");
    let file = dir.join("host.toml");
    std::fs::write(
        &file,
        "[ui.config]\ndefault = \"focus\"\nswitch = \"shipped\"\n",
    )
    .unwrap();
    let (code, out, _) = demo(&["--config-file", file.to_str().unwrap(), "--config-list"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "default: Default. Today's screens.\n\
         compact: Compact. The same tasks with less on each screen.\n\
         simplified: Simplified. One task per screen, in plain words, with a step counter.\n\
         focus (default): Focus. Only the current task: no counters or secondary panels.\n\
         board: Status board. What is waiting, at a glance, above the pages.\n\
         rail: Side rail. Pages down the side, with room for the page.\n\
         place: One place at a time. The places first, then the pages of the one you are in.\n"
    );
}

/// `root` with the directory's file `config/{name}.outline` holding `bytes` ahead of it.
fn with_dir_file(root: Arc<dyn Space>, name: &str, bytes: &'static str) -> Arc<dyn Space> {
    let file = format!("{}config/{name}.outline", ikigai_ui_demo::DIR);
    let dir = EndpointSpace::new().bind(
        Exact::new(Box::leak(file.into_boxed_str())),
        FnEndpoint::new("dir-file", move |_: &Invocation<'_>| {
            Ok(Representation::new(
                ReprType::new("text/plain"),
                bytes.as_bytes().to_vec(),
            ))
        }),
    );
    Arc::new(Fallback::new(vec![Arc::new(dir) as Arc<dyn Space>, root]))
}

const BROKEN: &str = "config name=compact label=\"Compact\"\n  screen name=home\n    marquee\n";

#[test]
fn a_config_whose_directory_file_does_not_load_is_named_on_stderr_and_left_out() {
    let host = Host::new(shipped()).unwrap();
    let root = with_dir_file(
        ikigai_ui_demo::root_with(Arc::default(), &host),
        "compact",
        BROKEN,
    );
    let kernel = ikigai_ui_demo::kernel(root);
    let (text, warnings) = block_on(ikigai_ui_demo::list(&host, &kernel)).unwrap();
    assert_eq!(
        text,
        SHIPPED_LIST.replace(
            "compact: Compact. The same tasks with less on each screen.\n",
            ""
        )
    );
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].starts_with("the ui-config `compact` does not load, so it is not listed: "),
        "{}",
        warnings[0]
    );
    assert!(
        warnings[0].contains("line 3"),
        "the reason names the line: {}",
        warnings[0]
    );
    assert!(warnings[0].contains("marquee"), "{}", warnings[0]);
}

#[test]
fn a_broken_default_is_refused_as_a_start_refuses_it() {
    let host = Host::new(shipped()).unwrap();
    let root = with_dir_file(
        ikigai_ui_demo::root_with(Arc::default(), &host),
        "default",
        "config name=default label=\"Default\"\n  screen name=home\n    marquee\n",
    );
    let kernel = ikigai_ui_demo::kernel(root);
    let listed = block_on(ikigai_ui_demo::list(&host, &kernel)).unwrap_err();
    let started = block_on(host.configs.check(&kernel)).unwrap_err().0;
    assert!(
        listed.starts_with("the default ui-config `default` does not load: "),
        "{listed}"
    );
    assert_eq!(listed, started, "the same refusal");
}

#[test]
fn both_spellings_select_a_config_for_the_run() {
    for spelled in [&["--config", "focus"][..], &["--config=focus"][..]] {
        let mut a = args(&["127.0.0.1:0", "--config-switch", "shipped"]);
        a.extend(args(spelled));
        let command = command_from_args(a).unwrap();
        assert_eq!(command.select.as_deref(), Some("focus"), "{spelled:?}");
        assert_eq!(command.rest, ["127.0.0.1:0"]);
        assert!(!command.list);
        let host = command.host().unwrap();
        assert_eq!(host.configs.selected(), Some("focus"));
        assert_eq!(
            host.configs.policy().default,
            "default",
            "the default is unchanged"
        );
    }
    assert!(command_from_args(args(&["--config"])).is_err());
    assert!(command_from_args(args(&["--config="])).is_err());
    assert!(command_from_args(args(&["--config", "a", "--config=b"])).is_err());
    let list = command_from_args(args(&["--config-list", "--help"])).unwrap();
    assert!(list.list && list.help && list.select.is_none());
}

#[test]
fn an_unknown_name_is_refused_at_start_listing_the_names_that_are() {
    let (code, out, err) = demo(&[
        "127.0.0.1:0",
        "--config-switch",
        "shipped",
        "--config",
        "sepia",
    ]);
    assert_eq!((code, out.as_str(), err.as_str()), (2, "", UNKNOWN));
}

#[test]
fn a_selection_with_switching_off_is_refused_unless_it_is_the_default() {
    let (code, out, err) = demo(&["127.0.0.1:0", "--config=compact"]);
    assert_eq!((code, out.as_str(), err.as_str()), (2, "", OFF_REFUSED));
    let host = Host::new(Policy::default()).unwrap();
    assert!(host.select("default").is_ok(), "the default may be named");
    assert_eq!(
        host.select("compact").unwrap_err().0,
        OFF_REFUSED
            .trim_start_matches("ikigai-ui demo: --config: ")
            .trim_end()
    );
}

/// A run's selection opens the entry page in that config, with no fallback note.
#[test]
fn a_selected_run_opens_in_the_config() {
    let host = Host::new(shipped()).unwrap().select("simplified").unwrap();
    let kernel = ikigai_ui_demo::kernel(ikigai_ui_demo::root_with(Arc::default(), &host));
    let page = || {
        let iri = format!("{}page:home", ikigai_ui_demo::BASE);
        let rep = block_on(kernel.issue_in(
            Request::new(Verb::Source, Iri::parse(&iri).unwrap()),
            &Capability::scoped([ikigai_ui_demo::CONTACT_WRITE]),
            Scope::empty(),
        ))
        .unwrap();
        String::from_utf8(rep.bytes).unwrap()
    };
    let home = page();
    assert!(home.contains("Step 1 of 2"), "simplified: {home}");
    assert!(!home.contains(ikigai_ui::config::FELL_BACK), "{home}");
}

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("uidemo-cli-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// GET or POST `target` on the demo at `addr`, the answer's whole text.
fn call(addr: &str, method: &str, target: &str, body: &str) -> String {
    let mut stream = std::net::TcpStream::connect(addr).unwrap();
    write!(
        stream,
        "{method} {target} HTTP/1.1\r\nHost: {addr}\r\nHX-Request: true\r\n\
         Content-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer
}

/// The built HTML demo, run with a host configuration file and `--config simplified`: its root
/// opens in that config, a person may still choose another on the preferences screen, and the
/// configuration file's bytes are unchanged after the run.
#[test]
fn a_run_with_a_selection_opens_in_it_and_leaves_the_config_file_unchanged() {
    let dir = scratch("select");
    let file = dir.join("host.toml");
    let text = "# the operator's\n[ui.config]\ndefault = \"default\"\nswitch = \"shipped\"\n";
    std::fs::write(&file, text).unwrap();
    let before = std::fs::read(&file).unwrap();
    let mut child = Command::new(DEMO)
        .args([
            "127.0.0.1:0",
            "--config-file",
            file.to_str().unwrap(),
            "--config",
            "simplified",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    let addr = line
        .split("http://")
        .nth(1)
        .and_then(|r| r.split('/').next())
        .unwrap_or_else(|| panic!("the demo's first line: {line}"))
        .to_string();
    let root = call(&addr, "GET", "/", "");
    let saved = call(&addr, "POST", "/preference", "config=focus");
    let after_choice = call(&addr, "GET", "/", "");
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(root.starts_with("HTTP/1.1 200"), "{root}");
    assert!(root.contains("Step 1 of 2"), "opens in simplified: {root}");
    assert!(saved.starts_with("HTTP/1.1 200"), "{saved}");
    assert!(
        !after_choice.contains("Step 1 of 2"),
        "the person's choice wins: {after_choice}"
    );
    assert!(
        after_choice.contains("data-ui-form"),
        "focus's one task: {after_choice}"
    );
    assert_eq!(
        std::fs::read(&file).unwrap(),
        before,
        "the file's bytes are unchanged"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Whether `text` holds a control character other than its newlines (ledger #5204, third
/// round: terminal text carries none raw).
fn controls_but_newlines(text: &str) -> Vec<char> {
    text.chars()
        .filter(|&c| c.is_control() && c != '\n')
        .collect()
}

#[test]
fn a_config_name_holding_an_escape_is_refused_with_it_escaped() {
    let (code, out, err) = demo(&[
        "127.0.0.1:0",
        "--config-switch",
        "shipped",
        "--config",
        "sep\u{1b}[2Jia",
    ]);
    assert_eq!(code, 2);
    assert_eq!(out, "");
    assert_eq!(controls_but_newlines(&err), Vec::<char>::new(), "{err:?}");
    assert_eq!(
        err,
        "ikigai-ui demo: --config: the ui-config `sep\\u{1b}[2Jia` is not one this host offers; \
         the ones it offers are: default, compact, simplified, focus, board, rail, place\n"
    );
}

#[test]
fn a_configuration_file_whose_default_holds_an_escape_is_refused_with_it_escaped() {
    let dir = scratch("escape");
    let file = dir.join("host.toml");
    // TOML's `\u001b` is the escape character itself in the value read.
    std::fs::write(&file, "[ui.config]\ndefault = \"sep\\u001b[2Jia\"\n").unwrap();
    let path = file.to_str().unwrap();
    for list in [false, true] {
        let mut a = vec!["--config-file", path];
        if list {
            a.push("--config-list");
        }
        let (code, out, err) = demo(&a);
        assert_eq!((code, out.as_str()), (2, ""), "{err}");
        assert_eq!(controls_but_newlines(&err), Vec::<char>::new(), "{err:?}");
        assert_eq!(
            err,
            format!(
                "ikigai-ui demo: {path}: ui.config.default is a config's name, \
                 not `sep\\u{{1b}}[2Jia`\n"
            )
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_reason_for_a_config_that_does_not_load_carries_no_control_character() {
    let host = Host::new(shipped()).unwrap();
    let root = with_dir_file(
        ikigai_ui_demo::root_with(Arc::default(), &host),
        "compact",
        "config name=compact label=\"Compact\"\n  screen name=home\n    mar\u{1b}[2Jquee\n",
    );
    let kernel = ikigai_ui_demo::kernel(root);
    let (_, warnings) = block_on(ikigai_ui_demo::list(&host, &kernel)).unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert_eq!(
        controls_but_newlines(&warnings[0]),
        Vec::<char>::new(),
        "{:?}",
        warnings[0]
    );
    assert!(warnings[0].contains("line 3"), "{}", warnings[0]);
    // The same reason stops a start that selected it.
    let selected = host.select("compact").unwrap();
    let err = block_on(selected.configs.check(&kernel)).unwrap_err().0;
    assert_eq!(controls_but_newlines(&err), Vec::<char>::new(), "{err:?}");
}

#[test]
fn a_selected_config_that_does_not_load_stops_the_start() {
    let host = Host::new(shipped()).unwrap().select("compact").unwrap();
    let root = with_dir_file(
        ikigai_ui_demo::root_with(Arc::default(), &host),
        "compact",
        BROKEN,
    );
    let kernel = ikigai_ui_demo::kernel(root);
    let err = block_on(host.configs.check(&kernel)).unwrap_err().0;
    assert!(
        err.starts_with("the selected ui-config `compact` does not load: "),
        "{err}"
    );
    assert!(err.contains("line 3") && err.contains("marquee"), "{err}");
    // The default alone, unselected, still starts over the same kernel.
    let plain = Host::new(shipped()).unwrap();
    assert!(block_on(plain.configs.check(&kernel)).is_ok());
}

#[test]
fn the_list_with_a_selection_lists_the_same_configs_and_refuses_an_unavailable_one_first() {
    let (code, out, err) = demo(&[
        "--config-switch",
        "shipped",
        "--config",
        "focus",
        "--config-list",
    ]);
    assert_eq!((code, out.as_str(), err.as_str()), (0, SHIPPED_LIST, ""));
    let (code, out, err) = demo(&[
        "--config-switch",
        "shipped",
        "--config=sepia",
        "--config-list",
    ]);
    assert_eq!((code, out.as_str(), err.as_str()), (2, "", UNKNOWN));
}
