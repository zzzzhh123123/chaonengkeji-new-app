use tao::{
    event::{Event, StartCause, WindowEvent},
    event_loop::{ControlFlow, EventLoop, EventLoopWindowTarget},
    window::{Window, WindowBuilder},
};
use wry::{WebView, WebViewBuilder};

const HOME_URL: &str = "https://gorgeous-nasturtium-6b690c.netlify.app/editor-center.html";

#[cfg(target_os = "android")]
fn init_logging() {
    android_logger::init_once(
        android_logger::Config::default()
            .with_max_level(log::LevelFilter::Info)
            .with_tag("Chaonengkeji"),
    );
}

#[cfg(not(target_os = "android"))]
fn init_logging() {
    let _ = env_logger::try_init();
}

pub fn run() {
    init_logging();

    let event_loop = EventLoop::new();
    let mut window: Option<Window> = None;
    let mut webview: Option<WebView> = None;

    event_loop.run(move |event, event_loop, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::NewEvents(StartCause::Init) => {
                let app_window = build_window(event_loop)
                    .expect("无法创建超能科技应用窗口");
                let app_webview = build_webview(&app_window)
                    .expect("无法创建超能科技网页视图");

                window = Some(app_window);
                webview = Some(app_webview);
            }
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                webview.take();
                window.take();
                *control_flow = ControlFlow::Exit;
            }
            _ => {}
        }
    });
}

fn build_window(event_loop: &EventLoopWindowTarget<()>) -> anyhow::Result<Window> {
    let window = WindowBuilder::new()
        .with_title("超能科技")
        .with_inner_size(tao::dpi::LogicalSize::new(1180.0, 820.0))
        .with_min_inner_size(tao::dpi::LogicalSize::new(360.0, 600.0))
        .build(event_loop)?;
    Ok(window)
}

fn build_webview(window: &Window) -> anyhow::Result<WebView> {
    let webview = WebViewBuilder::new()
        .with_url(HOME_URL)
        .with_navigation_handler(|url| {
            // Keep normal website navigation inside the application.
            // Reject custom schemes such as intent:, file:, and javascript:.
            url.starts_with("https://") || url.starts_with("http://")
        })
        .with_devtools(cfg!(debug_assertions))
        .build(window)?;

    Ok(webview)
}

#[cfg(target_os = "android")]
fn stop_unwind<F: FnOnce() -> T, T>(f: F) -> T {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(value) => value,
        Err(error) => {
            eprintln!("Rust app panicked: {error:?}");
            std::process::abort()
        }
    }
}

#[cfg(target_os = "android")]
fn _start_app() {
    stop_unwind(run);
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
#[inline(never)]
pub extern "C" fn start_app() {
    tao::android_binding!(
        com_chaonengkeji,
        chaonengkeji_native,
        Rust,
        wry::android_setup,
        _start_app
    );
    wry::android_binding!(com_chaonengkeji, chaonengkeji_native);
}
