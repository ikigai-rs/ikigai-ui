//! `cargo run -p ikigai-ui-demo [addr] [--config-file PATH] [--config-default NAME]
//! [--config-switch off|shipped]`: serve the demo on `addr` (default 127.0.0.1:8080). The
//! ui-config flags mirror the host's configuration keys `ui.config.default` and
//! `ui.config.switch` (ledger #5204); with none, the host behaves as before ui-configs.

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let (policy, rest) =
        ikigai_ui_demo::policy_from_args(std::env::args().skip(1)).unwrap_or_else(|e| {
            eprintln!("ikigai-ui demo: {e}");
            std::process::exit(2)
        });
    // An operator-named default that does not load stops the host at start, in words.
    let host = ikigai_ui_demo::Host::new(policy).unwrap_or_else(|e| {
        eprintln!("ikigai-ui demo: {}", e.0);
        std::process::exit(2)
    });
    let addr = rest
        .first()
        .cloned()
        .unwrap_or_else(|| "127.0.0.1:8080".to_string());
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!(
        "ikigai-ui demo on http://{}/ (the gallery, /page/elements, /page/contact, /page/support)",
        listener.local_addr()?
    );
    if let Err(e) = ikigai_ui_demo::serve_with(listener, Default::default(), host).await {
        eprintln!("ikigai-ui demo: {e}");
        std::process::exit(2)
    }
    Ok(())
}
