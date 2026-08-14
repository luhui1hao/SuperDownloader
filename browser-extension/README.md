# SuperDownloader Chrome 自动登录同步扩展

这个扩展只读取 YouTube、Google 和 Googleusercontent 域名中的一组 YouTube 登录相关 Cookie，并通过 Chrome Native Messaging 保存到本机 SuperDownloader 配置目录。它不读取其他网站，也不修改 Cookie。

## 一次性安装

1. 先构建 `super-downloader-cookie-host.exe`。
2. 在项目根目录用 PowerShell 执行：

   ```powershell
   .\scripts\install-youtube-cookie-bridge.ps1
   ```

3. 在 Chrome 打开扩展管理页，打开“开发者模式”，点击“加载已解压的扩展程序”，选择本目录：

   `D:\Projects\SuperDownloader\browser-extension`

4. 保持 Chrome 登录 YouTube。扩展会在安装、启动、Cookie 变化、切换标签页和每 5 分钟自动同步。

安装完成后，回到 SuperDownloader 粘贴 YouTube 链接即可自动解析，不需要再点“使用 Chrome 登录状态”。
