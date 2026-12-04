use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex},
    thread_local,
};

use slint::winit_030::{
    invoke_from_active_event_loop,
    winit::{
        dpi::LogicalSize,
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

thread_local! {
    // Wry and Winit windows are UI-thread objects and must remain on the event-loop thread.
    static WEBSITE_WINDOW: RefCell<Option<(Window, wry::WebView)>> = const { RefCell::new(None) };
}

pub fn run() {
    let app = MainWindow::new().expect("无法创建超能科技原生界面");
    let admin_token: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

    // Public monthly articles and submission status.
    {
        let weak = app.as_weak();
        app.on_refresh_requested(move || {
            let weak = weak.clone();
            std::thread::spawn(move || {
                let result = ApiClient::new().and_then(|api| {
                    let articles = api.get_public_monthly()?;
                    let submissions = api.get_monthly_results()?;
                    Ok((articles.items, submissions.items))
                });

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
                                    serde_json::to_string_pretty(&article.content)
                                        .unwrap_or_else(|_| "正文格式无法显示".to_string())
                                        .into()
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
                                    serde_json::to_string_pretty(&item.content)
                                        .unwrap_or_else(|_| "正文格式无法显示".to_string())
                                        .into()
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

    // Website is deliberately a separate Wry window. Closing it returns to the Slint workspace.
    app.on_website_requested(|| {
        if let Err(error) = invoke_from_active_event_loop(|event_loop| {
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

    // Initial refresh is performed after all callbacks are connected.
    app.invoke_refresh_requested();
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
