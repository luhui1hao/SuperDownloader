# SuperDownloader 浏览器扩展（Chrome / Edge）

SuperDownloader 浏览器扩展（Manifest V3）提供两大核心能力：

1. **网页内一键下载**：在 YouTube（普通视频与 Shorts）、Instagram（帖子 / Reels / 轮播图）、X / Twitter、Reddit、抖音、哔哩哔哩、小红书等页面中注入原生风格下载按钮，并在其他含视频/音频或主流媒体网站右下角提供可收起的悬浮快捷按钮。点击即可唤起 SuperDownloader 桌面端并自动填充链接开始解析（若桌面端未启动则自动拉起）。
2. **受限网站登录会话自动同步**：持续将 YouTube/Google、Instagram、X 和 Reddit 的指定会话 Cookie 通过 Chrome / Edge Native Messaging 同步至本机 SuperDownloader 配置目录。

## 安装与连接（一次性配置）

1. 打开 SuperDownloader 桌面端，进入 **设置 → 网络与登录 → 浏览器扩展（Chrome / Edge）**，点击 **安装 / 连接 Chrome 扩展** 或 **安装 / 连接 Edge 扩展**。
   - 程序会自动为 Chrome 和 Edge 注册本机 Native Messaging 桥接组件，并打开浏览器扩展管理页和 `browser-extension` 文件夹。
2. 在打开的 `chrome://extensions/` 或 `edge://extensions/` 页面中开启 **开发者模式**，点击 **加载已解压的扩展程序**，选择 `browser-extension` 文件夹。
   - 如已安装旧版（1.x）扩展，直接在扩展管理页点击 **重新加载** 升级到 `2.0.0`。
3. 安装完成后，即可在浏览网页时直接点击页面内下载按钮、右键菜单或浏览器工具栏图标发送链接到 SuperDownloader。

## 开发与测试

- Windows 开发环境手动注册桥接组件：

  ```powershell
  .\scripts\install-youtube-cookie-bridge.ps1
  ```

- 运行扩展单元测试：

  ```bash
  node --test browser-extension/background.test.mjs browser-extension/site-adapters.test.mjs
  ```
