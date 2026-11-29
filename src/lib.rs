mod api;
mod models;

slint::include_modules!();

use slint::{ModelRc, VecModel};
use std::sync::{Arc, Mutex};

use crate::models::{MonthlyArticle, ReviewQueueItem};

fn render_article_blocks(blocks: &[serde_json::Value]) -> String {
    let mut rendered = Vec::new();

    for block in blocks {
        let kind = block.get("type").and_then(serde_json::Value::as_str).unwrap_or("paragraph");
        let text = block.get("text").and_then(serde_json::Value::as_str).unwrap_or("");

        let part = match kind {
            "heading" => format!("\n{text}\n{}", "─".repeat(24)),
            "quote" => format!("“{text}”"),
            "list" => text
                .lines()
                .filter(|line| !line.trim().is_empty())
                .map(|line| format!("• {}", line.trim()))
                .collect::<Vec<_>>()
                .join("\n"),
            "chart" => {
                let title = block.get("title").and_then(serde_json::Value::as_str).unwrap_or("图表");
                let labels = block.get("labels").and_then(serde_json::Value::as_array);
                let values = block.get("values").and_then(serde_json::Value::as_array);
                let mut lines = vec![format!("【图表】{title}")];
                if let (Some(labels), Some(values)) = (labels, values) {
                    for (label, value) in labels.iter().zip(values.iter()) {
                        let label = label.as_str().unwrap_or("项目");
                        lines.push(format!("{label}：{value}"));
                    }
                }
                lines.join("\n")
            }
            _ => text.to_string(),
        };

        if !part.trim().is_empty() {
            rendered.push(part);
        }
    }

    rendered.join("\n\n")
}

fn refresh_monthly_results(weak: slint::Weak<MainWindow>) {
    if let Some(window) = weak.upgrade() {
        window.set_connection_status("正在连接超能科技云端…".into());
        window.set_monthly_summary("正在读取已刊载文章和投稿公示…".into());
    }

    std::thread::spawn(move || {
        let result = api::ApiClient::new().and_then(|client| {
            let status_response = client.get_monthly_results()?;
            let public_response = client.get_public_monthly()?;
            Ok((status_response, public_response))
        });

        let _ = slint::invoke_from_event_loop(move || {
            if let Some(window) = weak.upgrade() {
                match result {
                    Ok((status_response, public_response)) => {
                        let count = public_response.items.len() as i32;
                        let entries = public_response.items
                            .into_iter()
                            .map(|item| MonthlyListItem {
                                id: item.id.into(),
                                title: item.title.into(),
                                publish_date: item.publish_date.into(),
                            })
                            .collect::<Vec<_>>();

                        let summary = if status_response.items.is_empty() {
                            "目前没有投稿公示记录。".to_string()
                        } else {
                            status_response.items
                                .iter()
                                .take(10)
                                .map(|item| {
                                    let date = item.publish_date.as_deref().unwrap_or("日期待定");
                                    let reason = item.rejection_reason.as_deref().unwrap_or("");
                                    if reason.is_empty() {
                                        format!("{date}  ·  {}  ·  {}", item.title, item.status)
                                    } else {
                                        format!("{date}  ·  {}  ·  {}：{reason}", item.title, item.status)
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("\n")
                        };

                        window.set_connection_status("云端连接正常".into());
                        window.set_monthly_count(count);
                        window.set_monthly_summary(summary.into());
                        window.set_monthly_items(ModelRc::new(VecModel::from(entries)));
                    }
                    Err(error) => {
                        window.set_connection_status(format!("云端连接失败：{error}").into());
                        window.set_monthly_summary("暂时无法读取月刊数据。请检查网络后重试。".into());
                        window.set_monthly_items(ModelRc::new(VecModel::from(Vec::<MonthlyListItem>::new())));
                    }
                }
            }
        });
    });
}

fn load_public_article(weak: slint::Weak<MainWindow>, id: String) {
    if let Some(window) = weak.upgrade() {
        window.set_monthly_detail_title("正在读取文章…".into());
        window.set_monthly_detail_body("请稍候。".into());
    }

    std::thread::spawn(move || {
        let result = api::ApiClient::new()
            .and_then(|client| client.get_public_monthly_article(&id));

        let _ = slint::invoke_from_event_loop(move || {
            if let Some(window) = weak.upgrade() {
                match result {
                    Ok(Some(article)) => show_monthly_article(&window, article),
                    Ok(None) => {
                        window.set_monthly_detail_title("文章不存在或尚未刊载".into());
                        window.set_monthly_detail_body("只有已经审核通过并刊载的文章可以在此处阅读。".into());
                    }
                    Err(error) => {
                        window.set_monthly_detail_title("文章读取失败".into());
                        window.set_monthly_detail_body(error.into());
                    }
                }
            }
        });
    });
}

fn show_monthly_article(window: &MainWindow, article: MonthlyArticle) {
    window.set_monthly_detail_title(article.title.into());
    window.set_monthly_detail_body(render_article_blocks(&article.content).into());
}

fn make_review_model(items: Vec<ReviewQueueItem>) -> ModelRc<ReviewListItem> {
    let entries = items.into_iter()
        .map(|item| ReviewListItem {
            id: item.id.into(),
            title: item.title.into(),
            publish_date: item.publish_date.into(),
            status: item.status.into(),
            created_at: item.created_at.into(),
        })
        .collect::<Vec<_>>();
    ModelRc::new(VecModel::from(entries))
}

fn fetch_review_queue(
    weak: slint::Weak<MainWindow>,
    session: Arc<Mutex<Option<String>>>,
) {
    let token = session.lock().ok().and_then(|guard| guard.clone());
    let Some(token) = token else {
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(window) = weak.upgrade() {
                window.set_review_status("请先使用管理员账号登录。".into());
            }
        });
        return;
    };

    if let Some(window) = weak.upgrade() {
        window.set_review_status("正在读取待审核稿件…".into());
    }

    std::thread::spawn(move || {
        let result = api::ApiClient::new()
            .and_then(|client| client.get_review_queue(&token));

        let _ = slint::invoke_from_event_loop(move || {
            if let Some(window) = weak.upgrade() {
                match result {
                    Ok(response) => {
                        let count = response.items.len();
                        window.set_review_items(make_review_model(response.items));
                        window.set_review_status(format!("待处理稿件：{count} 篇").into());
                    }
                    Err(error) => window.set_review_status(error.into()),
                }
            }
        });
    });
}

fn run_app() -> Result<(), slint::PlatformError> {
    let ui = MainWindow::new()?;
    let admin_session: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));

    let refresh_handle = ui.as_weak();
    ui.on_refresh_requested(move || {
        refresh_monthly_results(refresh_handle.clone());
    });

    let monthly_handle = ui.as_weak();
    ui.on_monthly_item_selected(move |id| {
        load_public_article(monthly_handle.clone(), id.to_string());
    });

    let login_handle = ui.as_weak();
    let login_session = admin_session.clone();
    ui.on_admin_login(move |email, password| {
        let weak = login_handle.clone();
        let session = login_session.clone();
        let email = email.to_string();
        let password = password.to_string();

        if email.trim().is_empty() || password.is_empty() {
            ui_placeholder_login_message(&weak, "请输入管理员邮箱和密码。");
            return;
        }

        if let Some(window) = weak.upgrade() {
            window.set_review_status("正在验证管理员账号…".into());
        }

        std::thread::spawn(move || {
            let result: Result<(String, Vec<ReviewQueueItem>), String> =
                api::ApiClient::new().and_then(|client| {
                    let token = client.login_admin(email.trim(), &password)?;
                    let queue = client.get_review_queue(&token)?;
                    Ok((token, queue.items))
                });

            let _ = slint::invoke_from_event_loop(move || {
                if let Some(window) = weak.upgrade() {
                    match result {
                        Ok((token, items)) => {
                            if let Ok(mut guard) = session.lock() {
                                *guard = Some(token);
                            }
                            let count = items.len();
                            window.set_admin_authenticated(true);
                            window.set_review_items(make_review_model(items));
                            window.set_review_status(format!("登录成功，待处理稿件：{count} 篇").into());
                        }
                        Err(error) => {
                            window.set_admin_authenticated(false);
                            window.set_review_status(error.into());
                        }
                    }
                }
            });
        });
    });

    let refresh_review_handle = ui.as_weak();
    let refresh_review_session = admin_session.clone();
    ui.on_refresh_review_requested(move || {
        fetch_review_queue(refresh_review_handle.clone(), refresh_review_session.clone());
    });

    let selected_handle = ui.as_weak();
    let selected_session = admin_session.clone();
    ui.on_review_item_selected(move |id| {
        let weak = selected_handle.clone();
        let item_id = id.to_string();
        let token = selected_session.lock().ok().and_then(|guard| guard.clone());
        let Some(token) = token else {
            if let Some(window) = weak.upgrade() {
                window.set_review_status("登录状态已失效，请重新登录。".into());
            }
            return;
        };

        if let Some(window) = weak.upgrade() {
            window.set_review_status("正在读取投稿正文…".into());
        }

        std::thread::spawn(move || {
            let result = api::ApiClient::new()
                .and_then(|client| client.get_review_submission(&token, &item_id));

            let _ = slint::invoke_from_event_loop(move || {
                if let Some(window) = weak.upgrade() {
                    match result {
                        Ok(Some(item)) => {
                            window.set_selected_review_id(item.id.into());
                            window.set_review_detail_title(item.title.into());
                            window.set_review_detail_body(render_article_blocks(&item.content).into());
                            let reason = item.rejection_reason.unwrap_or_default();
                            window.set_rejection_reason(reason.into());
                            window.set_review_status(format!("刊载日期：{} · 状态：{}", item.publish_date, item.status).into());
                        }
                        Ok(None) => {
                            window.set_selected_review_id("".into());
                            window.set_review_status("没有找到该投稿，可能已被其他管理员处理。请刷新列表。".into());
                        }
                        Err(error) => window.set_review_status(error.into()),
                    }
                }
            });
        });
    });

    let decision_handle = ui.as_weak();
    let decision_session = admin_session.clone();
    ui.on_review_decision(move |id, decision, reason| {
        let weak = decision_handle.clone();
        let session = decision_session.clone();
        let item_id = id.to_string();
        let decision = decision.to_string();
        let reason = reason.to_string();
        let token = session.lock().ok().and_then(|guard| guard.clone());
        let Some(token) = token else {
            if let Some(window) = weak.upgrade() {
                window.set_review_status("登录状态已失效，请重新登录。".into());
            }
            return;
        };

        if let Some(window) = weak.upgrade() {
            window.set_review_status(
                if decision == "approve" { "正在审核并发布文章…" } else { "正在提交拒绝结果…" }.into()
            );
        }

        std::thread::spawn(move || {
            let result = api::ApiClient::new().and_then(|client| {
                client.decide_review(&token, &item_id, &decision, &reason)?;
                client.get_review_queue(&token)
            });

            let _ = slint::invoke_from_event_loop(move || {
                if let Some(window) = weak.upgrade() {
                    match result {
                        Ok(queue) => {
                            window.set_review_items(make_review_model(queue.items));
                            window.set_selected_review_id("".into());
                            window.set_review_detail_title("".into());
                            window.set_review_detail_body("".into());
                            window.set_rejection_reason("".into());
                            window.set_review_status(
                                if decision == "approve" {
                                    "审核通过，文章已发布到月刊。".into()
                                } else {
                                    "已拒绝投稿，处理结果已公示。".into()
                                }
                            );
                        }
                        Err(error) => window.set_review_status(error.into()),
                    }
                }
            });
        });
    });

    let logout_handle = ui.as_weak();
    let logout_session = admin_session.clone();
    ui.on_admin_logout(move || {
        if let Ok(mut guard) = logout_session.lock() {
            *guard = None;
        }
        if let Some(window) = logout_handle.upgrade() {
            window.set_admin_authenticated(false);
            window.set_review_items(ModelRc::new(VecModel::from(Vec::<ReviewListItem>::new())));
            window.set_selected_review_id("".into());
            window.set_review_detail_title("".into());
            window.set_review_detail_body("".into());
            window.set_review_status("已退出管理员账号。".into());
        }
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

fn ui_placeholder_login_message(weak: &slint::Weak<MainWindow>, message: &str) {
    let weak = weak.clone();
    let message = message.to_string();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(window) = weak.upgrade() {
            window.set_review_status(message.into());
        }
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
