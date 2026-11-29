//! The map renderer's geometry (ledger #3887, a basic renderer of the lens epic #3517).
//!
//! | name | kind | what it is |
//! |---|---|---|
//! | `urn:iki:ui:renderer:name:map` | data | the `map` renderer: a group marked [`VIEW`] holding a table of the lens's rows, one per place, its link the row's home link, its coordinates said in words ([`describe`]) and as given (the cell marked [`GEOMETRY`]) |
//! | `urn:iki:ui:hint:map:` | hint namespace | a face that claims it (the html face) draws the group's rows as a map before the table; a face that does not keeps the table, which is the same rows with the same links |
//! | `urn:iki:ui:map:tiles` | data (a host's) | the base map's tiles, [`Tiles`] as JSON; unbound, the map is drawn on a plain ground. Never a hard-coded third-party URL: the template is a same-origin path the host serves (or proxies) |
//!
//! **A value with coordinates** is a `geo:` URI (RFC 5870: `geo:{lat},{lon}[,{alt}]`, WGS 84,
//! any other `crs=` refused) or a WKT literal (`POINT`, `MULTIPOINT`, `LINESTRING`,
//! `MULTILINESTRING`, `POLYGON`, `MULTIPOLYGON`, longitude first, optionally led by GeoSPARQL's
//! `<http://www.opengis.net/def/crs/OGC/1.3/CRS84>`; any other CRS refused, since its axis
//! order and units are not WGS 84 longitude and latitude). A value that is none of these is not
//! drawn, and its row says why: the table never drops a row the map cannot draw.
//!
//! **The map is the table drawn.** The html face draws one inline SVG before the table: each
//! point a circle and each region a path, inside a link to the SAME href as the row's link, so a
//! click on the map selects exactly what the row's link selects (its home, or in a workspace
//! pane the link the pane rewrites it to). The SVG is `aria-hidden` and its links take no tab
//! stop: the table, after it and linked from its caption, is the one way in for a keyboard or a
//! screen reader, and it says everything the map shows.
//!
//! **Bounded.** At most [`MAX_VERTICES`] vertices are drawn (past them the rest are not, and the
//! caption says so) and at most [`MAX_TILES`] tiles fetched; a geometry's text is read only up
//! to [`MAX_GEOMETRY_BYTES`].

use ikigai_fn::html::{attr, html_text, safe_href};
use serde::Deserialize;

use crate::model::{Hint, Node, Value};

/// The map hints' namespace.
pub const HINTS: &str = "urn:iki:ui:hint:map:";
/// On a group: draw its rows as a map (value `map`).
pub const VIEW: &str = "urn:iki:ui:hint:map:view";
/// On a table cell's `text`: this cell holds the row's coordinates (value `geometry`).
pub const GEOMETRY: &str = "urn:iki:ui:hint:map:geometry";
/// The host's tile configuration, [`Tiles`] as JSON.
pub const TILES: &str = "urn:iki:ui:map:tiles";
/// The most vertices one map draws.
pub const MAX_VERTICES: usize = 10_000;
/// The most tiles one map fetches.
pub const MAX_TILES: usize = 24;
/// The longest geometry text read.
pub const MAX_GEOMETRY_BYTES: usize = 64 * 1024;
/// The map's drawing size, in CSS pixels (its viewBox).
pub const WIDTH: f64 = 640.0;
/// See [`WIDTH`].
pub const HEIGHT: f64 = 400.0;
const PAD: f64 = 24.0;
const TILE: f64 = 256.0;
const MAX_LAT: f64 = 85.051_128_78;
const CRS84: &str = "http://www.opengis.net/def/crs/OGC/1.3/CRS84";

/// A geometry in WGS 84, each position `(longitude, latitude)`.
#[derive(Debug, Clone, PartialEq)]
pub enum Geometry {
    /// One or more points.
    Points(Vec<(f64, f64)>),
    /// One or more lines.
    Lines(Vec<Vec<(f64, f64)>>),
    /// One or more regions, each its rings (the first outer, the rest holes).
    Regions(Vec<Vec<Vec<(f64, f64)>>>),
}

impl Geometry {
    fn positions(&self) -> Vec<(f64, f64)> {
        match self {
            Geometry::Points(p) => p.clone(),
            Geometry::Lines(l) => l.iter().flatten().copied().collect(),
            Geometry::Regions(r) => r.iter().flatten().flatten().copied().collect(),
        }
    }

    fn vertices(&self) -> usize {
        self.positions().len()
    }
}

fn position(lon: f64, lat: f64) -> Result<(f64, f64), String> {
    if !lon.is_finite() || !lat.is_finite() {
        return Err("a coordinate is not a number".into());
    }
    if !(-180.0..=180.0).contains(&lon) {
        return Err(format!("longitude {lon} is outside -180 to 180"));
    }
    if !(-90.0..=90.0).contains(&lat) {
        return Err(format!("latitude {lat} is outside -90 to 90"));
    }
    Ok((lon, lat))
}

fn number(s: &str) -> Result<f64, String> {
    s.trim()
        .parse::<f64>()
        .map_err(|_| format!("`{}` is not a number", s.trim()))
}

/// Reads a `geo:` URI or a WKT literal, or says in words why it cannot be drawn.
pub fn parse(text: &str) -> Result<Geometry, String> {
    if text.len() > MAX_GEOMETRY_BYTES {
        return Err(format!(
            "its coordinates are longer than {MAX_GEOMETRY_BYTES} bytes"
        ));
    }
    let text = text.trim();
    if text.is_empty() || text == "(none)" {
        return Err("it has no coordinates".into());
    }
    if text
        .get(..4)
        .is_some_and(|p| p.eq_ignore_ascii_case("geo:"))
    {
        return geo_uri(text.get(4..).unwrap_or_default());
    }
    wkt(text)
}

fn geo_uri(rest: &str) -> Result<Geometry, String> {
    let mut parts = rest.split(';');
    let coords = parts.next().unwrap_or_default();
    for p in parts {
        let (k, v) = p.split_once('=').unwrap_or((p, ""));
        if k.eq_ignore_ascii_case("crs") && !v.eq_ignore_ascii_case("wgs84") {
            return Err(format!("its coordinate system `{v}` is not WGS 84"));
        }
    }
    let nums: Vec<&str> = coords.split(',').collect();
    if !(2..=3).contains(&nums.len()) {
        return Err("a geo: URI is latitude,longitude".into());
    }
    let lat = number(nums[0])?;
    let lon = number(nums[1])?;
    Ok(Geometry::Points(vec![position(lon, lat)?]))
}

/// A WKT reader over the six drawable kinds.
///
/// Hand-written because no vetted crate serves: the `wkt` and `geo` crates parse every kind,
/// GEOMETRYCOLLECTION included, recursively and without a bound on the input, and pull in a
/// geometry stack this crate does not otherwise need. This reader is a fixed depth (at most
/// three levels of parentheses, MULTIPOLYGON's), never recurses, refuses GEOMETRYCOLLECTION
/// and the other kinds it does not draw by name, and only ever sees input [`parse`] has bounded
/// to [`MAX_GEOMETRY_BYTES`] (64 KiB), so a deep or long value is refused in words, never a
/// stack overflow or an unbounded allocation.
struct Wkt<'a> {
    s: &'a str,
}

impl<'a> Wkt<'a> {
    fn skip(&mut self) {
        self.s = self.s.trim_start();
    }

    fn eat(&mut self, c: char) -> Result<(), String> {
        self.skip();
        match self.s.strip_prefix(c) {
            Some(rest) => {
                self.s = rest;
                Ok(())
            }
            None => Err(format!("its WKT is not well formed (expected `{c}`)")),
        }
    }

    fn peek(&mut self, c: char) -> bool {
        self.skip();
        self.s.starts_with(c)
    }

    fn word(&mut self) -> String {
        self.skip();
        let end = self
            .s
            .find(|c: char| !c.is_ascii_alphabetic())
            .unwrap_or(self.s.len());
        let w = self.s[..end].to_ascii_uppercase();
        self.s = &self.s[end..];
        w
    }

    /// `x y [z [m]]`
    fn position(&mut self) -> Result<(f64, f64), String> {
        self.skip();
        let end = self.s.find([',', ')']).unwrap_or(self.s.len());
        let nums: Vec<&str> = self.s[..end].split_whitespace().collect();
        self.s = &self.s[end..];
        if !(2..=4).contains(&nums.len()) {
            return Err("a WKT position is longitude latitude".into());
        }
        position(number(nums[0])?, number(nums[1])?)
    }

    /// `( p, p, … )`
    fn positions(&mut self) -> Result<Vec<(f64, f64)>, String> {
        self.eat('(')?;
        let mut out = vec![self.point_in_list()?];
        while self.peek(',') {
            self.eat(',')?;
            out.push(self.point_in_list()?);
        }
        self.eat(')')?;
        Ok(out)
    }

    /// A MULTIPOINT may write each point bare or in its own parentheses.
    fn point_in_list(&mut self) -> Result<(f64, f64), String> {
        if self.peek('(') {
            self.eat('(')?;
            let p = self.position()?;
            self.eat(')')?;
            Ok(p)
        } else {
            self.position()
        }
    }

    /// `( list, list, … )` of `inner`.
    fn many<T>(&mut self, inner: fn(&mut Self) -> Result<T, String>) -> Result<Vec<T>, String> {
        self.eat('(')?;
        let mut out = vec![inner(self)?];
        while self.peek(',') {
            self.eat(',')?;
            out.push(inner(self)?);
        }
        self.eat(')')?;
        Ok(out)
    }

    fn rings(&mut self) -> Result<Vec<Vec<(f64, f64)>>, String> {
        let rings = self.many(Self::positions)?;
        if rings.iter().any(|r| r.len() < 3) {
            return Err("a WKT polygon's ring has fewer than three positions".into());
        }
        Ok(rings)
    }
}

fn wkt(text: &str) -> Result<Geometry, String> {
    let mut text = text;
    if let Some(rest) = text.strip_prefix('<') {
        let (crs, after) = rest
            .split_once('>')
            .ok_or("its WKT's coordinate system is not closed with `>`")?;
        if crs.trim() != CRS84 {
            return Err(format!(
                "its coordinate system <{}> is not WGS 84 longitude and latitude (CRS84)",
                crs.trim()
            ));
        }
        text = after;
    }
    let mut r = Wkt { s: text };
    let kind = r.word();
    const DRAWN: [&str; 6] = [
        "POINT",
        "MULTIPOINT",
        "LINESTRING",
        "MULTILINESTRING",
        "POLYGON",
        "MULTIPOLYGON",
    ];
    const OTHER: [&str; 9] = [
        "GEOMETRYCOLLECTION",
        "CIRCULARSTRING",
        "COMPOUNDCURVE",
        "CURVEPOLYGON",
        "MULTICURVE",
        "MULTISURFACE",
        "POLYHEDRALSURFACE",
        "TIN",
        "TRIANGLE",
    ];
    if OTHER.contains(&kind.as_str()) {
        return Err(format!("its WKT kind {kind} is not drawn"));
    }
    if !DRAWN.contains(&kind.as_str()) {
        return Err("it is not a geo: URI or a WKT literal".into());
    }
    let mut dims = r.word();
    if matches!(dims.as_str(), "Z" | "M" | "ZM") {
        dims = r.word();
    }
    match dims.as_str() {
        "" => {}
        "EMPTY" => return Err("its WKT is EMPTY".into()),
        _ => return Err("its WKT is not well formed".into()),
    }
    let g = match kind.as_str() {
        "POINT" => {
            r.eat('(')?;
            let p = r.position()?;
            r.eat(')')?;
            Geometry::Points(vec![p])
        }
        "MULTIPOINT" => Geometry::Points(r.positions()?),
        "LINESTRING" => Geometry::Lines(vec![r.positions()?]),
        "MULTILINESTRING" => Geometry::Lines(r.many(Wkt::positions)?),
        "POLYGON" => Geometry::Regions(vec![r.rings()?]),
        "MULTIPOLYGON" => Geometry::Regions(r.many(Wkt::rings)?),
        _ => unreachable!("only the drawn kinds reach here"),
    };
    r.skip();
    if !r.s.is_empty() {
        return Err("its WKT has text after the geometry".into());
    }
    Ok(g)
}

fn degrees(v: f64, pos: char, neg: char) -> String {
    let d = format!("{:.4}", v.abs());
    let d = d.trim_end_matches('0').trim_end_matches('.');
    format!("{d}\u{b0} {}", if v < 0.0 { neg } else { pos })
}

fn at(lon: f64, lat: f64) -> String {
    format!("{}, {}", degrees(lat, 'N', 'S'), degrees(lon, 'E', 'W'))
}

fn center(ps: &[(f64, f64)]) -> (f64, f64) {
    let (lo, la) = ps.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y));
    (lo / ps.len() as f64, la / ps.len() as f64)
}

/// What the table says of a value with coordinates: where it is, in words, or why it is not
/// drawn. The map shows nothing this sentence does not say.
pub fn describe(text: &str) -> String {
    match parse(text) {
        Ok(Geometry::Points(p)) if p.len() == 1 => format!("A point at {}", at(p[0].0, p[0].1)),
        Ok(Geometry::Points(p)) => {
            let (lon, lat) = center(&p);
            format!("{} points around {}", p.len(), at(lon, lat))
        }
        Ok(g @ Geometry::Lines(_)) => {
            let ps = g.positions();
            let (lon, lat) = center(&ps);
            format!("A line of {} positions around {}", ps.len(), at(lon, lat))
        }
        Ok(Geometry::Regions(r)) => {
            let outer: Vec<(f64, f64)> = r
                .iter()
                .filter_map(|p| p.first())
                .flatten()
                .copied()
                .collect();
            let (w, e, s, n) = extent(&outer);
            let what = if r.len() == 1 {
                "A region".to_string()
            } else {
                format!("{} regions", r.len())
            };
            format!(
                "{what} from {} to {} latitude and {} to {} longitude",
                degrees(s, 'N', 'S'),
                degrees(n, 'N', 'S'),
                degrees(w, 'E', 'W'),
                degrees(e, 'E', 'W')
            )
        }
        Err(why) => format!("Not on the map: {why}"),
    }
}

fn extent(ps: &[(f64, f64)]) -> (f64, f64, f64, f64) {
    ps.iter().fold(
        (f64::MAX, f64::MIN, f64::MAX, f64::MIN),
        |(w, e, s, n), &(x, y)| (w.min(x), e.max(x), s.min(y), n.max(y)),
    )
}

/// The host's tiles (`urn:iki:ui:map:tiles`): a same-origin path template with `{z}`, `{x}`
/// and `{y}`, the attribution its terms ask for, and the deepest zoom it serves.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tiles {
    /// A path on this origin, `/…{z}…{x}…{y}…`.
    pub template: String,
    /// Said under the map, as text.
    pub attribution: String,
    /// The deepest zoom level served, at most 22.
    #[serde(default = "max_zoom")]
    pub max_zoom: u8,
}

fn max_zoom() -> u8 {
    18
}

impl Tiles {
    /// Reads and checks a tile configuration: the template must be a same-origin path (never
    /// a scheme or a `//` host), carry `{z}`, `{x}` and `{y}`, and nothing that could leave an
    /// attribute; the attribution must be nonempty.
    pub fn parse(bytes: &[u8]) -> Result<Tiles, String> {
        let t: Tiles = serde_json::from_slice(bytes)
            .map_err(|e| format!("{TILES} is not a tile configuration: {e}"))?;
        let path = &t.template;
        if !path.starts_with('/') || path.starts_with("//") || path.contains('\\') {
            return Err(format!(
                "{TILES}: the template is not a path on this origin"
            ));
        }
        if !["{z}", "{x}", "{y}"].iter().all(|k| path.contains(k)) {
            return Err(format!(
                "{TILES}: the template has no {{z}}, {{x}} and {{y}}"
            ));
        }
        if !path
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"/-_.~{}%:@!$+,;=".contains(&b))
        {
            return Err(format!(
                "{TILES}: the template has a character a path does not"
            ));
        }
        if t.attribution.trim().is_empty() {
            return Err(format!("{TILES}: the tiles have no attribution"));
        }
        if t.max_zoom > 22 {
            return Err(format!("{TILES}: max_zoom is at most 22"));
        }
        Ok(t)
    }

    fn url(&self, z: u32, x: u32, y: u32) -> String {
        self.template
            .replace("{z}", &z.to_string())
            .replace("{x}", &x.to_string())
            .replace("{y}", &y.to_string())
    }
}

/// One row of the map: the row's label, its link's href, and its coordinates as given.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// The row's link text.
    pub label: String,
    /// The row's link's href, the same on the map.
    pub href: Option<String>,
    /// The coordinates, as the query gave them.
    pub geometry: String,
}

fn text_of<'a>(n: &'a Node, name: &str) -> Option<&'a str> {
    match n.properties.get(name) {
        Some(Value::Text(s)) => Some(s),
        _ => None,
    }
}

/// Whether `node` is a group the html face draws as a map.
pub fn is_map(node: &Node) -> bool {
    node.kind == "group" && node.hint.get(VIEW) == Some(&Hint::Plain(Value::Text("map".into())))
}

fn is_geometry(node: &Node) -> bool {
    node.kind == "text"
        && node.hint.get(GEOMETRY) == Some(&Hint::Plain(Value::Text("geometry".into())))
}

/// The places of a map group: every table row under it with a cell marked [`GEOMETRY`], its
/// label and href from the row's first link (else its label).
pub fn places(node: &Node) -> Vec<Place> {
    fn walk(n: &Node, out: &mut Vec<Place>) {
        if n.kind == "table" {
            for row in &n.children {
                let Some(geo) = row.children.iter().find(|c| is_geometry(c)) else {
                    continue;
                };
                let link = row.children.iter().find(|c| c.kind == "link");
                out.push(Place {
                    label: link
                        .and_then(|l| text_of(l, "label"))
                        .or_else(|| text_of(row, "label"))
                        .unwrap_or_default()
                        .to_string(),
                    href: link.and_then(|l| text_of(l, "href")).map(str::to_string),
                    geometry: text_of(geo, "content").unwrap_or_default().to_string(),
                });
            }
            return;
        }
        for c in &n.children {
            walk(c, out);
        }
    }
    let mut out = Vec::new();
    walk(node, &mut out);
    out
}

/// Web Mercator, in world units (0..1 each way).
fn project((lon, lat): (f64, f64)) -> (f64, f64) {
    let lat = lat.clamp(-MAX_LAT, MAX_LAT).to_radians();
    let x = (lon + 180.0) / 360.0;
    let y = (1.0 - (lat.tan() + 1.0 / lat.cos()).ln() / std::f64::consts::PI) / 2.0;
    (x, y)
}

/// The map of `places` as HTML: a figure with its caption (how many places are drawn, a link
/// to the table at `#{table_id}`, the tiles' attribution) and the inline SVG, every coordinate
/// written by this function and every text escaped. `tiles` is the host's configuration or why
/// it could not be used; `None`, no tiles.
pub fn figure(
    label: &str,
    places: &[Place],
    tiles: Option<Result<Tiles, String>>,
    table_id: &str,
) -> String {
    let mut drawn: Vec<(&Place, Geometry)> = Vec::new();
    let mut not = 0usize;
    let mut past = 0usize;
    let mut vertices = 0usize;
    for p in places {
        match parse(&p.geometry) {
            Ok(g) if vertices + g.vertices() <= MAX_VERTICES => {
                vertices += g.vertices();
                drawn.push((p, g));
            }
            Ok(_) => past += 1,
            Err(_) => not += 1,
        }
    }
    // The fit: the extent of what is drawn, in world units, at the deepest whole zoom that
    // holds it (a lone point at zoom 12), centered.
    let world: Vec<(f64, f64)> = drawn
        .iter()
        .flat_map(|(_, g)| g.positions())
        .map(project)
        .collect();
    let (x0, x1, y0, y1) = extent(&world);
    let (dx, dy) = ((x1 - x0).max(0.0), (y1 - y0).max(0.0));
    let (tiles, tile_note) = match tiles {
        Some(Ok(t)) => (Some(t), None),
        Some(Err(why)) => (None, Some(why)),
        None => (None, None),
    };
    let deepest = tiles.as_ref().map_or(18, |t| t.max_zoom as u32);
    let zoom = if world.is_empty() {
        0
    } else if dx == 0.0 && dy == 0.0 {
        12.min(deepest)
    } else {
        let fit = ((WIDTH - 2.0 * PAD) / (dx * TILE)).min((HEIGHT - 2.0 * PAD) / (dy * TILE));
        (fit.log2().floor().max(0.0) as u32).min(deepest)
    };
    let scale = TILE * f64::from(1u32 << zoom);
    let (cx, cy) = if world.is_empty() {
        (0.5, 0.5)
    } else {
        ((x0 + x1) / 2.0, (y0 + y1) / 2.0)
    };
    // The viewport's top-left in world pixels at this zoom.
    let (left, top) = (cx * scale - WIDTH / 2.0, cy * scale - HEIGHT / 2.0);
    let px = |p: (f64, f64)| {
        let (x, y) = project(p);
        (x * scale - left, y * scale - top)
    };
    let mut svg = format!(
        "<svg class=\"ui-map-canvas\" viewBox=\"0 0 {WIDTH} {HEIGHT}\" width=\"{WIDTH}\" \
         height=\"{HEIGHT}\" aria-hidden=\"true\" focusable=\"false\">\
         <rect class=\"ui-map-ground\" x=\"0\" y=\"0\" width=\"{WIDTH}\" height=\"{HEIGHT}\"/>"
    );
    let mut tiles_drawn = 0;
    if let Some(t) = &tiles {
        let n = 1u32 << zoom;
        let tx0 = (left / TILE).floor().max(0.0) as u32;
        let ty0 = (top / TILE).floor().max(0.0) as u32;
        let tx1 = (((left + WIDTH) / TILE).floor() as u32).min(n - 1);
        let ty1 = (((top + HEIGHT) / TILE).floor() as u32).min(n - 1);
        'rows: for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                if tiles_drawn == MAX_TILES {
                    break 'rows;
                }
                svg.push_str(&format!(
                    "<image class=\"ui-map-tile\" href=\"{}\" x=\"{:.1}\" y=\"{:.1}\" \
                     width=\"{TILE}\" height=\"{TILE}\"/>",
                    attr(&t.url(zoom, tx, ty)),
                    f64::from(tx) * TILE - left,
                    f64::from(ty) * TILE - top
                ));
                tiles_drawn += 1;
            }
        }
    }
    for (place, g) in &drawn {
        let mut shape = String::new();
        let path = |ring: &[(f64, f64)], close: bool| {
            let mut d = String::new();
            for (i, &p) in ring.iter().enumerate() {
                let (x, y) = px(p);
                d.push_str(&format!("{}{x:.1} {y:.1}", if i == 0 { "M" } else { " L" }));
            }
            if close {
                d.push_str(" Z");
            }
            d
        };
        match g {
            Geometry::Regions(rs) => {
                let d: Vec<String> = rs.iter().flatten().map(|r| path(r, true)).collect();
                shape.push_str(&format!(
                    "<path class=\"ui-map-region\" fill-rule=\"evenodd\" d=\"{}\"/>",
                    d.join(" ")
                ));
            }
            Geometry::Lines(ls) => {
                let d: Vec<String> = ls.iter().map(|l| path(l, false)).collect();
                shape.push_str(&format!(
                    "<path class=\"ui-map-line\" d=\"{}\"/>",
                    d.join(" ")
                ));
            }
            Geometry::Points(ps) => {
                for &p in ps {
                    let (x, y) = px(p);
                    shape.push_str(&format!(
                        "<circle class=\"ui-map-point\" cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"7\"/>"
                    ));
                }
            }
        }
        let title = format!("<title>{}</title>", html_text(&place.label));
        // The same gate as the table's link: an href `safe_href` refuses is drawn unlinked.
        match place.href.as_deref().and_then(safe_href) {
            Some(href) => svg.push_str(&format!(
                "<a class=\"ui-map-place\" href=\"{}\" tabindex=\"-1\">{title}{shape}</a>",
                attr(href)
            )),
            None => svg.push_str(&format!("<g class=\"ui-map-place\">{title}{shape}</g>")),
        }
    }
    svg.push_str("</svg>");
    let mut caption = format!(
        "{}: {} drawn on the map. <a class=\"ui-map-text\" href=\"#{}\">The same places as a \
         table</a>, with the same links, follow.",
        html_text(label),
        match drawn.len() {
            1 => "1 place".to_string(),
            n => format!("{n} places"),
        },
        attr(table_id)
    );
    if not > 0 {
        caption.push_str(&format!(
            " {} no coordinates the map can draw; the table says why.",
            if not == 1 {
                "1 row has".to_string()
            } else {
                format!("{not} rows have")
            }
        ));
    }
    if past > 0 {
        caption.push_str(&format!(
            " {past} more past the map's {MAX_VERTICES} positions are in the table only."
        ));
    }
    match (&tiles, &tile_note) {
        (Some(t), _) if tiles_drawn > 0 => {
            caption.push_str(&format!(" Base map: {}.", html_text(&t.attribution)))
        }
        (_, Some(why)) => caption.push_str(&format!(" No base map: {}.", html_text(why))),
        _ => {}
    }
    format!("<figure class=\"ui-map\"><figcaption>{caption}</figcaption>{svg}</figure>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_geo_uri_is_latitude_then_longitude() {
        assert_eq!(
            parse("geo:51.5072,-0.1276").unwrap(),
            Geometry::Points(vec![(-0.1276, 51.5072)])
        );
        assert_eq!(
            parse("geo:48.2,16.37,183;u=10").unwrap(),
            Geometry::Points(vec![(16.37, 48.2)])
        );
        assert!(parse("geo:1,2;crs=Moon-2011")
            .unwrap_err()
            .contains("not WGS 84"));
        assert!(parse("geo:95,0").unwrap_err().contains("latitude"));
    }

    #[test]
    fn wkt_is_longitude_first_in_crs84_only() {
        assert_eq!(
            parse("POINT(16.37 48.2)").unwrap(),
            Geometry::Points(vec![(16.37, 48.2)])
        );
        assert_eq!(
            parse("<http://www.opengis.net/def/crs/OGC/1.3/CRS84> point z (1 2 3)").unwrap(),
            Geometry::Points(vec![(1.0, 2.0)])
        );
        assert_eq!(
            parse("MULTIPOINT((1 2), (3 4))").unwrap(),
            Geometry::Points(vec![(1.0, 2.0), (3.0, 4.0)])
        );
        assert_eq!(
            parse("MULTIPOINT(1 2, 3 4)").unwrap(),
            Geometry::Points(vec![(1.0, 2.0), (3.0, 4.0)])
        );
        let Geometry::Regions(r) =
            parse("MULTIPOLYGON(((0 0, 1 0, 1 1, 0 0)), ((2 2, 3 2, 3 3, 2 2), (2.1 2.1, 2.2 2.1, 2.2 2.2, 2.1 2.1)))")
                .unwrap()
        else {
            panic!("regions")
        };
        assert_eq!((r.len(), r[1].len()), (2, 2));
        assert!(
            parse("<http://www.opengis.net/def/crs/EPSG/0/4326> POINT(48 16)")
                .unwrap_err()
                .contains("not WGS 84 longitude and latitude")
        );
        assert!(parse("POINT EMPTY").unwrap_err().contains("EMPTY"));
        assert!(parse("CIRCULARSTRING(0 0, 1 1, 2 0)")
            .unwrap_err()
            .contains("not drawn"));
        assert!(parse("POINT(1 2) trailing").is_err());
        assert!(parse("POLYGON((0 0, 1 1))").unwrap_err().contains("three"));
        assert_eq!(
            parse("Archive lane 4").unwrap_err(),
            "it is not a geo: URI or a WKT literal"
        );
        assert!(parse("").unwrap_err().contains("no coordinates"));
    }

    #[test]
    fn every_value_is_said_in_words() {
        assert_eq!(
            describe("geo:51.5072,-0.1276"),
            "A point at 51.5072° N, 0.1276° W"
        );
        assert_eq!(
            describe("POLYGON((16 48, 17 48, 17 49, 16 48))"),
            "A region from 48° N to 49° N latitude and 16° E to 17° E longitude"
        );
        assert_eq!(
            describe("LINESTRING(0 0, 2 2)"),
            "A line of 2 positions around 1° N, 1° E"
        );
        assert!(describe("nowhere").starts_with("Not on the map: "));
    }

    #[test]
    fn tiles_are_a_same_origin_path_with_attribution() {
        let ok =
            Tiles::parse(br#"{"template": "/tiles/{z}/{x}/{y}.png", "attribution": "Test tiles"}"#)
                .unwrap();
        assert_eq!(ok.url(3, 4, 5), "/tiles/3/4/5.png");
        for bad in [
            r#"{"template": "https://tile.example.org/{z}/{x}/{y}.png", "attribution": "x"}"#,
            r#"{"template": "//tile.example.org/{z}/{x}/{y}.png", "attribution": "x"}"#,
            r#"{"template": "/tiles/{z}/{x}.png", "attribution": "x"}"#,
            r#"{"template": "/tiles/{z}/{x}/{y}\".png", "attribution": "x"}"#,
            r#"{"template": "/tiles/{z}/{x}/{y}.png", "attribution": " "}"#,
            r#"{"template": "/tiles/{z}/{x}/{y}.png", "attribution": "x", "max_zoom": 30}"#,
        ] {
            assert!(Tiles::parse(bad.as_bytes()).is_err(), "{bad}");
        }
    }

    fn place(label: &str, href: &str, geo: &str) -> Place {
        Place {
            label: label.into(),
            href: Some(href.into()),
            geometry: geo.into(),
        }
    }

    #[test]
    fn the_map_links_each_place_where_its_row_links() {
        let places = [
            place("Vienna", "/v/vienna", "geo:48.2082,16.3738"),
            place("Graz", "/v/graz", "POINT(15.4395 47.0707)"),
            place(
                "Park",
                "/v/park",
                "POLYGON((16.3 48.1, 16.4 48.1, 16.4 48.2, 16.3 48.1))",
            ),
            place("Nowhere", "/v/nowhere", "somewhere"),
        ];
        let html = figure("Places", &places, None, "t");
        assert_eq!(html.matches("<a class=\"ui-map-place\"").count(), 3);
        for href in ["/v/vienna", "/v/graz", "/v/park"] {
            assert!(
                html.contains(&format!("href=\"{href}\" tabindex=\"-1\"")),
                "{href}"
            );
        }
        assert!(!html.contains("/v/nowhere"));
        assert!(html.contains("3 places drawn"));
        assert!(html.contains("1 row has no coordinates"));
        assert!(html.contains("aria-hidden=\"true\""));
        assert!(html.contains("href=\"#t\""));
        assert!(!html.contains("<image"), "no tiles unless configured");
        // Every drawn coordinate is inside the viewport.
        for cap in html.split(" cx=\"").skip(1) {
            let x: f64 = cap.split('"').next().unwrap().parse().unwrap();
            assert!((0.0..=WIDTH).contains(&x), "{x}");
        }
    }

    #[test]
    fn configured_tiles_are_drawn_bounded_and_attributed() {
        let t = Tiles::parse(
            br#"{"template": "/tiles/{z}/{x}/{y}.png", "attribution": "Test <tiles>"}"#,
        )
        .unwrap();
        let places = [
            place("A", "/a", "geo:48.2,16.37"),
            place("B", "/b", "geo:47.07,15.44"),
        ];
        let html = figure("Places", &places, Some(Ok(t)), "t");
        let tiles = html
            .matches("<image class=\"ui-map-tile\" href=\"/tiles/")
            .count();
        assert!((1..=MAX_TILES).contains(&tiles), "{tiles}");
        assert!(html.contains("Base map: Test &lt;tiles&gt;."));
        let refused = figure("Places", &places, Some(Err("bad".into())), "t");
        assert!(!refused.contains("<image") && refused.contains("No base map: bad."));
    }

    #[test]
    fn labels_and_hrefs_are_escaped() {
        let html = figure(
            "<b>",
            &[place("<script>", "/x?a=1&b=\"2\"", "geo:0,0")],
            None,
            "t",
        );
        assert!(!html.contains("<script>") && !html.contains("<b>"));
        assert!(html.contains("href=\"/x?a=1&amp;b=&quot;2&quot;\""));
    }

    #[test]
    fn past_its_vertex_bound_the_rest_are_in_the_table_only() {
        let ring = vec!["1 1"; MAX_VERTICES];
        let big = format!("LINESTRING({})", ring.join(", "));
        let html = figure(
            "P",
            &[place("Big", "/b", &big), place("A", "/a", "geo:1,1")],
            None,
            "t",
        );
        assert!(html.contains("1 place drawn"));
        assert!(html.contains("1 more past the map's"));
    }

    #[test]
    fn a_multibyte_value_is_refused_never_a_panic() {
        for text in ["aé€x", "é€", "geé:1,2", "€€"] {
            assert!(parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_javascript_href_never_reaches_the_map() {
        for bad in [
            "javascript:alert(1)",
            " JavaScript:alert(1)",
            "data:text/html,x",
            "//evil.example/",
        ] {
            let html = figure("P", &[place("A", bad, "geo:1,1")], None, "t");
            assert!(!html.to_ascii_lowercase().contains("javascript:"), "{html}");
            assert!(!html.contains("<a class=\"ui-map-place\""), "{html}");
            assert!(
                html.contains("<g class=\"ui-map-place\"><title>A</title><circle"),
                "{html}"
            );
        }
    }

    #[test]
    fn a_geometry_past_64_kib_is_refused_in_words() {
        let big = format!("LINESTRING({})", vec!["1 1"; 65 * 1024 / 4].join(","));
        assert!(big.len() > MAX_GEOMETRY_BYTES);
        let why = parse(&big).unwrap_err();
        assert!(why.contains("longer than 65536 bytes"), "{why}");
    }

    #[test]
    fn a_run_of_parentheses_is_refused_in_words() {
        for kind in ["POLYGON", "MULTIPOLYGON", "POINT", "LINESTRING"] {
            let deep = format!("{kind}{}", "(".repeat(10_000));
            let why = parse(&deep).unwrap_err();
            assert!(
                why.starts_with("its WKT") || why.starts_with("a WKT"),
                "{kind}: {why}"
            );
        }
        let why = parse(&"(".repeat(10_000)).unwrap_err();
        assert!(why.contains("not a geo: URI"), "{why}");
    }
}
