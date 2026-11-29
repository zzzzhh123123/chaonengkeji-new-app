# 原生客户端 API 契约

本客户端继续使用网站现有的 Netlify Functions 与 Supabase，不建立第二套数据库。

## 1. 投稿状态公示

GET /.netlify/functions/monthly-results?offset=0

返回标题、刊载日期、审核状态、拒绝原因和处理时间等公示字段。每页最多 100 条。不包含待审核稿件正文。

## 2. 已刊载月刊列表与正文

GET /.netlify/functions/monthly-public?offset=0

仅返回 status=approved 且 published_path 非空的文章摘要。每页最多 50 条。

GET /.netlify/functions/monthly-public?id=<uuid>

返回同一筛选范围内的单篇文章，包含结构化 content 数组。未刊载或不存在的文章返回 item=null。该接口使用服务端 Secret Key 查询数据库，不向客户端暴露密钥。

## 3. 管理员审核

GET /.netlify/functions/monthly-review?config=1

返回 Supabase URL 和 Publishable Key。这些是认证流程所需的公开配置，不包含服务端 Secret Key。

客户端通过 Supabase Auth 的 password grant 使用管理员邮箱和密码登录，得到 access_token。令牌只在当前客户端进程内存中使用。

GET /.netlify/functions/monthly-review

需要 Authorization: Bearer <access_token>。服务端会查询 Supabase Auth 用户，并再次检查 FEEDBACK_ADMIN_EMAILS 管理员邮箱白名单，成功后返回待审核稿件摘要。

GET /.netlify/functions/monthly-review?id=<uuid>

需要管理员令牌，返回单篇投稿正文和审核状态。

PATCH /.netlify/functions/monthly-review

需要管理员令牌。请求体示例：

{
  "id": "submission-uuid",
  "decision": "approve",
  "rejectionReason": ""
}

decision 支持 approve 或 reject。通过操作沿用现有服务端流程：生成文章 HTML、更新月刊目录、回写数据库状态。拒绝原因最多 1000 个字符。

## 4. 意见反馈

POST /.netlify/functions/feedback

继续使用现有反馈接口及服务端输入验证、频率限制。

## 安全约束

Supabase Secret Key / Service Role Key、GitHub Token、SMTP 密码仅保留在 Netlify 服务端环境变量中。客户端不持久化管理员密码或 access_token。月刊公开接口只返回已通过并成功刊载的内容。
