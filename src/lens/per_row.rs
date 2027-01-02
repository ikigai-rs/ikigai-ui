//! A bounded left join on the rows of another lens (ledger #5648).
use super::*;
use futures_util::future::join_all;

/// The most graph requests one per-row answer may start.
pub const MAX_ROW_GRAPHS: usize = 50;

/// A SELECT lens supplies the rows. Its `graph` column holds the complete IRI of
/// the graph to query for each row. The outer SELECT contributes zero or one
/// match per graph. The combined columns keep the driver's order and RDF terms.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerRow {
    /// The name of an ordinary SELECT lens over the same focus.
    pub lens: String,
    /// A projected variable name without the question mark.
    pub graph: String,
    /// Allowed complete graph-name prefixes, each ending in `:` or `/`.
    #[serde(deserialize_with = "prefixes")]
    pub prefix: Vec<String>,
}

fn prefixes<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(String),
        Many(Vec<String>),
    }
    Ok(match OneOrMany::deserialize(d)? {
        OneOrMany::One(s) => vec![s],
        OneOrMany::Many(v) => v,
    })
}

fn bad(detail: &str) -> Error {
    refuse("per-row", detail)
}

impl PerRow {
    pub(super) fn check(&self, lens: &Lens) -> Result<(), Error> {
        if !lens_name_ok(&self.lens) || !variable_name(&self.graph) {
            return Err(bad("Name a source lens and its graph variable."));
        }
        if self.prefix.is_empty()
            || self
                .prefix
                .iter()
                .any(|p| !(p.ends_with(':') || p.ends_with('/')) || iri(p).is_err())
        {
            return Err(bad("Each graph prefix must be an IRI ending in : or /."));
        }
        if lens.bound > MAX_ROW_GRAPHS {
            return Err(bad(&format!(
                "A per-row lens can read at most {MAX_ROW_GRAPHS} graphs."
            )));
        }
        if !lens.graphs.is_empty() {
            return Err(bad("Use either per-row or a fixed graph list."));
        }
        Ok(())
    }

    pub(super) async fn read(
        &self,
        inv: &Invocation<'_>,
        (name, lens): (&str, &Lens),
        resource: &str,
        chosen: &Selection,
        context: Option<&context::Context>,
        request: Request,
    ) -> Result<Representation, Error> {
        let driver = read_lens(inv, &self.lens).await?;
        for facet in chosen.keys().filter(|k| k.as_str() != "page") {
            if !driver.facets.iter().any(|f| &f.name == facet) {
                return Err(bad(&format!(
                    "{} ({}): source lens {} does not declare facet {}.",
                    echo(&lens.legend),
                    echo(name),
                    echo(&self.lens),
                    echo(facet)
                )));
            }
        }
        if driver.per_row.is_some() {
            return Err(bad(
                "A per-row lens cannot use another per-row lens as its source.",
            ));
        }
        if driver.bound < lens.bound {
            return Err(bad(
                "The source lens needs a bound at least as large as this lens's.",
            ));
        }
        if read_prepared(inv, &self.lens).await?.form != Form::Select {
            return Err(bad("The source lens must use SELECT."));
        }
        let source =
            issue_query(inv, context, result_request(&self.lens, resource, chosen)?).await?;
        let mut answer = Select::parse(&source)?;
        if !answer.head.vars.contains(&self.graph) {
            return Err(bad("The source lens must project the graph variable."));
        }
        // Keep the usual one extra row for overflow detection (including context
        // comparisons). Never ask for that row's graph. Validate the whole batch first.
        answer.results.bindings.truncate(lens.bound + 1);
        let mut detail_vars = projected(&read_prepared(inv, name).await?.query);
        let graphs = answer
            .results
            .bindings
            .iter()
            .take(lens.bound)
            .map(|row| match row.get(&self.graph) {
                None => Ok(None),
                term => graph_iri(term, &lens.legend, None)
                    .map(|g| Some(g.to_owned()))
                    .map_err(|e| {
                        let graph = term
                            .and_then(|t| t["value"].as_str())
                            .unwrap_or("(unknown)");
                        bad(&format!(
                            "{} ({}): row graph `{}`: {}",
                            echo(&lens.legend),
                            echo(name),
                            echo(graph),
                            echo(&e.to_string())
                        ))
                    }),
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let own_result = format!("{NAME}{name}:focus:{resource}");
        let requests = graphs.iter().map(|graph| {
            let allowed = graph.as_ref().is_some_and(|graph| {
                self.prefix.iter().any(|p| graph.starts_with(p))
                    && graph != &own_result
                    && context
                        .and_then(|c| c.corpus.as_ref())
                        .is_none_or(|corpus| corpus.contains(graph))
            });
            let query = request.clone().with_arg(
                "graph",
                ArgRef::Inline(graph.as_deref().unwrap_or("").as_bytes().to_vec()),
            );
            async move {
                if !allowed {
                    return None;
                }
                issue_query(inv, context, query)
                    .await
                    .ok()
                    .and_then(|r| Select::parse(&r).ok().map(|s| (r.expiry, s)))
            }
        });
        let replies = join_all(requests).await;
        for (_, detail) in replies.iter().flatten() {
            for var in &detail.head.vars {
                if !detail_vars.contains(var) {
                    detail_vars.push(var.clone());
                }
            }
        }
        for var in &detail_vars {
            if !answer.head.vars.contains(var) {
                answer.head.vars.push(var.clone());
            }
        }
        let mut expiry = source.expiry;
        let mut unavailable = 0;
        for ((row, graph), reply) in answer.results.bindings.iter_mut().zip(&graphs).zip(replies) {
            let Some((row_expiry, mut detail)) = reply else {
                unavailable += 1;
                for var in &detail_vars {
                    if !row.contains_key(var) {
                        row.insert(
                            var.clone(),
                            json!({"type":"literal","value":"Not available"}),
                        );
                    }
                }
                continue;
            };
            expiry = expiry.most_restrictive(row_expiry);
            if detail.results.bindings.len() > 1 {
                return Err(bad(&format!(
                    "{} ({}): row graph `{}` returned more than one match.",
                    echo(&lens.legend),
                    echo(name),
                    echo(graph.as_deref().unwrap_or(""))
                )));
            }
            if let Some(extra) = detail.results.bindings.pop() {
                for (key, term) in extra {
                    if row.get(&key).is_some_and(|old| old != &term) {
                        return Err(bad(&format!(
                            "{} ({}): row graph `{}` gave different values for the same column.",
                            echo(&lens.legend),
                            echo(name),
                            echo(graph.as_deref().unwrap_or(""))
                        )));
                    }
                    row.insert(key, term);
                }
            }
        }
        if unavailable > 0 {
            expiry = ikigai_core::Expiry::Always;
        }
        answer.unavailable = unavailable;
        Ok(data(
            serde_json::to_vec(&answer).expect("SELECT bindings"),
            RESULTS,
        )
        .with_expiry(expiry))
    }
}

// The SPARQL loader splits graph lists on commas and ASCII whitespace,
// then trims each entry. Check the exact name that will reach the kernel.
fn graph_iri<'a>(
    term: Option<&'a Json>,
    legend: &str,
    context: Option<&context::Context>,
) -> Result<&'a str, Error> {
    let graph = term
        .filter(|term| term["type"] == "uri")
        .and_then(|term| term["value"].as_str())
        .ok_or_else(|| bad("Each source row needs a graph IRI."))?;
    iri(graph)?;
    if graph.trim() != graph {
        return Err(bad(
            "A row's graph IRI cannot begin or end with whitespace.",
        ));
    }
    if let Some(e) = comma_refusal(legend, graph) {
        return Err(e);
    }
    if let Some(corpus) = context.and_then(|c| c.corpus.as_ref()) {
        if !corpus.iter().any(|g| g == graph) {
            return Err(bad("A row's graph is outside the context's corpus."));
        }
    }
    Ok(graph)
}

// Keep typed terms through the join. rows() is a display projection and loses
// the distinction between an IRI and a literal that looks like one.
#[derive(Deserialize, Serialize)]
struct Select {
    #[serde(default, skip_serializing_if = "is_zero")]
    unavailable: usize,
    head: Head,
    results: Results,
}

#[derive(Deserialize, Serialize)]
struct Head {
    vars: Vec<String>,
}

#[derive(Deserialize, Serialize)]
struct Results {
    bindings: Vec<BTreeMap<String, Json>>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// The variables a prepared SELECT projects, in order. `SELECT *` names none: a readable row's
/// own answer does. Read from the words, with no SPARQL parser: spargebra compiles only when its
/// features agree with oxrdf's across a host's whole build, which a library cannot promise.
fn projected(query: &str) -> Vec<String> {
    let words = words(query);
    let mut rest = words
        .iter()
        .skip_while(|w| !w.eq_ignore_ascii_case("SELECT"))
        .skip(1)
        .peekable();
    let (mut vars, mut depth) = (Vec::new(), 0usize);
    while let Some(word) = rest.next() {
        let name = |w: &String| w.strip_prefix(['?', '$']).map(str::to_owned);
        match word.as_str() {
            "{" if depth == 0 => break,
            w if depth == 0
                && (w.eq_ignore_ascii_case("WHERE") || w.eq_ignore_ascii_case("FROM")) =>
            {
                break
            }
            "(" | "{" => depth += 1,
            ")" | "}" => depth = depth.saturating_sub(1),
            _ if depth == 0 => vars.extend(name(word)),
            // `(expression AS ?name)`: only the name is projected.
            w if depth == 1 && w.eq_ignore_ascii_case("AS") => {
                vars.extend(rest.peek().and_then(|w| name(w)))
            }
            _ => (),
        }
    }
    vars
}

impl Select {
    fn parse(rep: &Representation) -> Result<Self, Error> {
        serde_json::from_slice(&rep.bytes).map_err(|_| bad("Expected SELECT results."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn malformed_answers_never_mean_empty_results() {
        let rep = data(br#"{"head":{},"boolean":false}"#.to_vec(), RESULTS);
        assert!(Select::parse(&rep).is_err());
    }

    #[test]
    fn the_loader_must_receive_the_exact_graph_name() {
        for value in ["relative", "urn:a urn:b", "urn:a\tku", "urn:a\u{2028}"] {
            let term = json!({"type":"uri","value":value});
            assert!(graph_iri(Some(&term), "Test", None).is_err(), "{value:?}");
        }
    }

    #[test]
    fn a_projection_is_read_from_the_words_of_the_query() {
        for (query, want) in [
            ("SELECT ?a $b WHERE { ?a ?p ?b }", vec!["a", "b"]),
            ("select distinct ?a { ?a ?p ?o }", vec!["a"]),
            (
                "PREFIX e: <urn:e:> # SELECT ?no\nSELECT ?a (COUNT(DISTINCT ?x) AS ?n) \
                 (IF(?y > 1, \"AS ?no\", ?z) as ?m) FROM <urn:g> WHERE { ?a e:p ?x }",
                vec!["a", "n", "m"],
            ),
            (
                "SELECT (EXISTS { SELECT (?q AS ?no) { ?q ?r ?s } } AS ?yes) ?a { ?a ?p ?o }",
                vec!["yes", "a"],
            ),
            ("SELECT * WHERE { ?a ?p ?o }", vec![]),
        ] {
            assert_eq!(projected(query), want, "{query}");
        }
    }
}
