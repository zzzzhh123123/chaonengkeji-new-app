# 超能科技原生客户端

Windows + Android 原生客户端，使用 Rust + Slint。界面由 Slint 编译并绘制，不加载现有网站页面，不使用 WebView、Electron、Tauri 或 PWA。

## 已接入功能

- 原生首页和页面导航。
- 月刊文章子页面：只显示审核通过且已成功刊载的投稿，并可阅读正文。
- 投稿公示子页面：在月刊模块内单独查看投稿状态、处理结果和退回原因。
- 月刊正文：读取已刊载投稿的结构化内容块，并在原生界面中显示。
- 投稿审核中心：管理员邮箱密码登录、待审核队列、正文预览、通过并发布、拒绝及原因填写。
- 管理员令牌只保留在软件进程内存中，退出登录或关闭软件后不持久化。
- 通过现有 Netlify Function 提交意见反馈。
- Windows 桌面入口和 Android NativeActivity 入口。

月刊原生阅读目前覆盖 Supabase 投稿系统中已经发布的投稿文章；网站中手工维护的历史期号文章仍由网站静态目录提供，尚未全部迁入原生目录。

## 与现有网站和后端的关系

本客户端继续使用现有 Netlify + Supabase，不创建第二套数据库。

相关 API：

- GET https://chaonengkeji.netlify.app/.netlify/functions/monthly-results?offset=0：投稿状态公示。
- GET https://chaonengkeji.netlify.app/.netlify/functions/monthly-public?offset=0：已刊载投稿列表。
- GET https://chaonengkeji.netlify.app/.netlify/functions/monthly-public?id=<uuid>：已刊载投稿正文。
- GET https://chaonengkeji.netlify.app/.netlify/functions/monthly-review?config=1：读取 Supabase Auth 公共配置。
- POST https://<supabase-project>/auth/v1/token?grant_type=password：管理员登录。
- GET/PATCH https://chaonengkeji.netlify.app/.netlify/functions/monthly-review：管理员审核队列、详情和审核操作。
- POST https://chaonengkeji.netlify.app/.netlify/functions/feedback：提交意见反馈。

审核权限仍由服务端的 Supabase Auth 用户校验和 FEEDBACK_ADMIN_EMAILS 邮箱白名单控制。GitHub Token、Supabase Secret Key / Service Role Key 和 SMTP 密码都只保留在 Netlify 服务端环境变量中，不得打包进客户端。

客户端不持久化邮箱密码或 Access Token。管理员登录令牌只在当前运行进程的内存中使用。

## Windows 本地运行

需要 Rust stable、Windows C++ Build Tools 和网络连接。

```powershell
cargo check
cargo run
```

## Android APK 构建

需要 Android SDK、Android NDK、JDK，以及 Rust Android target。

```powershell
rustup target add aarch64-linux-android
cargo install cargo-apk2
cargo apk2 build --target aarch64-linux-android --lib --release
```

当前最低 Android API 设为 26（Android 8.0）。第一阶段只配置 ARM64 APK。

## 依赖版本

- Slint / slint-build 1.19.0
- reqwest 0.13.5
- serde 1.0.229
- serde_json 1.0

正式公开分发前，应根据项目用途核对 Slint 当前许可要求，并保留所需声明。
