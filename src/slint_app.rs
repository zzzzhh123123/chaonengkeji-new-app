use std::{cell::RefCell, thread_local};

use slint::winit_030::{
    invoke_from_active_event_loop,
    winit::{
        dpi::LogicalSize,
        window::{Window, WindowLevel},
    },
};
use wry::WebViewBuilder;

slint::include_modules!();

const WEBSITE_URL: &str = "https://chaonengkeji.netlify.app/index.html";

thread_local! {
    // Wry and Winit windows are UI-thread objects and must remain on the event-loop thread.
    static WEBSITE_WINDOW: RefCell<Option<(Window, wry::WebView)>> = const { RefCell::new(None) };
}

pub fn run() {
    let app = MainWindow::new().expect("无法创建超能科技原生界面");

    app.on_website_requested(|| {
        if let Err(error) = invoke_from_active_event_loop(|event_loop| {
            let mut attributes = Window::default_attributes()
                .with_title("超能科技 - 网站显示")
                .with_inner_size(LogicalSize::new(1180.0, 820.0))
                .with_min_inner_size(LogicalSize::new(720.0, 520.0))
                .with_window_level(WindowLevel::Normal);

            // Each click opens a fresh website window; closing it returns to the Slint workspace.
            attributes.visible = true;
            let window = match event_loop.create_window(attributes) {
                Ok(window) => window,
                Err(error) => {
                    eprintln!("无法创建网站显示窗口：{error}");
                    return;
                }
            };

            let webview = match WebViewBuilder::new()
                .with_url(WEBSITE_URL)
                .with_navigation_handler(|url| {
                    url.starts_with("https://") || url.starts_with("http://")
                })
                .with_devtools(cfg!(debug_assertions))
                .build(&window)
            {
                Ok(webview) => webview,
                Err(error) => {
                    eprintln!("无法创建内置网页视图：{error}");
                    return;
                }
            };

            WEBSITE_WINDOW.with(|slot| {
                *slot.borrow_mut() = Some((window, webview));
            });
        }) {
            eprintln!("无法请求创建网站显示窗口：{error}");
        }
    });

    app.run().expect("超能科技原生界面运行失败");
}
