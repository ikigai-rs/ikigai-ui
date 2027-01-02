//! The same public example screen for the demo door and browser checks.
use ikigai_core::{Description, Error, FnEndpoint, Invocation, ReprType, Representation, Verb};
use ikigai_ui::{
    model::{Node, Value, MEDIA_TYPE},
    text_diff,
};

pub const PAGE: (&str, &str) = ("text-diff", "Document comparison");
pub const SCREEN: &str = "urn:iki:ui:screen:name:text-diff";

pub fn endpoint() -> FnEndpoint {
    FnEndpoint::new("uidemo-comparison-screen", |_: &Invocation<'_>| {
        let same = concat!(
            "  \tLocation: North Pier\n",
            "  \tRoute: /observations/coast/north-pier/weather-station/readings/hourly\n",
            "  \tUnits: metric\n",
            "  \tTime zone: UTC\n",
            "  \tSensor height: 10 m\n",
            "  \tWind speed: 12 km/h\n",
            "  \tWind direction: west\n",
            "  \tVisibility: 8 km\n",
            "  \tTemperature: 14 °C\n",
            "  \tPressure: 1015 hPa\n",
        );
        let comparison = text_diff::compare(
            &format!("Morning report\n{same}\t<draft>\n"),
            &format!("Afternoon report\n{same}\t<approved>"),
        )
        .map_err(|e| Error::Endpoint(e.to_string()))?;
        let screen = Node {
            kind: "group".into(),
            properties: [("label".into(), Value::Text(PAGE.1.into()))].into(),
            children: comparison.nodes(),
            hint: Default::default(),
            replacement: None,
        };
        Ok(Representation::new(
            ReprType::new(MEDIA_TYPE),
            serde_json::to_vec(&screen).map_err(|e| Error::Endpoint(e.to_string()))?,
        )
        .cacheable())
    })
    .with_description(
        Description::new("uidemo-comparison-screen")
            .title(PAGE.1)
            .summary("Compare two sample documents line by line.")
            .verb(Verb::Source)
            .output(MEDIA_TYPE),
    )
}
