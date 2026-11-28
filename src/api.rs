use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::models::MonthlyResultsResponse;

const FUNCTIONS_BASE: &str =
    "https://chaonengkeji.netlify.app/.netlify/functions";

pub struct ApiClient {
    client: Client,
}

impl ApiClient {
    pub fn new() -> Result<Self, String> {
        let client = Client::builder()
            .timeout(Duration::from_secs(15))
            .user_agent(concat!("ChaonengkejiNative/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| format!("无法初始化网络组件：{error}"))?;

        Ok(Self { client })
    }

    /// Reads the existing public monthly-results API.
    /// This endpoint returns titles and review states, not full article bodies.
    pub fn get_monthly_results(&self) -> Result<MonthlyResultsResponse, String> {
        let response = self.client
            .get(format!("{FUNCTIONS_BASE}/monthly-results"))
            .query(&[("offset", "0")])
            .send()
            .map_err(|error| format!("请求投稿列表失败：{error}"))?
            .error_for_status()
            .map_err(|error| format!("投稿列表接口返回错误：{error}"))?;

        response
            .json::<MonthlyResultsResponse>()
            .map_err(|error| format!("无法解析投稿列表：{error}"))
    }

    /// Sends feedback through the existing Netlify Function.
    /// The native client intentionally does not send an Origin header.
    pub fn submit_feedback(
        &self,
        subject: &str,
        message: &str,
    ) -> Result<String, String> {
        let payload = FeedbackPayload {
            category: "建议与想法",
            subject,
            message,
            contact: "",
            page_path: "/native-app/feedback",
            website: "",
        };

        let response = self.client
            .post(format!("{FUNCTIONS_BASE}/feedback"))
            .json(&payload)
            .send()
            .map_err(|error| format!("请求反馈接口失败：{error}"))?;

        let status = response.status();
        let body = response
            .json::<FeedbackResponse>()
            .map_err(|error| format!("无法解析反馈接口响应：{error}"))?;

        if !status.is_success() || !body.success {
            return Err(body.error
                .or(body.message)
                .unwrap_or_else(|| format!("服务端返回 HTTP {}", status.as_u16())));
        }

        Ok(body.message.unwrap_or_else(|| "反馈已提交。".to_string()))
    }
}

#[derive(Serialize)]
struct FeedbackPayload<'a> {
    category: &'a str,
    subject: &'a str,
    message: &'a str,
    contact: &'a str,
    #[serde(rename = "pagePath")]
    page_path: &'a str,
    website: &'a str,
}

#[derive(Debug, Deserialize)]
struct FeedbackResponse {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    error: Option<String>,
}
