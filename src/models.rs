use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
pub struct MonthlyResultsResponse {
    #[serde(default)]
    pub items: Vec<MonthlySubmissionSummary>,
    #[serde(rename = "nextOffset")]
    pub next_offset: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct MonthlySubmissionSummary {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub publish_date: Option<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub rejection_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct MonthlyPublicResponse {
    #[serde(default)]
    pub items: Vec<MonthlyArticleSummary>,
    #[serde(rename = "nextOffset")]
    pub next_offset: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct MonthlyArticleSummary {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub publish_date: String,
}

#[derive(Debug, Deserialize)]
pub struct MonthlyArticleResponse {
    pub item: Option<MonthlyArticle>,
}

#[derive(Debug, Deserialize)]
pub struct MonthlyArticle {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub publish_date: String,
    #[serde(default)]
    pub content: Vec<Value>,
}

#[derive(Debug, Deserialize)]
pub struct MonthlyReviewConfig {
    pub url: String,
    #[serde(rename = "publishableKey")]
    pub publishable_key: String,
}

#[derive(Debug, Deserialize)]
pub struct ReviewQueueResponse {
    #[serde(default)]
    pub items: Vec<ReviewQueueItem>,
}

#[derive(Debug, Deserialize)]
pub struct ReviewQueueItem {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub publish_date: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Deserialize)]
pub struct ReviewSubmissionResponse {
    pub item: Option<ReviewSubmission>,
}

#[derive(Debug, Deserialize)]
pub struct ReviewSubmission {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub publish_date: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub rejection_reason: Option<String>,
    #[serde(default)]
    pub content: Vec<Value>,
}
