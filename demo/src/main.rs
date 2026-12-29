//! `cargo run -p ikigai-ui-demo [addr] [ui-config options]`: serve the demo on `addr` (default
//! 127.0.0.1:8080). The ui-config options (`--help` names all five) mirror the host's
//! configuration keys `ui.config.default` and `ui.config.switch` (ledger #5204), list the configs
//! that can be chosen here (`--config-list`), and open one run in a config (`--config NAME`);
//! with none, the host behaves as before ui-configs.

const WHO: &str = "ikigai-ui demo";

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let command = ikigai_ui_demo::command_from_args(std::env::args().skip(1)).unwrap_or_else(|e| {
        eprintln!("{WHO}: {e}");
        std::process::exit(2)
    });
    if command.help {
        print!(
            "Usage: ikigai-ui-demo [ADDR] [OPTIONS]\n\n\
             Serve the demo on ADDR (default 127.0.0.1:8080).\n\n\
             {}{}  --help                    print this text and exit\n",
            ikigai_ui_demo::CONFIG_OPTIONS,
            ikigai_ui_demo::PERSON_OPTIONS
        );
        return Ok(());
    }
    // An operator-named default, or a selection, that is not available stops the host at
    // start, in words; the sentence lists the configs that are.
    let host = command.host().unwrap_or_else(|e| {
        eprintln!("{WHO}: {e}");
        std::process::exit(2)
    });
    if command.list {
        std::process::exit(ikigai_ui_demo::run_list(WHO, &host).await);
    }
    let addr = command
        .rest
        .first()
        .cloned()
        .unwrap_or_else(|| "127.0.0.1:8080".to_string());
    // The person step is a demonstration whose cookie is a bearer value: a host bound to any
    // address but loopback refuses to start with it, and says why, before it binds.
    if host.people.is_some() {
        let resolved = tokio::net::lookup_host(&addr).await?.collect::<Vec<_>>();
        if let Some(e) = resolved
            .iter()
            .find_map(|a| ikigai_ui_demo::people::refuse_unless_loopback(*a).err())
        {
            eprintln!("{WHO}: {e}");
            std::process::exit(2)
        }
    }
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!(
        "ikigai-ui demo on http://{}/ (the gallery, /page/elements, /page/contact, /page/support)",
        listener.local_addr()?
    );
    if let Err(e) = ikigai_ui_demo::serve_with(listener, Default::default(), host).await {
        eprintln!("{WHO}: {e}");
        std::process::exit(2)
    }
    Ok(())
}
