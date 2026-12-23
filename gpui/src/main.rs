//! The demo host's native companion: one shared Store, a web door and GPUI windows, on macOS,
//! Linux and FreeBSD (Wayland or X11) and Windows.
#[cfg(any(
    target_os = "macos",
    target_os = "linux",
    target_os = "freebsd",
    target_os = "windows"
))]
fn main() {
    use gpui::{px, size, App, AppContext, Application, Bounds, WindowBounds, WindowOptions};
    use ikigai_core::{Capability, Fallback, Scope};
    use ikigai_ui_gpui::{descriptor_space, native::Screen, theme::Theme, worker::Worker};
    use std::sync::Arc;

    ikigai_ui_gpui::native::require_window_platform(
        "cargo run -p ikigai-ui-gpui --features wayland,x11 --bin ikigai-ui-demo-native",
    );
    // The ui-config flags (ledger #5204): `--config-default`, `--config-switch` and
    // `--config-file`, as the HTML demo takes them, and `--config=NAME`, which opens this
    // window set in that config (its entry screen, `home`, first).
    let (policy, args) =
        ikigai_ui_demo::policy_from_args(std::env::args().skip(1)).unwrap_or_else(|e| {
            eprintln!("{e}");
            std::process::exit(2)
        });
    let mut args = args;
    let chosen = args
        .iter()
        .position(|a| a.starts_with("--config="))
        .map(|at| args.remove(at)["--config=".len()..].to_string());
    let host = ikigai_ui_demo::Host::new(policy).unwrap_or_else(|e| {
        eprintln!("{}", e.0);
        std::process::exit(2)
    });
    let store = ikigai_ui_demo::Store::default();
    let root = Arc::new(Fallback::new(vec![
        Arc::new(descriptor_space()),
        ikigai_ui_demo::root_with(store, &host),
    ]));
    let kernel = Arc::new(ikigai_ui_demo::kernel(root));
    let web_kernel = kernel.clone();
    let web_policy = host.configs.policy().clone();
    // `--size=WxH` (logical points, anywhere in the arguments) sets every window's size; the
    // screenshot script uses it so a capture is the same shape on every machine.
    let mut window_size = (820.0_f32, 760.0_f32);
    if let Some(at) = args.iter().position(|a| a.starts_with("--size=")) {
        let flag = args.remove(at);
        window_size = flag["--size=".len()..]
            .split_once('x')
            .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
            .filter(|&(w, h): &(f32, f32)| w >= 200.0 && h >= 200.0)
            .unwrap_or_else(|| {
                eprintln!("{flag}: expected --size=WIDTHxHEIGHT in points, each at least 200");
                std::process::exit(2)
            });
    }
    let addr = args
        .first()
        .cloned()
        .unwrap_or_else(|| "127.0.0.1:8080".into());
    // The second argument is a theme, as the HTML chooser names them; `auto` by default.
    let theme = match args.get(1).cloned() {
        None => Theme::Auto,
        Some(name) => Theme::parse(&name).unwrap_or_else(|| {
            eprintln!(
                "unknown theme {name}: expected one of {:?}",
                ikigai_ui::THEMES
            );
            std::process::exit(2)
        }),
    };
    // Optional screen names after the address and theme let the same native host open
    // a lensed demo directly; the three familiar windows remain the default.
    let mut screens: Vec<String> = args.iter().skip(2).cloned().collect();
    if screens.is_empty() {
        screens = ["gallery", "elements", "contact"]
            .map(String::from)
            .to_vec();
        if chosen.is_some() {
            screens.insert(0, "home".into());
        }
    }
    // The choice is a request's explicit value in an UNNAMED space, never in a space's name;
    // one the host does not offer (switching off, or not shipped) stops the window at start.
    let scope = match &chosen {
        Some(config) => host.configs.request_scope(config).unwrap_or_else(|e| {
            eprintln!("--config: {}", e.0);
            std::process::exit(2)
        }),
        None => Scope::empty(),
    };
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("web runtime");
        runtime.block_on(async move {
            match tokio::net::TcpListener::bind(&addr).await {
                Ok(listener) => {
                    eprintln!("HTML demo: http://{}", listener.local_addr().unwrap());
                    if let Err(error) = ikigai_web::serve_with_listener(
                        web_kernel,
                        ikigai_ui_demo::cap(),
                        listener,
                        ikigai_ui_demo::door_with(&web_policy),
                    )
                    .await
                    {
                        eprintln!("HTML door: {error}");
                    }
                }
                Err(error) => eprintln!("HTML door: {error}"),
            }
        });
    });
    let capability = Capability::root().attenuate([ikigai_ui_demo::CONTACT_WRITE]);
    let worker = Worker::new(kernel, capability, scope);
    Application::new().run(move |cx: &mut App| {
        for screen in screens {
            let worker = worker.clone();
            let bounds = Bounds::centered(None, size(px(window_size.0), px(window_size.1)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                move |window, cx| cx.new(|cx| Screen::new(worker, &screen, theme, window, cx)),
            )
            .expect("native demo window");
        }
        cx.activate(true);
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
    });
}

#[cfg(not(any(
    target_os = "macos",
    target_os = "linux",
    target_os = "freebsd",
    target_os = "windows"
)))]
fn main() {
    eprintln!("GPUI has no window platform here. The snapshot worker is portable.");
    std::process::exit(1);
}
