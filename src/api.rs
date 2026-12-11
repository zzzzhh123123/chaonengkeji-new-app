use reqwest::blocking::{Client, Response};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

use crate::models::{
    MonthlyArticle, MonthlyArticleResponse, MonthlyPublicResponse, MonthlyResultsResponse,
    MonthlyReviewConfig, ReviewQueueResponse, ReviewSubmission, ReviewSubmissionResponse,
};

const FUNCTIONS_BASE: &str = "https://chaonengkeji.netlify.app/.netlify/functions";
const MONTHLY_SUBMIT_ENDPOINT: &str = "https://chaonengkeji.netlify.app/.netlify/functions/monthly-submit";

pub struct ApiClient {
    client: Client,
}

impl ApiClient {
    pub fn new() -> Result<Self, String> {
        let client = Client::builder()
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(15))
            .user_agent(concat!("ChaonengkejiNative/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|error| format!("无法初始化网络组件：{error}"))?;

        Ok(Self { client })
    }

    fn response_error(response: Response, action: &str) -> String {
        let status = response.status();
        let body = response.json::<Value>().unwrap_or(Value::Null);
        let message = ["error", "msg", "message", "error_description"]
            .iter()
            .find_map(|key| body.get(*key).and_then(Value::as_str))
            .unwrap_or("服务器未提供详细错误信息");
        format!("{action}：{message}（HTTP {}）", status.as_u16())
    }

    /// Public status list. Pending and rejected titles are shown only as status records.
    pub fn get_monthly_results(&self) -> Result<MonthlyResultsResponse, String> {
        let response = self.client
            .get(format!("{FUNCTIONS_BASE}/monthly-results?offset=0"))
            .send()
            .map_err(|error| format!("请求投稿公示失败：{error}"))?;

        if !response.status().is_success() {
            return Err(Self::response_error(response, "投稿公示接口返回错误"));
        }

        response.json::<MonthlyResultsResponse>()
            .map_err(|error| format!("无法解析投稿公示：{error}"))
    }

    /// Public list of articles which have already been approved and published.
    pub fn get_public_monthly(&self) -> Result<MonthlyPublicResponse, String> {
        let response = self.client
            .get(format!("{FUNCTIONS_BASE}/monthly-public?offset=0"))
            .send()
            .map_err(|error| format!("请求月刊目录失败：{error}"))?;

        if !response.status().is_success() {
            return Err(Self::response_error(response, "月刊目录接口返回错误"));
        }

        response.json::<MonthlyPublicResponse>()
            .map_err(|error| format!("无法解析月刊目录：{error}"))
    }

    pub fn get_public_monthly_article(&self, id: &str) -> Result<Option<MonthlyArticle>, String> {
        let response = self.client
            .get(format!("{FUNCTIONS_BASE}/monthly-public?id={id}"))
            .send()
            .map_err(|error| format!("请求月刊正文失败：{error}"))?;

        if !response.status().is_success() {
            return Err(Self::response_error(response, "月刊正文接口返回错误"));
        }

        let body = response.json::<MonthlyArticleResponse>()
            .map_err(|error| format!("无法解析月刊正文：{error}"))?;
        Ok(body.item)
    }

    fn get_review_config(&self) -> Result<MonthlyReviewConfig, String> {
        let response = self.client
            .get(format!("{FUNCTIONS_BASE}/monthly-review?config=1"))
            .send()
            .map_err(|error| format!("读取审核服务配置失败：{error}"))?;

        if !response.status().is_success() {
            return Err(Self::response_error(response, "审核服务配置读取失败"));
        }

        response.json::<MonthlyReviewConfig>()
            .map_err(|error| format!("无法解析审核服务配置：{error}"))
    }

    /// Authenticate with Supabase Auth. The returned access token remains in memory only.
    pub fn login_admin(&self, email: &str, password: &str) -> Result<String, String> {
        let config = self.get_review_config()?;
        let response = self.client
            .post(format!(
                "{}/auth/v1/token?grant_type=password",
                config.url.trim_end_matches('/')
            ))
            .header("apikey", &config.publishable_key)
            .json(&json!({ "email": email, "password": password }))
            .send()
            .map_err(|error| format!("管理员登录请求失败：{error}"))?;

        if !response.status().is_success() {
            return Err(Self::response_error(response, "管理员登录失败"));
        }

        let body = response.json::<Value>()
            .map_err(|error| format!("无法解析登录响应：{error}"))?;
        body.get("access_token")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| "登录响应中没有访问令牌。".to_string())
    }

    pub fn get_review_queue(&self, access_token: &str) -> Result<ReviewQueueResponse, String> {
        let response = self.client
            .get(format!("{FUNCTIONS_BASE}/monthly-review"))
            .bearer_auth(access_token)
            .send()
            .map_err(|error| format!("读取待审核列表失败：{error}"))?;

        if !response.status().is_success() {
            return Err(Self::response_error(response, "读取待审核列表失败"));
        }

        response.json::<ReviewQueueResponse>()
            .map_err(|error| format!("无法解析待审核列表：{error}"))
    }

    pub fn get_review_submission(
        &self,
        access_token: &str,
        id: &str,
    ) -> Result<Option<ReviewSubmission>, String> {
        let response = self.client
            .get(format!("{FUNCTIONS_BASE}/monthly-review?id={id}"))
            .bearer_auth(access_token)
            .send()
            .map_err(|error| format!("读取投稿正文失败：{error}"))?;

        if !response.status().is_success() {
            return Err(Self::response_error(response, "读取投稿正文失败"));
        }

        let body = response.json::<ReviewSubmissionResponse>()
            .map_err(|error| format!("无法解析投稿正文：{error}"))?;
        Ok(body.item)
    }

    pub fn decide_review(
        &self,
        access_token: &str,
        id: &str,
        decision: &str,
        rejection_reason: &str,
    ) -> Result<(), String> {
        let response = self.client
            .patch(format!("{FUNCTIONS_BASE}/monthly-review"))
            .bearer_auth(access_token)
            .json(&json!({
                "id": id,
                "decision": decision,
                "rejectionReason": rejection_reason
            }))
            .send()
            .map_err(|error| format!("提交审核操作失败：{error}"))?;

        if !response.status().is_success() {
            return Err(Self::response_error(response, "审核操作失败"));
        }

        let body = response.json::<Value>()
            .map_err(|error| format!("无法解析审核响应：{error}"))?;
        if body.get("success").and_then(Value::as_bool) == Some(true) {
            Ok(())
        } else {
            Err(body.get("error").and_then(Value::as_str)
                .unwrap_or("服务器没有确认审核结果。").to_string())
        }
    }

    /// Submit an article through the existing public monthly submission endpoint.
    pub fn submit_monthly(
        &self,
        title: &str,
        author: &str,
        publish_date: &str,
        body: &str,
    ) -> Result<String, String> {
        let text = body.trim();
        if title.trim().chars().count() < 2 || title.trim().chars().count() > 120 {
            return Err("标题需要为 2–120 个字符。".to_string());
        }
        if author.trim().is_empty() || author.trim().chars().count() > 60 {
            return Err("请填写编辑者，最多 60 个字符。".to_string());
        }
        if publish_date.len() != 10
            || !publish_date.chars().enumerate().all(|(i, ch)| {
                if i == 4 || i == 7 { ch == '-' } else { ch.is_ascii_digit() }
            })
        {
            return Err("请填写有效的文章日期（YYYY-MM-DD）。".to_string());
        }
        if text.is_empty() || text.chars().count() > 50000 {
            return Err("正文不能为空，且不能超过 50000 个字符。".to_string());
        }

        let response = self.client
            .post(MONTHLY_SUBMIT_ENDPOINT)
            // Submissions can take longer when the serverless function is cold-starting.
            .timeout(Duration::from_secs(45))
            .json(&json!({
                "title": title.trim(),
                "author": author.trim(),
                "publishDate": publish_date,
                "content": [{ "type": "paragraph", "text": text }],
                "website": ""
            }))
            .send()
            .map_err(|error| {
                format!(
                    "投稿请求失败。目标接口：{MONTHLY_SUBMIT_ENDPOINT}；网络诊断：{error}"
                )
            })?;

        let status = response.status();
        let body = response.json::<MonthlySubmitResponse>()
            .map_err(|error| format!("无法解析投稿响应：{error}"))?;
        if !status.is_success() || !body.success {
            return Err(body.error.unwrap_or_else(|| format!("投稿接口返回 HTTP {}", status.as_u16())));
        }
        Ok(body.message.unwrap_or_else(|| "投稿已提交，等待管理员审核。".to_string()))
    }

    /// Sends feedback through the existing Netlify Function.
    /// The native client intentionally does not send an Origin header.
    pub fn submit_feedback(&self, subject: &str, message: &str) -> Result<String, String> {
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
        let body = response.json::<FeedbackResponse>()
            .map_err(|error| format!("无法解析反馈接口响应：{error}"))?;

        if !status.is_success() || !body.success {
            return Err(body.error
                .or(body.message)
                .unwrap_or_else(|| format!("服务端返回 HTTP {}", status.as_u16())));
        }

        Ok(body.message.unwrap_or_else(|| "反馈已提交。".to_string()))
    }
}

#[derive(Debug, Deserialize)]
struct MonthlySubmitResponse {
    #[serde(default)]
    success: bool,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    error: Option<String>,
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
