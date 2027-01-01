//! A bounded left join on the rows of another lens (ledger #5648).
use super::*;
use futures_util::future::try_join_all;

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
}

fn bad(detail: &str) -> Error {
    refuse("per-row", detail)
}

impl PerRow {
    pub(super) fn check(&self, lens: &Lens) -> Result<(), Error> {
        if !lens_name_ok(&self.lens) || !variable_name(&self.graph) {
            return Err(bad("Name a source lens and its graph variable."));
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
        lens: &Lens,
        resource: &str,
        chosen: &Selection,
        context: Option<&context::Context>,
        request: Request,
    ) -> Result<Representation, Error> {
        let driver = read_lens(inv, &self.lens).await?;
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
        let graphs = answer
            .results
            .bindings
            .iter()
            .take(lens.bound)
            .map(|row| graph_iri(row.get(&self.graph), &lens.legend, context))
            .collect::<Result<Vec<_>, Error>>()?;
        let requests = graphs.into_iter().map(|graph| {
            let query = request
                .clone()
                .with_arg("graph", ArgRef::Inline(graph.as_bytes().to_vec()));
            issue_query(inv, context, query)
        });
        let replies = try_join_all(requests).await?;
        let mut expiry = source.expiry;
        for (row, reply) in answer.results.bindings.iter_mut().zip(replies) {
            expiry = expiry.most_restrictive(reply.expiry);
            let mut detail = Select::parse(&reply)?;
            if detail.results.bindings.len() > 1 {
                return Err(bad("A row's graph returned more than one match."));
            }
            for var in detail.head.vars {
                if !answer.head.vars.contains(&var) {
                    answer.head.vars.push(var);
                }
            }
            if let Some(extra) = detail.results.bindings.pop() {
                for (key, term) in extra {
                    if row.get(&key).is_some_and(|old| old != &term) {
                        return Err(bad(
                            "The two queries gave different values for the same column.",
                        ));
                    }
                    row.insert(key, term);
                }
            }
        }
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
}
