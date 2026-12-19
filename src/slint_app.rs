use std::{
    cell::RefCell,
    fs,
    path::PathBuf,
    rc::Rc,
    sync::{Arc, Mutex},
    thread_local,
};

use slint::winit_030::{
    invoke_from_active_event_loop,
    winit::{
        dpi::LogicalSize,
        raw_window_handle::{HasWindowHandle, RawWindowHandle},
        window::{Window, WindowLevel},
    },
};
use wry::WebViewBuilder;

use crate::{
    api::ApiClient,
    models::{MonthlyArticleSummary, ReviewQueueItem},
};

slint::include_modules!();

const WEBSITE_URL: &str = "https://chaonengkeji.netlify.app/index.html";

// A visible in-page close control is provided because secondary Winit windows
// are not automatically destroyed by Slint's primary-window event loop.
const CLOSE_BUTTON_SCRIPT: &str = r#"(() => {
    const installCloseButton = () => {
        if (document.getElementById("chaonengkeji-native-close")) return;
        const button = document.createElement("button");
        button.id = "chaonengkeji-native-close";
        button.type = "button";
        button.textContent = "关闭网站窗口";
        button.setAttribute("aria-label", "关闭网站窗口并返回桌面客户端");
        button.style.cssText = "position:fixed;top:12px;right:12px;z-index:2147483647;padding:9px 15px;border:0;border-radius:9px;background:#14243a;color:#ffffff;font:600 13px sans-serif;box-shadow:0 2px 10px rgba(0,0,0,.25);cursor:pointer";
        button.addEventListener("click", () => window.ipc.postMessage("close-window"));
        document.documentElement.appendChild(button);
    };
    if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", installCloseButton, { once: true });
    } else {
        installCloseButton();
    }
})();"#;

// Intercept the native title-bar close command for the secondary WebView window.
 // Slint owns the Winit event loop, so this window does not receive an application-level
 // CloseRequested handler. Hiding it keeps the WebView alive and allows reopening it.
#[cfg(target_os = "windows")]
unsafe extern "system" fn website_window_subclass(
    hwnd: windows_sys::Win32::Foundation::HWND,
    message: u32,
    _wparam: windows_sys::Win32::Foundation::WPARAM,
    _lparam: windows_sys::Win32::Foundation::LPARAM,
    _subclass_id: usize,
    _reference_data: usize,
) -> windows_sys::Win32::Foundation::LRESULT {
    if message == windows_sys::Win32::UI::WindowsAndMessaging::WM_CLOSE {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE,
            );
        }
        return 0;
    }

    unsafe {
        windows_sys::Win32::UI::Shell::DefSubclassProc(
            hwnd,
            message,
            _wparam,
            _lparam,
        )
    }
}

thread_local! {
    // Wry and Winit windows are UI-thread objects and must remain on the event-loop thread.
    static WEBSITE_WINDOW: RefCell<Option<(Arc<Window>, wry::WebView)>> = const { RefCell::new(None) };
}

#[derive(serde::Deserialize, serde::Serialize, Default)]
struct SubmissionDraft {
    title: String,
    author: String,
    publish_date: String,
    body: String,
}

#[derive(serde::Deserialize, serde::Serialize)]
struct AppSettings {
    dark_theme: bool,
    auto_refresh: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self { dark_theme: true, auto_refresh: true }
    }
}

fn submission_draft_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|base| base.join("Chaonengkeji").join("submission-draft.json"))
}

fn load_submission_draft() -> SubmissionDraft {
    submission_draft_path()
        .and_then(|path| fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<SubmissionDraft>(&bytes).ok())
        .unwrap_or_default()
}

fn save_submission_draft(draft: &SubmissionDraft) -> Result<(), String> {
    let path = submission_draft_path()
        .ok_or_else(|| "无法定位 Windows 用户配置目录。".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("无法创建草稿目录：{error}"))?;
    }
    let contents = serde_json::to_vec(draft)
        .map_err(|error| format!("无法序列化草稿：{error}"))?;
    fs::write(path, contents).map_err(|error| format!("无法保存草稿：{error}"))
}

fn clear_submission_draft() -> Result<(), String> {
    if let Some(path) = submission_draft_path() {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("无法清理已提交草稿：{error}")),
        }
    }
    Ok(())
}

fn settings_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .map(|base| base.join("Chaonengkeji").join("settings.json"))
}

fn load_settings() -> AppSettings {
    settings_path()
        .and_then(|path| fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<AppSettings>(&bytes).ok())
        .unwrap_or_default()
}

fn save_settings(settings: &AppSettings) -> Result<(), String> {
    let path = settings_path().ok_or_else(|| "无法定位 Windows 用户配置目录。".to_string())?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| format!("无法创建设置目录：{error}"))?;
    }
    let contents = serde_json::to_vec_pretty(settings)
        .map_err(|error| format!("无法序列化设置：{error}"))?;
    fs::write(path, contents).map_err(|error| format!("无法保存设置：{error}"))
}

fn format_monthly_content(blocks: &[serde_json::Value]) -> String {
    let mut sections = Vec::new();

    for block in blocks {
        let kind = block.get("type").and_then(serde_json::Value::as_str).unwrap_or("paragraph");
        let text = block.get("text").and_then(serde_json::Value::as_str).unwrap_or("").trim();

        let rendered = match kind {
            "heading" if !text.is_empty() => format!("【{}】", text),
            "quote" if !text.is_empty() => text
                .lines()
                .map(|line| format!("“{}”", line.trim()))
                .collect::<Vec<_>>()
                .join("\n"),
            "list" if !text.is_empty() => text
                .lines()
                .filter(|line| !line.trim().is_empty())
                .map(|line| format!("• {}", line.trim().trim_start_matches(|ch| ch == '-' || ch == '•' || ch == '*' || ch == ' ')))
                .collect::<Vec<_>>()
                .join("\n"),
            "chart" => {
                let title = block.get("title").and_then(serde_json::Value::as_str).unwrap_or("图表");
                let labels = block.get("labels").and_then(serde_json::Value::as_array);
                let values = block.get("values").and_then(serde_json::Value::as_array);
                let rows = match (labels, values) {
                    (Some(labels), Some(values)) => labels.iter().zip(values.iter())
                        .map(|(label, value)| format!(
                            "{}：{}",
                            label.as_str().map(str::to_owned).unwrap_or_else(|| label.to_string()),
                            value.as_str().map(str::to_owned).unwrap_or_else(|| value.to_string())
                        ))
                        .collect::<Vec<_>>()
                        .join("\n"),
                    _ => String::new(),
                };
                if rows.is_empty() { format!("【图表】{}", title) } else { format!("【图表】{}\n{}", title, rows) }
            }
            "image" => {
                let description = block.get("caption").and_then(serde_json::Value::as_str)
                    .filter(|value| !value.trim().is_empty())
                    .or_else(|| block.get("alt").and_then(serde_json::Value::as_str))
                    .unwrap_or("文章配图");
                format!("【图片：{}】（原生阅读页暂不支持显示图片）", description)
            }
            _ => text.to_string(),
        };

        if !rendered.trim().is_empty() {
            sections.push(rendered);
        }
    }

    if sections.is_empty() {
        "这篇文章暂时没有可显示的正文内容。".to_string()
    } else {
        sections.join("\n\n")
    }
}

pub fn run() {
    let app = MainWindow::new().expect("无法创建超能科技原生界面");
    let settings = load_settings();
    let submission_draft = load_submission_draft();
    let has_saved_draft = !submission_draft.title.is_empty()
        || !submission_draft.author.is_empty()
        || !submission_draft.publish_date.is_empty()
        || !submission_draft.body.is_empty();
    app.set_dark_theme(settings.dark_theme);
    app.set_auto_refresh(settings.auto_refresh);
    if has_saved_draft {
        app.set_submission_status("已恢复上次自动保存的本地草稿。".into());
    }
    app.set_submission_title(submission_draft.title.into());
    app.set_submission_author(submission_draft.author.into());
    app.set_submission_date(submission_draft.publish_date.into());
    app.set_submission_body(submission_draft.body.into());
    let admin_token: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let submission_in_progress = Arc::new(Mutex::new(false));

    // Public monthly articles and submission status.
    {
        let weak = app.as_weak();
        app.on_refresh_requested(move || {
            let weak = weak.clone();
            std::thread::spawn(move || {
                // Fetch independent public endpoints concurrently so a slow endpoint
                // does not make the whole first refresh wait behind the other one.
                let articles_job = std::thread::spawn(|| {
                    ApiClient::new().and_then(|api| api.get_public_monthly())
                });
                let submissions_job = std::thread::spawn(|| {
                    ApiClient::new().and_then(|api| api.get_monthly_results())
                });
                let articles = articles_job.join()
                    .unwrap_or_else(|_| Err("月刊目录请求线程异常退出。".to_string()));
                let submissions = submissions_job.join()
                    .unwrap_or_else(|_| Err("投稿公示请求线程异常退出。".to_string()));
                let result = match (articles, submissions) {
                    (Ok(articles), Ok(submissions)) => Ok((articles.items, submissions.items)),
                    (Err(error), _) | (_, Err(error)) => Err(error),
                };

                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        match result {
                            Ok((articles, submissions)) => {
                                app.set_monthly_count(articles.len() as i32);
                                app.set_monthly_items(Rc::new(slint::VecModel::from(to_monthly_items(articles))).into());
                                let summary = if submissions.is_empty() {
                                    "目前没有可公示的投稿记录。".to_string()
                                } else {
                                    submissions.iter().map(|item| {
                                        let date = item.publish_date.as_deref().unwrap_or("日期待定");
                                        let reason = item.rejection_reason.as_deref().unwrap_or("");
                                        if reason.is_empty() {
                                            format!("{}｜{}｜{}", item.title, date, item.status)
                                        } else {
                                            format!("{}｜{}｜{}｜原因：{}", item.title, date, item.status, reason)
                                        }
                                    }).collect::<Vec<_>>().join("\n")
                                };
                                app.set_monthly_summary(summary.into());
                                app.set_connection_status("云端连接正常".into());
                            }
                            Err(error) => {
                                app.set_connection_status(format!("云端连接失败：{error}").into());
                                app.set_monthly_summary(format!("投稿公示读取失败：{error}").into());
                            }
                        }
                    }
                });
            });
        });
    }

    // Read a published article.
    {
        let weak = app.as_weak();
        app.on_monthly_item_selected(move |id| {
            let weak = weak.clone();
            let id = id.to_string();
            std::thread::spawn(move || {
                let result = ApiClient::new().and_then(|api| {
                    api.get_public_monthly_article(&id)
                });
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        match result {
                            Ok(Some(article)) => {
                                app.set_monthly_detail_title(article.title.into());
                                app.set_monthly_detail_body(
                                    format_monthly_content(&article.content).into()
                                );
                            }
                            Ok(None) => {
                                app.set_monthly_detail_title("文章不存在或尚未刊载".into());
                                app.set_monthly_detail_body("请刷新月刊目录后重试。".into());
                            }
                            Err(error) => {
                                app.set_monthly_detail_title("读取文章失败".into());
                                app.set_monthly_detail_body(error.into());
                            }
                        }
                    }
                });
            });
        });
    }

    // Admin authentication.
    {
        let weak = app.as_weak();
        let token = admin_token.clone();
        app.on_admin_login(move |email, password| {
            let weak = weak.clone();
            let token = token.clone();
            let email = email.to_string();
            let password = password.to_string();
            std::thread::spawn(move || {
                let result = ApiClient::new().and_then(|api| api.login_admin(&email, &password));
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        match result {
                            Ok(access_token) => {
                                if let Ok(mut slot) = token.lock() {
                                    *slot = Some(access_token);
                                }
                                app.set_admin_authenticated(true);
                                app.set_review_status("管理员登录成功，请刷新审核列表。".into());
                            }
                            Err(error) => {
                                app.set_admin_authenticated(false);
                                app.set_review_status(format!("登录失败：{error}").into());
                            }
                        }
                    }
                });
            });
        });
    }

    // Refresh review queue.
    {
        let weak = app.as_weak();
        let token = admin_token.clone();
        app.on_refresh_review_requested(move || {
            let weak = weak.clone();
            let access_token = token.lock().ok().and_then(|slot| slot.clone());
            std::thread::spawn(move || {
                let result = match access_token {
                    Some(access_token) => ApiClient::new()
                        .and_then(|api| api.get_review_queue(&access_token)),
                    None => Err("管理员登录状态已失效，请重新登录。".to_string()),
                };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        match result {
                            Ok(queue) => {
                                app.set_review_items(Rc::new(slint::VecModel::from(to_review_items(queue.items))).into());
                                app.set_review_status("审核列表已更新。".into());
                            }
                            Err(error) => app.set_review_status(format!("读取审核列表失败：{error}").into()),
                        }
                    }
                });
            });
        });
    }

    // Read a submission for review.
    {
        let weak = app.as_weak();
        let token = admin_token.clone();
        app.on_review_item_selected(move |id| {
            let weak = weak.clone();
            let id = id.to_string();
            let access_token = token.lock().ok().and_then(|slot| slot.clone());
            std::thread::spawn(move || {
                let result = match access_token {
                    Some(access_token) => ApiClient::new()
                        .and_then(|api| api.get_review_submission(&access_token, &id)),
                    None => Err("请先登录管理员账号。".to_string()),
                };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        match result {
                            Ok(Some(item)) => {
                                app.set_selected_review_id(item.id.into());
                                app.set_review_detail_title(item.title.into());
                                app.set_review_detail_body(
                                    format_monthly_content(&item.content).into()
                                );
                                app.set_rejection_reason(item.rejection_reason.unwrap_or_default().into());
                            }
                            Ok(None) => app.set_review_status("未找到这条投稿。".into()),
                            Err(error) => app.set_review_status(format!("读取投稿失败：{error}").into()),
                        }
                    }
                });
            });
        });
    }

    // Approve or reject a submission.
    {
        let weak = app.as_weak();
        let token = admin_token.clone();
        app.on_review_decision(move |id, decision, reason| {
            let weak = weak.clone();
            let id = id.to_string();
            let decision = decision.to_string();
            let reason = reason.to_string();
            let access_token = token.lock().ok().and_then(|slot| slot.clone());
            std::thread::spawn(move || {
                let result = match access_token {
                    Some(access_token) => ApiClient::new().and_then(|api| {
                        api.decide_review(&access_token, &id, &decision, &reason)?;
                        api.get_review_queue(&access_token)
                    }),
                    None => Err("请先登录管理员账号。".to_string()),
                };
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        match result {
                            Ok(queue) => {
                                app.set_review_items(Rc::new(slint::VecModel::from(to_review_items(queue.items))).into());
                                app.set_selected_review_id("".into());
                                app.set_review_detail_title("".into());
                                app.set_review_detail_body("".into());
                                app.set_review_status("审核操作已完成，列表已刷新。".into());
                            }
                            Err(error) => app.set_review_status(format!("审核操作失败：{error}").into()),
                        }
                    }
                });
            });
        });
    }

    // Logout clears the token from memory.
    {
        let weak = app.as_weak();
        let token = admin_token.clone();
        app.on_admin_logout(move || {
            if let Ok(mut slot) = token.lock() {
                *slot = None;
            }
            if let Some(app) = weak.upgrade() {
                app.set_admin_authenticated(false);
                app.set_review_items(Rc::new(slint::VecModel::from(Vec::<ReviewListItem>::new())).into());
                app.set_selected_review_id("".into());
                app.set_review_status("请使用管理员账号登录。".into());
            }
        });
    }

    // Feedback is sent through the existing Netlify Function.
    {
        let weak = app.as_weak();
        app.on_feedback_submitted(move |subject, message| {
            let weak = weak.clone();
            let subject = subject.to_string();
            let message = message.to_string();
            std::thread::spawn(move || {
                let result = ApiClient::new().and_then(|api| api.submit_feedback(&subject, &message));
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        match result {
                            Ok(message) => app.set_feedback_status(message.into()),
                            Err(error) => app.set_feedback_status(format!("提交失败：{error}").into()),
                        }
                    }
                });
            });
        });
    }

    // Auto-save the native submission draft to the current Windows user profile.
    {
        let weak = app.as_weak();
        app.on_submission_draft_changed(move |title, author, publish_date, body| {
            let draft = SubmissionDraft {
                title: title.to_string(),
                author: author.to_string(),
                publish_date: publish_date.to_string(),
                body: body.to_string(),
            };
            let status = match save_submission_draft(&draft) {
                Ok(()) => "草稿已自动保存到本机。".to_string(),
                Err(error) => format!("自动保存失败：{error}"),
            };
            if let Some(app) = weak.upgrade() {
                app.set_submission_status(status.into());
            }
        });
    }

    // Submit the article to the existing public Netlify monthly-submit function.
    {
        let weak = app.as_weak();
        let in_progress = submission_in_progress.clone();
        app.on_submission_requested(move |title, author, publish_date, body| {
            let weak = weak.clone();
            let in_progress = in_progress.clone();
            if let Some(app) = weak.upgrade() {
                if let Ok(mut active) = in_progress.lock() {
                    if *active {
                        app.set_submission_status("投稿正在提交，请勿重复点击。".into());
                        return;
                    }
                    *active = true;
                }
                app.set_submission_status("正在提交投稿，请稍候……".into());
            }
            let title = title.to_string();
            let author = author.to_string();
            let publish_date = publish_date.to_string();
            let body = body.to_string();
            std::thread::spawn(move || {
                let result = ApiClient::new().and_then(|api| {
                    api.submit_monthly(&title, &author, &publish_date, &body)
                });
                let _ = slint::invoke_from_event_loop(move || {
                    if let Ok(mut active) = in_progress.lock() {
                        *active = false;
                    }
                    if let Some(app) = weak.upgrade() {
                        match result {
                            Ok(message) => {
                                let clear_result = clear_submission_draft();
                                app.set_submission_title("".into());
                                app.set_submission_author("".into());
                                app.set_submission_date("".into());
                                app.set_submission_body("".into());
                                let status = match clear_result {
                                    Ok(()) => message,
                                    Err(error) => format!("{message} 但{error}"),
                                };
                                app.set_submission_status(status.into());
                                app.invoke_refresh_requested();
                            }
                            Err(error) => {
                                app.set_submission_status(format!("投稿失败，草稿已保留：{error}").into());
                            }
                        }
                    }
                });
            });
        });
    }

    // Website is deliberately a separate Wry window. Recreate the secondary
    // window on each request: after WM_CLOSE is intercepted and the window is
    // hidden, some Winit/Windows combinations do not reliably show that same
    // HWND again. Dropping the old WebView and Window on the UI thread avoids
    // reusing a stale native window handle.
    app.on_website_requested(|| {
        if let Err(error) = invoke_from_active_event_loop(|event_loop| {
            let previous_window = WEBSITE_WINDOW.with(|slot| slot.borrow_mut().take());
            drop(previous_window);

            let attributes = Window::default_attributes()
                .with_title("超能科技 - 网站显示")
                .with_inner_size(LogicalSize::new(1180.0, 820.0))
                .with_min_inner_size(LogicalSize::new(720.0, 520.0))
                .with_window_level(WindowLevel::Normal);

            let window = match event_loop.create_window(attributes) {
                Ok(window) => window,
                Err(error) => {
                    eprintln!("无法创建网站显示窗口：{error}");
                    return;
                }
            };

            let window = Arc::new(window);
            #[cfg(target_os = "windows")]
            unsafe {
                use windows_sys::Win32::UI::Shell::SetWindowSubclass;
                if let Ok(handle) = window.window_handle() {
                    if let RawWindowHandle::Win32(win32_handle) = handle.as_raw() {
                        let _ = SetWindowSubclass(
                            win32_handle.hwnd.get() as windows_sys::Win32::Foundation::HWND,
                            Some(website_window_subclass),
                            1,
                            0,
                        );
                    }
                }
            }
            let close_window = Arc::clone(&window);
            let webview = match WebViewBuilder::new()
                .with_url(WEBSITE_URL)
                // Keep a known opaque background while WebView2 paints the first frame.
                .with_background_color((255, 255, 255, 255))
                .with_initialization_script_for_main_only(CLOSE_BUTTON_SCRIPT, true)
                .with_ipc_handler(move |request| {
                    if request.body() == "close-window" {
                        let _ = close_window.set_visible(false);
                    }
                })
                .with_navigation_handler(|url| {
                    url.starts_with("https://") || url.starts_with("http://")
                })
                .with_devtools(cfg!(debug_assertions))
                .build(window.as_ref())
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


    // Check the latest stable GitHub Release without blocking the UI.
    {
        let weak = app.as_weak();
        let available = Arc::new(Mutex::new(None::<crate::updater::AvailableUpdate>));
        let check_slot = available.clone();
        app.on_update_check_requested(move || {
            let weak = weak.clone();
            let slot = check_slot.clone();
            if let Some(app) = weak.upgrade() {
                app.set_update_status("正在检查 GitHub 最新稳定版……".into());
                app.set_update_version("".into());
                app.set_update_notes("".into());
            }
            std::thread::spawn(move || {
                let result = crate::updater::check_latest();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = weak.upgrade() {
                        match result {
                            Ok(Some(update)) => {
                                app.set_update_status("发现新版本。请阅读更新说明后，点击“立即更新”。".into());
                                app.set_update_version(format!("可更新至 v{}", update.version).into());
                                app.set_update_notes(update.notes.clone().into());
                                if let Ok(mut saved) = slot.lock() { *saved = Some(update); }
                            }
                            Ok(None) => {
                                app.set_update_status(format!("当前已是最新稳定版 v{}。", crate::updater::current_version()).into());
                                if let Ok(mut saved) = slot.lock() { *saved = None; }
                            }
                            Err(error) => app.set_update_status(error.into()),
                        }
                    }
                });
            });
        });
        let weak = app.as_weak();
        app.on_update_install_requested(move || {
            let weak = weak.clone();
            let update = available.lock().ok().and_then(|slot| slot.clone());
            let Some(update) = update else {
                if let Some(app) = weak.upgrade() { app.set_update_status("请先检查更新。".into()); }
                return;
            };
            if let Some(app) = weak.upgrade() {
                app.set_update_status("正在下载并校验更新；校验通过后将自动重启……".into());
            }
            std::thread::spawn(move || {
                let result = crate::updater::download_and_launch(&update);
                if let Err(error) = result {
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(app) = weak.upgrade() { app.set_update_status(error.into()); }
                    });
                }
            });
        });
    }

    // Persist local appearance and startup-sync preferences in %APPDATA%.
    {
        let weak = app.as_weak();
        app.on_settings_changed(move |dark_theme, auto_refresh| {
            let settings = AppSettings { dark_theme, auto_refresh };
            let status = match save_settings(&settings) {
                Ok(()) => "设置已保存到本机。".to_string(),
                Err(error) => format!("设置已应用，但保存失败：{error}"),
            };
            if let Some(app) = weak.upgrade() {
                app.set_settings_status(status.into());
            }
        });
    }

    // Check the latest stable version in the background on every launch.
    app.invoke_update_check_requested();

    // Initial refresh is performed only when enabled in local settings.
    if settings.auto_refresh {
        app.invoke_refresh_requested();
    } else {
        app.set_connection_status("已关闭启动时自动同步，可手动刷新。".into());
    }
    app.run().expect("超能科技原生界面运行失败");
}

fn to_monthly_items(items: Vec<MonthlyArticleSummary>) -> Vec<MonthlyListItem> {
    items.into_iter().map(|item| MonthlyListItem {
        id: item.id.into(),
        title: item.title.into(),
        publish_date: item.publish_date.into(),
    }).collect()
}

fn to_review_items(items: Vec<ReviewQueueItem>) -> Vec<ReviewListItem> {
    items.into_iter().map(|item| ReviewListItem {
        id: item.id.into(),
        title: item.title.into(),
        publish_date: item.publish_date.into(),
        status: item.status.into(),
        created_at: item.created_at.into(),
    }).collect()
}
