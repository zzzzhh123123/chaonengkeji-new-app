# 超能科技原生客户端

Windows + Android 原生客户端，使用 Rust + Slint。界面由 Slint 编译并绘制，不加载现有网站页面，不使用 WebView、Electron、Tauri 或 PWA。

## 当前阶段

这是第一阶段的可运行软件骨架：

- 原生首页和页面导航。
- 通过现有 Netlify Function 读取公开月刊投稿结果。
- 通过现有 Netlify Function 提交意见反馈。
- Windows 桌面入口和 Android NativeActivity 入口。
- 后端继续使用现有 Netlify + Supabase，不创建第二套数据库。

尚未完成的模块：完整文章正文读取、科技内容、世界观与编年史、月刊正文阅读、登录与账号设置、离线缓存、投稿编辑器、管理员审核界面、软件自动更新。

## 与现有网站的关系

本目录位于原网站仓库的独立分支 `native-app-bootstrap`，不在 Netlify 发布目录 `public/` 中，也不在 `netlify/functions/` 中。该分支不会替换生产分支 `main`。

第一阶段使用的 API：

- `GET https://chaonengkeji.netlify.app/.netlify/functions/monthly-results?offset=0`
- `POST https://chaonengkeji.netlify.app/.netlify/functions/feedback`

原生客户端不发送浏览器 `Origin` 请求头；现有函数允许没有 Origin 的原生请求。客户端不会包含 Supabase Secret Key、Service Role Key、GitHub Token 或 SMTP 密码。

注意：现有 `monthly-results` 接口只返回标题、日期和审核状态，不返回文章正文。因此后续需要增加只读 JSON 内容接口或把文章内容结构化输出，原生软件再用 Slint 组件显示正文。此工作不需要新建数据库。

## Windows 本地运行

需要 Rust stable、Windows C++ Build Tools 和网络连接。

在仓库根目录运行：

```powershell
cd native-app
cargo run
```

## Android APK 构建

需要 Android SDK、Android NDK、JDK，以及 Rust Android target。

```powershell
cd native-app
rustup target add aarch64-linux-android
cargo install cargo-apk2
cargo apk2 build --target aarch64-linux-android --lib --release
```

当前最低 Android API 设为 26（Android 8.0）。第一阶段只配置 ARM64 APK。

## 依赖版本

- Slint / slint-build 1.19.0
- reqwest 0.13.5
- serde 1.0.229

Slint 采用其官方许可。正式公开分发前，应根据项目是否商业使用、是否满足社区许可条件，核对 Slint 当前的许可要求，并在软件中保留所需声明。

## 数据库

**不新建数据库。** 继续使用现有 Supabase 项目 `chaonengkeji_supabase`。只有在未来确实需要新的结构化内容模型时，才评估是否给现有数据库增加表或视图；不会仅因开发客户端而复制一套数据库。
