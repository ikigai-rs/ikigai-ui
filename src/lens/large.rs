//! Choose a template once, on the same authorized result the view will expand.

use super::{
    graph_data, refuse, result_rows, structured, words, Form, Lens, Prepared, Rows, CONSTRUCT,
    GRAPH, MAX_BOUND, RENDERERS,
};
use ikigai_core::{Error, Representation};
use serde::Deserialize;
use serde_json::Value as Json;
use std::collections::BTreeSet;

/// A lens's optional `large` member. Use `{"rows":50,"renderer":"table"}` or, for
/// a graph, `{"nodes":50,"edges":150,"renderer":"table"}`. Either graph limit
/// may be omitted. Equality keeps the original renderer.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Large {
    /// A different built-in template accepting this query's columns.
    pub renderer: String,
    /// Maximum rows before switching.
    pub rows: Option<usize>,
    /// Maximum distinct graph nodes before switching.
    pub nodes: Option<usize>,
    /// Maximum graph edges before switching.
    pub edges: Option<usize>,
}

impl Large {
    pub(super) fn check(&self, name: &str, primary: &str) -> Result<(), Error> {
        let invalid = |why: &str| {
            refuse(
                "large",
                format!("{name}: renderer {}: {why}", self.renderer),
            )
        };
        if !RENDERERS.iter().any(|(r, _)| *r == self.renderer) {
            return Err(invalid("unknown template"));
        }
        if primary == CONSTRUCT || primary == self.renderer {
            return Err(invalid("the lens needs two different templates"));
        }
        let graph = self.nodes.is_some() || self.edges.is_some();
        if graph == self.rows.is_some() || (graph && !matches!(primary, "graph" | "violations")) {
            return Err(invalid(
                "give rows, or nodes and/or edges for a graph drawing",
            ));
        }
        if self.rows.or(self.nodes).is_some_and(|n| n > MAX_BOUND) {
            return Err(invalid(
                "the row or node limit exceeds the 1000-row answer window",
            ));
        }
        Ok(())
    }

    // A per-row lens reads no row past its bound, so a limit over the bound could never be
    // compared with a real count.
    pub(super) fn check_per_row(&self, name: &str, bound: usize) -> Result<(), Error> {
        match self.rows.or(self.nodes) {
            Some(n) if n > bound => Err(refuse(
                "large",
                format!(
                    "{name}: a per-row lens reads at most its bound of {bound} rows, so its row \
                     or node limit of {n} can never be passed"
                ),
            )),
            _ => Ok(()),
        }
    }
}

// Input columns, excluding values supplied by expansion (e.g. ?day, ?count,
// edge labels) and optional presentation hints. A binding may be absent in
// individual rows. Only the projection matters, even for an empty result.
fn columns(renderer: &str) -> &'static str {
    match renderer {
        "table" => "",
        "graph" => "node label",
        "list" => "group item label",
        "tree" => "item label broader",
        "thread" => "item label replyTo participant participantName time",
        "timeline" => "item label time",
        "board" => "item label status assignee assigneeName related",
        "map" => "item label geo",
        "session" => "time tool outcome duration digest",
        "diff" => "key change before after",
        "violations" => "node label name message shape shapeName path severity",
        "split" => "s subject property o value how",
        "answer" => "claim statement annotation source document quote start end",
        "passage" => "rangeKey source document start end section content mark",
        "entity-card" => "entity section item label annotation source document quote start end",
        "disagreement-list" => {
            "left right leftDocument leftQuote leftRank rightDocument rightQuote rightRank"
        }
        _ => unreachable!("checked against RENDERERS"),
    }
}

// Use the query preparer's lexer. Only top-level variables and AS aliases
// are projected. Inputs to expressions, comments and the WHERE body do not count.
pub(super) fn projection(p: &Prepared) -> BTreeSet<String> {
    match p.form {
        Form::Construct => return ["node".into(), "label".into()].into(),
        Form::Ask => return ["answer".into()].into(),
        Form::Select => {}
    }
    let mut vars = BTreeSet::new();
    let mut depth = 0;
    let mut alias = false;
    for word in words(&p.query)
        .into_iter()
        .skip_while(|w| !w.eq_ignore_ascii_case("select"))
        .skip(1)
    {
        if depth == 0
            && (word == "{"
                || word.eq_ignore_ascii_case("where")
                || word.eq_ignore_ascii_case("from"))
        {
            break;
        }
        match word.as_str() {
            "(" => depth += 1,
            ")" => depth -= 1,
            _ if depth == 0 || alias => {
                if let Some(var) = word.strip_prefix(['?', '$']) {
                    vars.insert(var.into());
                }
            }
            _ => {}
        }
        alias = depth == 1 && word.eq_ignore_ascii_case("as");
    }
    vars
}

impl Lens {
    /// Check the second template at query load, before issuing SPARQL.
    /// Hosts loading both files directly can call this after [`super::prepare`]. A per-row
    /// lens's rows also hold its source lens's columns, which this cannot see, so only its
    /// `:prepared` resource checks the columns.
    pub fn check_large(&self, name: &str, prepared: &Prepared) -> Result<(), Error> {
        if self.per_row.is_some() {
            return match &self.large {
                Some(large) => large.check(name, &self.renderer),
                None => Ok(()),
            };
        }
        self.check_large_over(name, &projection(prepared))
    }

    pub(super) fn check_large_over(
        &self,
        name: &str,
        projected: &BTreeSet<String>,
    ) -> Result<(), Error> {
        let Some(large) = &self.large else {
            return Ok(());
        };
        large.check(name, &self.renderer)?;
        let required = columns(&large.renderer);
        if !required.is_empty() {
            for var in required.split_whitespace() {
                if !projected.contains(var) {
                    return Err(refuse(
                        "large",
                        format!(
                            "{name}: renderer {} needs the query to project ?{var} explicitly",
                            large.renderer
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    pub(super) fn uses_board(&self) -> bool {
        self.renderer == "board" || self.large.as_ref().is_some_and(|l| l.renderer == "board")
    }

    // Read enough for either template and the comparison, plus the usual
    // sentinel. Never use the larger read window as a display bound.
    pub(super) fn answer_bound(&self) -> usize {
        if self.per_row.is_some() {
            // Each row costs a read of its own graph: never more of them than the bound.
            self.bound
        } else if structured(&self.renderer)
            || self.large.as_ref().is_some_and(|l| structured(&l.renderer))
        {
            MAX_BOUND
        } else {
            self.bound.max(
                self.large
                    .as_ref()
                    .and_then(|l| l.rows.or(l.nodes))
                    .unwrap_or(0),
            )
        }
    }

    pub(super) fn answer(&self, r: &Representation) -> Result<Answer<'_>, Error> {
        if r.repr_type.media_type.as_str() == GRAPH {
            let mut graph = crate::scene::answer_graph(&r.bytes)?;
            let nodes = graph.nodes.len();
            let choice = self.choose(nodes, nodes, graph.edges.len(), false);
            if choice.is_none() || matches!(choice.as_ref(), Some(("graph" | "violations", _))) {
                graph.check_scene_bounds()?;
            } else {
                // No picture or edge replacement to expand for a row template.
                graph.edges.clear();
            }
            let (rows, edges) = graph_data(graph, self.bound);
            return Ok(Answer {
                rows,
                edges,
                choice,
            });
        }

        let doc: Json = serde_json::from_slice(&r.bytes)
            .map_err(|e| refuse("result", format!("not SPARQL results JSON: {e}")))?;
        let window = self.answer_bound();
        let mut rows = result_rows(&doc, window)?;
        let nodes = if self.large.as_ref().is_some_and(|l| l.nodes.is_some()) {
            doc["results"]["bindings"]
                .as_array()
                .into_iter()
                .flatten()
                .take(window + 1)
                .filter_map(crate::scene::result_node)
                .collect::<BTreeSet<_>>()
                .len()
        } else {
            0
        };
        let choice = self.choose(rows.rows.len(), nodes, 0, rows.past);
        let renderer = choice.as_ref().map_or(self.renderer.as_str(), |(r, _)| *r);
        if !structured(renderer) {
            rows.past |= rows.rows.len() > self.bound;
            rows.rows.truncate(self.bound);
        }
        Ok(Answer {
            rows,
            edges: Rows::default(),
            choice,
        })
    }

    fn choose(&self, rows: usize, nodes: usize, edges: usize, cut: bool) -> Option<(&str, String)> {
        let large = self.large.as_ref()?;
        let (count, unit) = if large.rows.is_some_and(|limit| rows > limit || cut) {
            (rows, "row")
        } else if large.nodes.is_some_and(|limit| nodes > limit) {
            // On a cut SELECT the sentinel may itself be a distinct node.
            (nodes - usize::from(cut), "node")
        } else if large.edges.is_some_and(|limit| edges > limit) {
            (edges, "edge")
        } else {
            return None;
        };
        let more = if cut { "more than " } else { "" };
        let plural = if count == 1 { "" } else { "s" };
        let selected = large.renderer.as_str();
        let words = format!(
            "This answer has {more}{count} {unit}{plural}, so it is shown as {} instead of {}.",
            description(selected),
            description(&self.renderer)
        );
        Some((selected, words))
    }
}

pub(super) struct Answer<'a> {
    pub rows: Rows,
    pub edges: Rows,
    pub choice: Option<(&'a str, String)>,
}

fn description(renderer: &str) -> String {
    match renderer {
        "graph" => "a drawing".into(),
        "table" | "list" | "tree" | "timeline" | "board" | "map" | "thread" => {
            format!("a {renderer}")
        }
        _ => format!("the “{renderer}” view"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lens::{prepare, EXAMPLES, RESULTS};
    use ikigai_core::ReprType;
    use serde_json::json;

    fn lens(renderer: &str, large: Json) -> Result<Lens, Error> {
        Lens::parse(
            json!({"renderer":renderer, "large":large, "bound":3, "legend":"Example"})
                .to_string()
                .as_bytes(),
            "example",
        )
    }

    #[test]
    fn bad_rules_fail_at_definition_load() {
        for (primary, rule) in [
            ("list", json!({"renderer":"table"})),
            ("graph", json!({"renderer":"table","nodes":2,"rows":3})),
            ("list", json!({"renderer":"table","edges":1})),
            ("list", json!({"renderer":"table","rows":MAX_BOUND+1})),
            ("graph", json!({"renderer":"table","nodes":MAX_BOUND+1})),
            ("list", json!({"renderer":"list","rows":1})),
            ("construct", json!({"renderer":"table","rows":1})),
            ("list", json!({"renderer":"construct","rows":1})),
            ("graph", json!({"renderer":"table","nodes":-1})),
            ("graph", json!({"renderer":"table","node":2})),
        ] {
            let error = lens(primary, rule).unwrap_err();
            assert!(matches!(error, Error::InvalidArgument { .. }));
            assert!(error.to_string().contains("example"));
        }
    }

    #[test]
    fn every_template_has_a_column_contract() {
        for (name, _) in RENDERERS {
            assert_eq!(columns(name).is_empty(), name == "table");
        }
    }

    #[test]
    fn shipped_queries_can_use_their_template_for_large_answers() {
        for (name, definition, query) in EXAMPLES {
            let renderer = Lens::parse(definition.as_bytes(), name).unwrap().renderer;
            if renderer != CONSTRUCT {
                let primary = if renderer == "table" { "list" } else { "table" };
                let rule = lens(primary, json!({"renderer":renderer, "rows": 2})).unwrap();
                rule.check_large(name, &prepare(query).unwrap()).unwrap();
            }
        }
    }

    #[test]
    fn only_explicit_output_columns_prove_compatibility() {
        let rule = lens("table", json!({"renderer":"graph", "rows": 2})).unwrap();
        for query in [
            "SELECT * WHERE { ?node <urn:p> ?label }",
            "SELECT ?node ('?label' AS ?other) WHERE { ?node <urn:p> ?label }",
            "SELECT ?node (STR(?label) AS ?other) WHERE { ?node <urn:p> ?label }",
            "ASK { ?node <urn:p> ?label }",
        ] {
            assert!(
                rule.check_large("example", &prepare(query).unwrap())
                    .is_err(),
                "{query}"
            );
        }
    }

    #[test]
    fn a_structured_window_counts_before_the_table_takes_its_first_rows() {
        for limit in [MAX_BOUND - 1, MAX_BOUND] {
            let lens = lens("tree", json!({"renderer":"table","rows":limit})).unwrap();
            assert_eq!(lens.answer_bound(), MAX_BOUND);
            for count in [MAX_BOUND - 1, MAX_BOUND, MAX_BOUND + 1] {
                let result = Representation::new(
                    ReprType::new(RESULTS),
                    json!({"head":{"vars":["item"]},"results":{"bindings":vec![json!({});count]}})
                        .to_string()
                        .into_bytes(),
                );
                let answer = lens.answer(&result).unwrap();
                if count <= limit {
                    assert!(answer.choice.is_none());
                    assert_eq!(answer.rows.rows.len(), count);
                    assert!(!answer.rows.past);
                } else {
                    let (_, why) = answer.choice.unwrap();
                    assert_eq!(why.contains("more than 1000 rows"), count > MAX_BOUND);
                    assert_eq!(answer.rows.rows.len(), lens.bound);
                    assert!(answer.rows.past);
                }
            }
        }
    }

    #[test]
    fn a_table_can_replace_an_answer_too_large_for_scene_layout() {
        let objects: Vec<_> = (0..=crate::scene::MAX_NODES)
            .map(|i| json!({"@id":format!("urn:{i}")}))
            .collect();
        let result =
            Representation::new(ReprType::new(GRAPH), serde_json::to_vec(&objects).unwrap());
        assert!(crate::scene::read_graph(&result.bytes).is_err());
        let lens = lens("graph", json!({"renderer":"table","nodes":50})).unwrap();
        let answer = lens.answer(&result).unwrap();
        assert_eq!(answer.rows.rows.len(), 3);
        assert!(answer
            .choice
            .unwrap()
            .1
            .contains(&format!("{} nodes", objects.len())));
    }

    #[test]
    fn a_cut_select_graph_reports_a_proven_lower_bound() {
        let lens = lens("graph", json!({"renderer":"table","nodes":3})).unwrap();
        let bindings: Vec<_> = (0..4)
            .map(|i| json!({"node":{"type":"uri","value":format!("urn:{i}")}}))
            .collect();
        let result = Representation::new(
            ReprType::new(RESULTS),
            json!({"results":{"bindings":bindings}})
                .to_string()
                .into_bytes(),
        );
        let answer = lens.answer(&result).unwrap();
        assert!(answer.choice.unwrap().1.contains("more than 3 nodes"));
        assert!(answer.rows.past);
    }
}
