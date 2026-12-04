# 超能科技客户端

Windows 桌面端采用 **Slint 原生界面 + Wry 内置 WebView** 的混合结构：

- 首页、月刊、投稿公示、审核中心、意见反馈、设置：由 Slint 原生控件绘制，采用桌面侧边栏工作区布局。
- 设置支持深色 / 浅色主题和启动时自动同步；偏好保存在 `%APPDATA%\\Chaonengkeji\\settings.json`，不上传云端。
- 首页月刊目录与投稿公示并发加载；可关闭启动时自动同步，减少启动阶段的网络等待。
- “网站显示”：单独打开一个 Wry WebView 窗口，加载 `https://chaonengkeji.netlify.app/index.html`。关闭该窗口即可返回 Slint 工作台。
- 月刊目录、投稿公示、管理员审核和意见反馈继续调用现有 Netlify Functions；客户端不保存 Supabase Secret Key。
- 管理员 access token 只保留在当前进程内存中；退出登录时清除。

## Windows 运行

需要 Rust stable、Visual Studio C++ Build Tools（MSVC）和 Windows SDK，以及 Microsoft Edge WebView2 Runtime。

```powershell
cargo check
cargo run
```

首次运行会打开 Slint 原生工作台。点击“网站显示”才会创建内置网页窗口。网页窗口关闭后，原生工作台继续运行。

## Android 状态

Android 入口暂时保留原有 Wry 容器实现；本次 Slint 原生工作台接入范围为 Windows。Android 尚未完成与 Slint 页面体系一致的界面接线，也未完成 APK 构建验证，因此不能将当前仓库描述为已交付的 Android 成品。

## 后端要求

客户端复用现有 Netlify + Supabase 服务，不创建第二套数据库。管理员权限仍由服务端验证。请勿把 Supabase Secret Key / Service Role Key、GitHub Token 或 SMTP 密码写入客户端。

网站入口： https://chaonengkeji.netlify.app/index.html
