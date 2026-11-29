# 超能科技全站客户端

Windows + Android 客户端，使用 Rust + Wry，将超能科技网站完整加载在原生应用窗口内。应用不会把页面交给系统外部浏览器打开。

## 当前方案

- Windows：Wry + Tao，使用系统 Microsoft Edge WebView2 Runtime。
- Android：Wry + Tao，使用 Android System WebView，并通过 Wry 生成的 Android Kotlin 桥接层承载 WebView。
- 网站入口：`https://gorgeous-nasturtium-6b690c.netlify.app/index.html`。
- 网站页面、样式、脚本、图片、视频、动画、站内链接、表单和网站已有交互由线上网站提供，客户端不再逐页重写。
- 允许 HTTP/HTTPS 页面在应用内继续导航；非网页协议不会被加载。
- 月刊、投稿公示、审核中心、意见反馈等功能以网站当前部署版本为准。

## Windows 运行

需要 Rust stable、Windows C++ Build Tools，以及 Microsoft Edge WebView2 Runtime。

```powershell
cargo check
cargo run
```

首次启动会在应用窗口中加载网站首页。若页面显示空白，请先用 Edge 打开上面的站点确认网络可访问，再检查 WebView2 Runtime 是否已安装。

## Android 构建状态

Android 入口已切换到 Wry 所需的 Activity/Kotlin 桥接方式，并加入 `MainActivity.kt.hbs` 模板和 cargo-mobile2 元数据。Wry 的 Android 方案需要 AppCompatActivity、生成的 Kotlin 桥接类及 Android Gradle 工程，不能继续沿用旧的 Slint NativeActivity / cargo-apk2 启动配置。

需要 Android Studio、Android SDK、NDK、JDK 和 Rust Android target。Wry 官方移动端模板可用于生成 Android 工程；但本仓库尚未完成 Gradle 工程的最终接线，也未在 Android 设备上构建验证，因此当前不能把它视为可直接安装的 APK。请暂时不要在本仓库直接运行会覆盖 `Cargo.toml` 或 `src/lib.rs` 的模板初始化操作。

## 网站和后端

客户端复用现有 Netlify + Supabase 网站及后端，不创建第二套数据库，也不把 Supabase Secret Key、Service Role Key、GitHub Token 或 SMTP 密码放进客户端。

网站需要保持可公开访问。管理员登录、审核权限和数据读写继续由现有网站及服务端进行身份校验。

## 重要说明

这是完整网页容器方案，不是把每个网页转换成 Rust 原生控件。页面内容和功能取决于线上网站部署版本及其网络可用性。Windows/Android 实际运行与 APK 构建仍需在对应开发环境完成验证；仅提交代码不代表已生成可安装 APK。
