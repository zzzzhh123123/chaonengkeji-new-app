# 现有 API 接口契约（第一阶段）

以下契约根据当前生产分支中的 Netlify Functions 源码整理。

## 1. 获取投稿公开状态

`GET /.netlify/functions/monthly-results?offset=0`

成功响应：

```json
{
  "items": [
    {
      "id": "record-id",
      "title": "文章标题",
      "publish_date": "2026-11-28",
      "status": "pending",
      "rejection_reason": null,
      "created_at": "2026-11-28T00:00:00.000Z",
      "reviewed_at": null
    }
  ],
  "nextOffset": null
}
```

每页最多 100 条。该接口返回投稿标题和状态，不包含完整文章正文。

## 2. 提交意见反馈

`POST /.netlify/functions/feedback`

请求头：`Content-Type: application/json`。

请求体示例：

```json
{
  "category": "建议与想法",
  "subject": "原生软件反馈",
  "message": "这里填写至少十个字符的反馈内容。",
  "contact": "",
  "pagePath": "/native-app/feedback",
  "website": ""
}
```

可用分类：`建议与想法`、`网站问题`、`内容纠错`、`其他`。主题长度 2–80 字符，反馈正文长度 10–3000 字符。服务端仍执行来源检查、频率限制和输入验证。

## 3. 尚未接入的接口

- 月刊投稿：需要编辑器和结构化内容块转换。
- 月刊完整正文：当前公开查询接口不返回正文，需补充内容读取 API。
- 管理端审核、删除：需要 Supabase 用户登录、管理员邮箱白名单和 Bearer Token。
- 科技内容及编年史：需要结构化 JSON 数据读取接口或静态 JSON 文件。

任何 Secret / Service Role Key / GitHub Token / SMTP 密码均不得放入客户端。
