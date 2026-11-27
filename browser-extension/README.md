# SuperDownloader Chrome 自动登录同步扩展

扩展会将 YouTube/Google、Instagram、X 和 Reddit 的指定会话 Cookie 通过 Chrome Native Messaging 分别保存到本机 SuperDownloader 配置目录。Reddit 同步使用 `reddit_session`。Chrome 可以一直保持打开。

## 一次性安装

1. 在 SuperDownloader 的登录重试区域点击“连接 Chrome”。程序会注册本机同步组件，并打开 Chrome 扩展页面和扩展文件夹。
2. 在 Chrome 扩展页面开启“开发者模式”，点击“加载已解压的扩展程序”，选择程序显示的 `browser-extension` 文件夹。如已经安装旧版扩展，重新加载或加载新版文件夹。
3. 在 Chrome 登录要下载内容的网站。扩展会在安装、启动、Cookie 变化、切换标签页和每 5 分钟自动同步。退出登录后，会清除对应的本机会话快照。

从旧版升级到 1.3.0 后，在 `chrome://extensions` 重新加载扩展并允许访问 Reddit。遇到 Reddit 分享短链要求登录时，在 Chrome 登录 Reddit 后回到应用解析同一条短链。

从旧版升级到 1.2.0 后，在 `chrome://extensions` 重新加载此扩展并允许新增的 X 网站访问权限。X 会话单独保存在本机 `twitter-browser-cookies.txt`，同时支持 `x.com` 和 `twitter.com` 帖子链接。已登录仍不可访问时，需检查该账号是否有权查看帖子。

安装完成后，回到 SuperDownloader 重新解析链接，或点击“使用 Chrome 登录状态”。无需关闭 Chrome，也无需手动导出 Cookie。

开发环境也可以直接注册组件：

   ```powershell
   .\scripts\install-youtube-cookie-bridge.ps1
   ```

扩展端回归测试：`node --test browser-extension/background.test.mjs`。
