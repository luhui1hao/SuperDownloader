# Instagram 图片下载支持设计

## 背景

SuperDownloader 目前把所有媒体链接交给 yt-dlp，并只展示视频、音频格式。Instagram 的纯图片帖子和含图片的轮播虽然能被 yt-dlp 识别，但内置 Instagram 提取器只把视频版本加入 `formats`。图片项因此以 `No video formats found` 失败，应用也没有图片类型或图片下载按钮。

用户确认的目标是支持 Instagram 单图与轮播图。轮播图需要同时提供“下载当前图片”和“下载全部图片”，其中 URL 的 `img_index` 表示当前图片，没有该参数时默认第一张。下载全部时，每张图片创建独立任务，以便分别显示进度、失败重试和打开文件。

## 方案选择

最初考虑捆绑 gallery-dl，但其 1.32.9 官方发布只提供 Windows 与 Linux 独立程序，没有 macOS 可执行文件。若在 macOS 捆绑 Python 运行时，会显著增大安装包并增加构建复杂度。因此最终采用 yt-dlp 官方插件机制：随应用打包一个可信的本地提取器插件，继承内置 `InstagramIE`，只补充图片候选为可下载格式。Instagram 的会话建立、GraphQL 兼容、Cookie、代理和限流判断仍由现有 yt-dlp 负责。

## 架构与数据流

插件位于 `src-tauri/yt-dlp-plugins/superdownloader/yt_dlp_plugins/extractor/`。所有 yt-dlp 解析和下载命令统一追加其插件根目录。插件对已有视频格式不做修改；当 Instagram 媒体没有视频格式时，将 `image_versions2.candidates` 转成图片格式，并保留最高分辨率候选、尺寸、扩展名和 Referer。

后端 `VideoInfo` 增加媒体类型与当前条目索引。解析 Instagram URL 时读取并钳制 `img_index`，使用 `--playlist-items` 让 yt-dlp 返回当前轮播项，同时保留帖子总数。前端在图片类型下隐藏音视频高级格式选项，显示图片序号和相应按钮。

单张下载仍通过 yt-dlp 执行，以复用 Cookie、代理、Referer、重试和输出路径逻辑。图片任务带有明确的轮播索引；“下载全部图片”按帖子项数创建多个独立任务，每个任务仅下载一个索引。混合轮播中的视频项继续使用现有视频格式，首期不改变混合媒体的批量语义。

## 错误处理

- 非 Instagram URL 不受插件影响。
- Instagram 视频/Reels 继续使用内置视频格式。
- 私密帖子或匿名限流沿用现有 `AUTH_REQUIRED` 流程。
- `img_index` 缺失、不是整数或越界时使用第一项或钳制到有效范围。
- 插件目录缺失时保持原有 yt-dlp 行为，并返回现有错误，不静默下载缩略图。
- 批量创建任务若中途失败，已成功创建的任务保留；前端显示失败原因，用户可取消已创建任务。

## 验证

Rust 单元测试覆盖 Instagram URL/索引识别、图片媒体分类、任务索引参数和持久化。前端测试覆盖图片信息映射和批量命令参数。真实回归使用帖子 `DVC9w-nEm2o`：解析应成功、识别两张图片、`img_index=2` 应选中第二张，单张与全部下载均生成可打开的原图文件。最后运行 `npm test`、`npm run build`、`cargo test`、`cargo clippy` 和 sidecar 验证。
