use serde::Deserialize;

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
