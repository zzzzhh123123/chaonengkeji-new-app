mod api;
mod models;

slint::include_modules!();

fn run_app() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;

    let refresh_handle = ui.as_weak();
    ui.on_refresh_requested(move || {
        refresh_monthly_results(refresh_handle.clone());
    });

    let feedback_handle = ui.as_weak();
    ui.on_feedback_submitted(move |subject, message| {
        let weak = feedback_handle.clone();
        let subject = subject.to_string();
        let message = message.to_string();

        if subject.trim().chars().count() < 2 || message.trim().chars().count() < 10 {
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(window) = weak.upgrade() {
                    window.set_feedback_status("请填写至少 2 个字符的主题和至少 10 个字符的内容。".into());
                }
            });
            return;
        }

        std::thread::spawn(move || {
            let result = api::ApiClient::new()
                .and_then(|client| client.submit_feedback(&subject, &message));

            let _ = slint::invoke_from_event_loop(move || {
                if let Some(window) = weak.upgrade() {
                    match result {
                        Ok(message) => window.set_feedback_status(message.into()),
                        Err(error) => window.set_feedback_status(format!("提交失败：{error}").into()),
                    }
                }
            });
        });
    });

    refresh_monthly_results(ui.as_weak());
    ui.run()
}

fn refresh_monthly_results(weak: slint::Weak<MainWindow>) {
    if let Some(window) = weak.upgrade() {
        window.set_connection_status("正在连接超能科技云端…".into());
    }

    std::thread::spawn(move || {
        let result = api::ApiClient::new()
            .and_then(|client| client.get_monthly_results());

        let _ = slint::invoke_from_event_loop(move || {
            if let Some(window) = weak.upgrade() {
                match result {
                    Ok(response) => {
                        let count = response.items.len() as i32;
                        let summary = if response.items.is_empty() {
                            "目前没有公开的投稿记录。".to_string()
                        } else {
                            response.items
                                .iter()
                                .take(12)
                                .map(|item| {
                                    let date = item.publish_date.as_deref().unwrap_or("日期待定");
                                    format!("{}  ·  {}  ·  {}", date, item.title, item.status)
                                })
                                .collect::<Vec<_>>()
                                .join("\n")
                        };

                        window.set_connection_status("云端连接正常".into());
                        window.set_monthly_count(count);
                        window.set_monthly_summary(summary.into());
                    }
                    Err(error) => {
                        window.set_connection_status(format!("云端连接失败：{error}").into());
                        window.set_monthly_summary("暂时无法读取投稿记录。请检查网络后重试。".into());
                    }
                }
            }
        });
    });
}

#[cfg(not(target_os = "android"))]
pub fn run_desktop() -> Result<(), slint::PlatformError> {
    run_app()
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    slint::android::init(app).expect("Failed to initialize Slint Android backend");

    if let Err(error) = run_app() {
        eprintln!("超能科技 Android 客户端启动失败：{error}");
    }
}
