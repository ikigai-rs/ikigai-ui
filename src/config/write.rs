//! Writing a [`Config`] back out (ledger #5217): the one direction from the compiled config to
//! each written form, and to its graph. Every face of `urn:iki:ui:config:name:{c}` that is not
//! today's JSON is made here ([`Config::outline`], [`Config::sexpr`], [`Config::turtle`],
//! [`Config::json_ld`]), and so is the starting template a later item builds on.
//!
//! Reading what is written gives the config back: `parse(write(c))` equals `c` by
//! [`Config::positionless`] (`tests/config.rs`). What a written form cannot spell is
//! refused (`InvalidArgument`), never written lossily: an outline has no `:replacement`, and an
//! s-expression has no bare word that begins with `:` or is `#t` or `#f`. Text past a reader's own
//! bound (its bytes, an outline's lines, an s-expression's nested lists, which count the `config`
//! and `screen` lists around a body) is refused too: it could not be read back.
//!
//! ## The graph
//!
//! Turtle and JSON-LD hold the same triples, and no blank node: every node is named under the
//! config's own name.
//!
//! | node | IRI |
//! |---|---|
//! | the config | `urn:iki:ui:config:name:{c}` |
//! | a setting default | `urn:iki:ui:config:name:{c}:setting:name:{s}` |
//! | a screen, an element | `urn:iki:ui:config:name:{c}:screen:name:{p}`, `…:element:name:{p}` |
//! | a line of its body | `…:{screen\|element}:name:{p}:node:path:{i}` for the root, `…:node:path:{i}.{j}` below it, `…:replacement` for a replacement |
//! | the navigation | `urn:iki:ui:config:name:{c}:navigation` |
//! | a group, an entry | `…:navigation:group:name:{g}`, `…:navigation:group:name:{g}:entry:name:{e}` |
//!
//! A line's kind is its `rdf:type` (`urn:iki:ui:kind:name:{k}`, `urn:iki:ui:structure:name:{k}`,
//! or an element's IRI); a reference line names what it reads with `ui:reference`. Every other
//! word is a property, `urn:iki:ui:property:name:{word}`, the vocabulary the model's JSON-LD
//! context (`urn:iki:ui:context`) maps every word to. Order is `ui:order` ([`crate::lens::ORDER`]),
//! from 0. A kind's property has the type the model gives it (a heading's `level` an integer, a
//! `required` a boolean), and an element's argument the type it reads as; an override on a
//! reference is its written text, since what it types is the referenced node's.

use ikigai_core::Error;
use ikigai_sexpr::Sexpr;

use super::{Config, Part, PREFIX};
use crate::lens::ORDER;
use crate::model::Value;
use crate::screen::{Head, Line, Raw};

/// What the outline and s-expression writers refuse with.
fn refuse(config: &str, detail: impl std::fmt::Display) -> Error {
    Error::InvalidArgument {
        name: "config".into(),
        detail: format!("{PREFIX}{config}: {detail}"),
    }
}

/// `text`, or a refusal when `bound`, the reader's own, would not read it back.
fn readable(
    config: &str,
    form: &str,
    text: String,
    bound: for<'a> fn(&str, &'a [u8]) -> Result<&'a str, Error>,
) -> Result<String, Error> {
    match bound(&format!("{PREFIX}{config}"), text.as_bytes()) {
        Ok(_) => Ok(text),
        Err(Error::InvalidArgument { detail, .. }) => Err(refuse(
            config,
            format!("written as {form} it could not be read back: {detail}"),
        )),
        Err(other) => Err(other),
    }
}

/// A value as an outline writes it: `"…"` with `\"`, `\\`, `\n`, `\r` and `\t` escaped.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn bare_ok(text: &str) -> bool {
    !text.is_empty()
        && !text
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || c == '"')
}

fn outline_value(config: &str, key: &str, raw: &Raw) -> Result<String, Error> {
    if raw.quoted {
        Ok(quoted(&raw.text))
    } else if bare_ok(&raw.text) {
        Ok(raw.text.clone())
    } else {
        Err(refuse(
            config,
            format!("`{key}` holds a bare value an outline cannot spell"),
        ))
    }
}

fn head_name(head: &Head) -> &str {
    match head {
        Head::Kind(k) => k,
        Head::Element(e) | Head::Reference(e) => e,
    }
}

/// One line and the lines under it, at `indent` columns. Recursion is bounded by the
/// screen's own nesting bound ([`crate::screen::MAX_NESTING`]), which reading held it to.
fn outline_line(config: &str, line: &Line, indent: usize, out: &mut String) -> Result<(), Error> {
    if line.replacement.is_some() {
        return Err(refuse(
            config,
            format!(
                "a `{}` with a `:replacement` has no outline spelling: read it as an s-expression",
                head_name(&line.head)
            ),
        ));
    }
    out.push_str(&" ".repeat(indent));
    out.push_str(head_name(&line.head));
    for (k, v) in &line.properties {
        out.push(' ');
        out.push_str(k);
        out.push('=');
        out.push_str(&outline_value(config, k, v)?);
    }
    out.push('\n');
    for child in &line.children {
        outline_line(config, child, indent + 2, out)?;
    }
    Ok(())
}

fn outline_part(config: &str, word: &str, part: &Part, out: &mut String) -> Result<(), Error> {
    out.push_str(&format!("  {word} name={}\n", part.name));
    if let Some((_, table)) = &part.body.prefixes {
        out.push_str(&format!("    @prefixes {table}\n"));
    }
    outline_line(config, &part.body.root, 4, out)
}

/// An unquoted value as the s-expression reader reads it back: an integer, or a symbol.
fn sexpr_value(config: &str, key: &str, raw: &Raw) -> Result<Sexpr, Error> {
    if raw.quoted {
        return Ok(Sexpr::Str(raw.text.clone()));
    }
    if let Ok(n) = raw.text.parse::<i64>() {
        if n.to_string() == raw.text {
            return Ok(Sexpr::Int(n));
        }
    }
    if raw.text.starts_with(':') || raw.text == "#t" || raw.text == "#f" {
        return Err(refuse(
            config,
            format!("`{key}` holds a bare value an s-expression cannot spell"),
        ));
    }
    Ok(Sexpr::Symbol(raw.text.clone()))
}

fn sexpr_line(config: &str, line: &Line) -> Result<Sexpr, Error> {
    let mut items = vec![Sexpr::Symbol(head_name(&line.head).to_string())];
    for (k, v) in &line.properties {
        items.push(Sexpr::Symbol(format!(":{k}")));
        items.push(sexpr_value(config, k, v)?);
    }
    if let Some(r) = &line.replacement {
        items.push(Sexpr::Symbol(":replacement".into()));
        items.push(sexpr_line(config, r)?);
    }
    for child in &line.children {
        items.push(sexpr_line(config, child)?);
    }
    Ok(Sexpr::List(items))
}

fn sym(s: &str) -> Sexpr {
    Sexpr::Symbol(s.to_string())
}

fn kw(items: &mut Vec<Sexpr>, key: &str, value: &str) {
    items.push(Sexpr::Symbol(format!(":{key}")));
    items.push(Sexpr::Str(value.to_string()));
}

/// A datum laid out one list per line, nested lists indented two spaces (as
/// [`crate::sexpr::print`] lays out a model).
fn layout(datum: &Sexpr, indent: usize, out: &mut String) {
    let Sexpr::List(items) = datum else {
        out.push_str(&ikigai_sexpr::write(datum));
        return;
    };
    out.push('(');
    for (i, item) in items.iter().enumerate() {
        if let Sexpr::List(_) = item {
            out.push('\n');
            out.push_str(&" ".repeat(indent + 2));
            layout(item, indent + 2, out);
        } else {
            if i > 0 {
                out.push(' ');
            }
            out.push_str(&ikigai_sexpr::write(item));
        }
    }
    out.push(')');
}

/// An object of a triple.
enum Object {
    Iri(String),
    Text(String),
    Int(i64),
    Flag(bool),
}

const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

fn property(word: &str) -> String {
    format!("urn:iki:ui:property:name:{word}")
}

struct Graph {
    triples: Vec<(String, String, Object)>,
}

impl Graph {
    fn iri(&mut self, s: &str, p: &str, o: impl Into<String>) {
        self.triples
            .push((s.to_string(), p.to_string(), Object::Iri(o.into())));
    }
    fn text(&mut self, s: &str, p: &str, o: impl Into<String>) {
        self.triples
            .push((s.to_string(), p.to_string(), Object::Text(o.into())));
    }
    fn order(&mut self, s: &str, o: usize) {
        self.triples
            .push((s.to_string(), ORDER.to_string(), Object::Int(o as i64)));
    }

    /// A line's property, typed as the compiled model types it.
    fn value(&mut self, s: &str, head: &Head, key: &str, raw: &Raw) {
        let typed = match head {
            Head::Kind(k) => crate::model::kind(k)
                .or_else(|| crate::model::structure(k))
                .and_then(|k| k.property(key))
                .and_then(|t| crate::screen::coerce(Some(t), raw).ok()),
            Head::Element(_) => crate::screen::coerce(None, raw).ok(),
            Head::Reference(_) => None,
        };
        let object = match typed {
            Some(Value::Number(n)) => Object::Int(n),
            Some(Value::Bool(b)) => Object::Flag(b),
            Some(Value::Text(t)) => Object::Text(t),
            None => Object::Text(raw.text.clone()),
        };
        self.triples.push((s.to_string(), property(key), object));
    }

    /// A line under `id`, its children under `id.{i}`, its replacement under `id:replacement`.
    fn line(&mut self, id: &str, line: &Line) {
        match &line.head {
            Head::Kind(k) => {
                let base = if crate::model::structure(k).is_some() {
                    crate::model::STRUCTURE_PREFIX
                } else {
                    crate::model::KIND_PREFIX
                };
                self.iri(id, RDF_TYPE, format!("{base}{k}"));
            }
            Head::Element(e) => self.iri(id, RDF_TYPE, e.clone()),
            Head::Reference(r) => {
                self.iri(id, RDF_TYPE, "urn:iki:ui:structure:name:reference");
                self.text(id, &property("reference"), r.clone());
            }
        }
        for (k, v) in &line.properties {
            self.value(id, &line.head, k, v);
        }
        if let Some(r) = &line.replacement {
            let rid = format!("{id}:replacement");
            self.iri(id, &property("replacement"), rid.clone());
            self.line(&rid, r);
        }
        for (i, child) in line.children.iter().enumerate() {
            let cid = format!("{id}.{i}");
            self.iri(id, &property("child"), cid.clone());
            self.order(&cid, i);
            self.line(&cid, child);
        }
    }

    fn turtle(&self) -> String {
        // Group by subject, in the order each was first named.
        let mut order: Vec<&str> = Vec::new();
        for (s, _, _) in &self.triples {
            if !order.contains(&s.as_str()) {
                order.push(s);
            }
        }
        let mut sorted: Vec<&(String, String, Object)> = Vec::with_capacity(self.triples.len());
        for subject in order {
            sorted.extend(self.triples.iter().filter(|(s, _, _)| s == subject));
        }
        let mut out = String::new();
        let mut last: Option<&str> = None;
        for (s, p, o) in sorted {
            if last == Some(s.as_str()) {
                out.push_str(" ;\n    ");
            } else {
                if last.is_some() {
                    out.push_str(" .\n");
                }
                out.push_str(&format!("<{s}>\n    "));
                last = Some(s);
            }
            out.push_str(&format!("<{p}> "));
            match o {
                Object::Iri(i) => out.push_str(&format!("<{i}>")),
                Object::Text(t) => out.push_str(&turtle_string(t)),
                Object::Int(n) => out.push_str(&n.to_string()),
                Object::Flag(b) => out.push_str(&b.to_string()),
            }
        }
        if last.is_some() {
            out.push_str(" .\n");
        }
        out
    }

    /// Expanded, flattened JSON-LD: one object per node, every predicate a full IRI, so it
    /// needs no context to read.
    fn json_ld(&self) -> serde_json::Value {
        let mut nodes: Vec<(String, serde_json::Map<String, serde_json::Value>)> = Vec::new();
        for (s, p, o) in &self.triples {
            let index = match nodes.iter().position(|(id, _)| id == s) {
                Some(i) => i,
                None => {
                    let mut m = serde_json::Map::new();
                    m.insert("@id".into(), serde_json::Value::String(s.clone()));
                    nodes.push((s.clone(), m));
                    nodes.len() - 1
                }
            };
            let node = &mut nodes[index].1;
            let (key, value) = match o {
                Object::Iri(i) if p == RDF_TYPE => ("@type".to_string(), serde_json::json!(i)),
                Object::Iri(i) => (p.clone(), serde_json::json!({ "@id": i })),
                Object::Text(t) => (p.clone(), serde_json::json!({ "@value": t })),
                Object::Int(n) => (p.clone(), serde_json::json!({ "@value": n })),
                Object::Flag(b) => (p.clone(), serde_json::json!({ "@value": b })),
            };
            match node
                .entry(key)
                .or_insert_with(|| serde_json::Value::Array(Vec::new()))
            {
                serde_json::Value::Array(a) => a.push(value),
                _ => unreachable!("every entry is an array"),
            }
        }
        serde_json::json!({
            "@graph": nodes.into_iter().map(|(_, m)| serde_json::Value::Object(m)).collect::<Vec<_>>()
        })
    }
}

/// A Turtle string literal: `"…"` with `\"`, `\\`, `\n`, `\r` and `\t` escaped, and every
/// other control character as `\u`.
fn turtle_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

impl Config {
    /// Its outline form, which [`super::parse_outline`] reads back to it.
    pub fn outline(&self) -> Result<String, Error> {
        let mut out = String::new();
        out.push_str(&format!(
            "config name={} label={}",
            self.name,
            quoted(&self.label)
        ));
        if !self.summary.is_empty() {
            out.push_str(&format!(" summary={}", quoted(&self.summary)));
        }
        out.push('\n');
        for d in &self.defaults {
            out.push_str(&format!(
                "  setting name={} value={}\n",
                d.name,
                quoted(&d.value)
            ));
        }
        for r in &self.replaces {
            out.push_str(&format!("  replace screen={}\n", r.screen));
        }
        if let Some(a) = &self.navigation {
            out.push_str(&format!("  navigation form={}\n", a.form.word()));
            for g in &a.groups {
                out.push_str(&format!("    group name={}", g.name));
                if let Some(l) = &g.label {
                    out.push_str(&format!(" label={}", quoted(l)));
                }
                out.push('\n');
                for e in &g.entries {
                    out.push_str(&format!("      entry name={}\n", e.name));
                }
            }
        }
        for p in &self.elements {
            outline_part(&self.name, "element", p, &mut out)?;
        }
        for p in &self.screens {
            outline_part(&self.name, "screen", p, &mut out)?;
        }
        readable(&self.name, "an outline", out, crate::screen::bound)
    }

    /// Its s-expression datum, which [`super::parse_sexpr`] reads back to it.
    pub fn sexpr(&self) -> Result<String, Error> {
        let mut items = vec![sym("config")];
        kw(&mut items, "name", &self.name);
        kw(&mut items, "label", &self.label);
        if !self.summary.is_empty() {
            kw(&mut items, "summary", &self.summary);
        }
        for d in &self.defaults {
            let mut s = vec![sym("setting")];
            kw(&mut s, "name", &d.name);
            kw(&mut s, "value", &d.value);
            items.push(Sexpr::List(s));
        }
        for r in &self.replaces {
            let mut s = vec![sym("replace")];
            kw(&mut s, "screen", &r.screen);
            items.push(Sexpr::List(s));
        }
        if let Some(a) = &self.navigation {
            let mut n = vec![sym("navigation")];
            kw(&mut n, "form", a.form.word());
            for g in &a.groups {
                let mut gs = vec![sym("group")];
                kw(&mut gs, "name", &g.name);
                if let Some(l) = &g.label {
                    kw(&mut gs, "label", l);
                }
                for e in &g.entries {
                    let mut es = vec![sym("entry")];
                    kw(&mut es, "name", &e.name);
                    gs.push(Sexpr::List(es));
                }
                n.push(Sexpr::List(gs));
            }
            items.push(Sexpr::List(n));
        }
        let part = |word: &str, p: &Part| -> Result<Sexpr, Error> {
            let mut s = vec![sym(word)];
            kw(&mut s, "name", &p.name);
            if let Some((_, table)) = &p.body.prefixes {
                s.push(Sexpr::List(vec![sym("@prefixes"), sym(table)]));
            }
            s.push(sexpr_line(&self.name, &p.body.root)?);
            Ok(Sexpr::List(s))
        };
        for p in &self.elements {
            items.push(part("element", p)?);
        }
        for p in &self.screens {
            items.push(part("screen", p)?);
        }
        let mut out = String::new();
        layout(&Sexpr::List(items), 0, &mut out);
        out.push('\n');
        readable(&self.name, "an s-expression", out, crate::sexpr::bound)
    }

    fn graph(&self) -> Graph {
        let mut g = Graph {
            triples: Vec::new(),
        };
        let me = format!("{PREFIX}{}", self.name);
        g.text(&me, &property("name"), self.name.clone());
        g.text(&me, &property("label"), self.label.clone());
        if !self.summary.is_empty() {
            g.text(&me, &property("summary"), self.summary.clone());
        }
        for (i, d) in self.defaults.iter().enumerate() {
            let id = format!("{me}:setting:name:{}", d.name);
            g.iri(&me, &property("default"), id.clone());
            g.iri(
                &id,
                &property("setting"),
                format!("{}{}", crate::setting::PREFIX, d.name),
            );
            g.text(&id, &property("value"), d.value.clone());
            g.order(&id, i);
        }
        for r in &self.replaces {
            g.iri(
                &me,
                &property("replace"),
                format!("{}{}", crate::screen::SCREEN_PREFIX, r.screen),
            );
        }
        if let Some(a) = &self.navigation {
            let nav = format!("{me}:navigation");
            g.iri(&me, &property("navigation"), nav.clone());
            g.text(&nav, &property("form"), a.form.word());
            for (i, group) in a.groups.iter().enumerate() {
                let gid = format!("{nav}:group:name:{}", group.name);
                g.iri(&nav, &property("group"), gid.clone());
                g.text(&gid, &property("name"), group.name.clone());
                if let Some(l) = &group.label {
                    g.text(&gid, &property("label"), l.clone());
                }
                g.order(&gid, i);
                for (j, e) in group.entries.iter().enumerate() {
                    let eid = format!("{gid}:entry:name:{}", e.name);
                    g.iri(&gid, &property("entry"), eid.clone());
                    g.text(&eid, &property("name"), e.name.clone());
                    g.order(&eid, j);
                }
            }
        }
        for (word, parts) in [("element", &self.elements), ("screen", &self.screens)] {
            for (i, p) in parts.iter().enumerate() {
                let pid = format!("{me}:{word}:name:{}", p.name);
                g.iri(&me, &property(word), pid.clone());
                g.text(&pid, &property("name"), p.name.clone());
                g.order(&pid, i);
                if let Some((_, table)) = &p.body.prefixes {
                    g.iri(&pid, &property("prefixes"), table.clone());
                }
                let root = format!("{pid}:node:path:0");
                g.iri(&pid, &property("child"), root.clone());
                g.line(&root, &p.body.root);
            }
        }
        g
    }

    /// Its graph as Turtle: no blank node, every node named under the config's own name.
    pub fn turtle(&self) -> String {
        self.graph().turtle()
    }

    /// Its graph as expanded JSON-LD, the same triples as [`Config::turtle`].
    pub fn json_ld(&self) -> serde_json::Value {
        self.graph().json_ld()
    }
}
