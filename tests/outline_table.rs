//! Short table rows in the outline (ledger #5397): `| cell | cell | key=value…` reads into exactly
//! the model the long form spells, over every table fixture this crate ships; and every refusal
//! a short row can meet, with its sentence and its line.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use futures::executor::block_on;
use ikigai_core::{
    Capability, Description, EndpointSpace, Error, Fallback, FnEndpoint, Invocation, Iri, Kernel,
    ReprType, Representation, Request, Space, UriTemplate, Verb,
};
use ikigai_ui::model::{self, Node, Value};
use ikigai_ui::screen;

/// A host: ikigai-ui, one source per screen from `sources`, then the screens.
fn host(sources: BTreeMap<String, String>) -> Kernel {
    let sources = Arc::new(Mutex::new(sources));
    let endpoint = FnEndpoint::new("test-screen-source", move |inv: &Invocation<'_>| {
        let name = inv.bindings.get("screen").unwrap_or_default();
        let text = sources
            .lock()
            .unwrap()
            .get(name)
            .cloned()
            .ok_or_else(|| Error::NotFound(format!("no screen `{name}`")))?;
        Ok(Representation::new(ReprType::new(screen::OUTLINE), text.into_bytes()).cacheable())
    })
    .with_description(
        Description::new("test-screen-source")
            .verb(Verb::Source)
            .output(screen::OUTLINE),
    );
    let sources = EndpointSpace::new().bind(
        UriTemplate::parse("urn:iki:ui:screen:name:{screen}:source").unwrap(),
        endpoint,
    );
    let spaces: Vec<Arc<dyn Space>> = vec![
        Arc::new(ikigai_ui::space()),
        Arc::new(sources),
        Arc::new(screen::screens()),
    ];
    Kernel::new(Arc::new(Fallback::new(spaces)))
}

/// `source` compiled as the screen `t`.
fn compile(source: &str) -> Result<Node, Error> {
    let kernel = host(BTreeMap::from([("t".to_string(), source.to_string())]));
    let request = Request::new(
        Verb::Source,
        Iri::parse(format!("{}t", screen::SCREEN_PREFIX)).unwrap(),
    );
    let rep = block_on(kernel.issue(request, &Capability::root()))?;
    Ok(model::parse(&rep.bytes).unwrap())
}

fn refusal(source: &str) -> String {
    match compile(source) {
        Err(Error::InvalidArgument { detail, .. }) => detail,
        other => panic!("expected a refusal of\n{source}\ngot {other:?}"),
    }
}

/// A value as a quoted outline value (quoted text is always text).
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn text_of(v: &Value) -> &str {
    match v {
        Value::Text(t) => t,
        other => panic!("a table fixture's property is text, got {other:?}"),
    }
}

fn pairs(node: &Node) -> String {
    node.properties
        .iter()
        .map(|(k, v)| format!(" {k}={}", quoted(text_of(v))))
        .collect()
}

/// `table`, every row in the long form.
fn long_form(table: &Node) -> String {
    let mut out = format!("table{}\n", pairs(table));
    for row in &table.children {
        out.push_str(&format!("  group{}\n", pairs(row)));
        for cell in &row.children {
            out.push_str(&format!("    text{}\n", pairs(cell)));
        }
    }
    out
}

/// `table`, every row short, each cell bare where it can be and quoted where it must be.
fn short_form(table: &Node) -> String {
    let mut out = format!("table{}\n", pairs(table));
    for row in &table.children {
        out.push_str("  |");
        for cell in &row.children {
            let content = text_of(&cell.properties["content"]);
            let bare = !content.is_empty()
                && content.trim() == content
                && !content.contains(['|', '"'])
                && !content
                    .split_once('=')
                    .is_some_and(|(k, _)| !k.contains(' '));
            if bare {
                out.push_str(&format!(" {content} |"));
            } else {
                out.push_str(&format!(" {} |", quoted(content)));
            }
        }
        out.push_str(&pairs(row));
        out.push('\n');
    }
    out
}

/// Whether `table` is one a short row can spell: rows of text cells, no hints or replacements.
fn plain(table: &Node) -> bool {
    table.hint.is_empty()
        && table.replacement.is_none()
        && table.children.iter().all(|row| {
            row.kind == "group"
                && row.hint.is_empty()
                && row.replacement.is_none()
                && row.children.iter().all(|cell| {
                    cell.kind == "text"
                        && cell.hint.is_empty()
                        && cell.replacement.is_none()
                        && cell.children.is_empty()
                })
        })
}

fn tables<'n>(node: &'n Node, out: &mut Vec<&'n Node>) {
    if node.kind == "table" {
        out.push(node);
    }
    for child in node.children.iter().chain(node.replacement.as_deref()) {
        tables(child, out);
    }
}

fn json_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            json_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "json") {
            out.push(path);
        }
    }
}

/// Every table in every JSON model the crate and its demo ship. A renderer's or an element's
/// template (`assets/renderer/`, `assets/element/`) is not a model (it repeats and fills), so it
/// does not parse as one and is not here.
#[test]
fn both_forms_read_to_one_model_over_every_table_fixture() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in ["assets", "demo", "tests"] {
        json_files(&root.join(dir), &mut files);
    }
    files.sort();
    let mut seen = Vec::new();
    for file in &files {
        let Ok(node) = model::parse(&std::fs::read(file).unwrap()) else {
            continue;
        };
        let mut found = Vec::new();
        tables(&node, &mut found);
        for (i, table) in found.into_iter().enumerate() {
            let name = format!(
                "{} table {}",
                file.strip_prefix(root).unwrap().display(),
                i + 1
            );
            assert!(plain(table), "{name} has a cell that is not plain text");
            let long = long_form(table);
            let short = short_form(table);
            let from_long = compile(&long).unwrap_or_else(|e| panic!("{name} long: {e:?}"));
            let from_short = compile(&short).unwrap_or_else(|e| panic!("{name} short: {e:?}"));
            assert_eq!(&from_long, table, "{name}: the long form is the fixture");
            assert_eq!(from_short, from_long, "{name}: the short form\n{short}");
            seen.push(name);
        }
    }
    for fixture in ["assets/example/table.json", "assets/example/scene.json"] {
        assert!(
            seen.iter().any(|s| s.starts_with(fixture)),
            "{fixture} was read: {seen:?}"
        );
    }
}

#[test]
fn a_short_row_and_a_long_row_mix_and_quote_what_they_must() {
    let short = compile(concat!(
        "table caption=Mixed\n",
        "  | Name | Note | label=Headers header=column\n",
        "  group label=Long\n",
        "    text content=Ann\n",
        "    text content=Fine\n",
        "  | \"a | b\" | \"say \\\"hi\\\"\" | label=Quoted\n",
        "  | \"key=value\" | x | label=Pair\n",
        "  |  spaced  out  |\" kept \"| label=Spaced\n",
    ))
    .unwrap();
    let cells: Vec<Vec<&str>> = short
        .children
        .iter()
        .map(|row| {
            row.children
                .iter()
                .map(|c| text_of(&c.properties["content"]))
                .collect()
        })
        .collect();
    assert_eq!(
        cells,
        [
            vec!["Name", "Note"],
            vec!["Ann", "Fine"],
            vec!["a | b", "say \"hi\""],
            vec!["key=value", "x"],
            vec!["spaced  out", " kept "],
        ]
    );
    assert_eq!(
        short.children[0].properties["header"],
        Value::Text("column".into())
    );
}

#[test]
fn a_row_with_too_many_cells_is_refused_at_its_line() {
    let detail = refusal(concat!(
        "table caption=T\n",
        "  | A | B | header=column\n",
        "  | 1 | 2 | 3 |\n",
    ));
    assert_eq!(
        detail,
        "urn:iki:ui:screen:name:t line 3: this row has 3 cells; the table's first row, line 2, has 2"
    );
}

#[test]
fn a_row_with_too_few_cells_is_refused_at_its_line() {
    let detail = refusal(concat!(
        "group label=G\n",
        "  table caption=T\n",
        "    group label=Headers header=column\n",
        "      text content=A\n",
        "      text content=B\n",
        "    | 1 |\n",
    ));
    assert_eq!(
        detail,
        "urn:iki:ui:screen:name:t line 6: this row has 1 cell; the table's first row, line 3, has 2"
    );
}

#[test]
fn a_line_under_a_short_row_is_refused() {
    let detail = refusal(concat!(
        "table caption=T\n",
        "  | A | B |\n",
        "    link label=Home href=/\n",
    ));
    assert_eq!(
        detail,
        format!(
            "urn:iki:ui:screen:name:t line 3: {}",
            screen::NO_LINES_UNDER
        )
    );
    assert_eq!(
        detail,
        "urn:iki:ui:screen:name:t line 3: a short row takes no lines under it; write the row long to give a cell more \
         than text"
    );
}

#[test]
fn a_short_row_outside_a_table_is_refused() {
    let detail = refusal("group label=G\n  | A | B |\n");
    assert_eq!(
        detail,
        "urn:iki:ui:screen:name:t line 2: a short row `| … |` belongs directly under a table"
    );
    assert_eq!(
        refusal("| A | B |\n"),
        "urn:iki:ui:screen:name:t line 1: a short row `| … |` belongs directly under a table"
    );
}

#[test]
fn every_malformed_short_row_is_refused_with_its_sentence() {
    for (row, sentence) in [
        ("| A | B", "a short row ends with `|`"),
        ("| A || B |", "cell 2 is empty; a cell holds text"),
        (
            "| A | say \"hi\" |",
            "cell 2: quote the whole cell to hold a `\"`",
        ),
        ("| \"A |", "cell 1: the quote is not closed"),
        (
            "| \"A\" B |",
            "cell 1: a quoted cell ends at its quote, then `|`",
        ),
        (
            "| \"A\\n\" |",
            "cell 1: only \\\" and \\\\ escape in a quoted cell",
        ),
        ("| A | B | label", "a short row ends with `|`"),
        ("| A | B | label=", "`label` has no value"),
        ("| \"\" | B |", "`content` is not a valid Text"),
        ("| A | B | colour=red", "a group has no property `colour`"),
        ("| A | B | header=diagonal", "header"),
    ] {
        let detail = refusal(&format!("table caption=T\n  {row}\n"));
        assert!(
            detail.starts_with("urn:iki:ui:screen:name:t line 2: ") && detail.contains(sentence),
            "{row}: {detail}"
        );
    }
}
