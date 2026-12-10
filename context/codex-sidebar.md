# Codex 侧栏维护说明

这个 fork 改的是**查看器如何找到并打开聊天**，不是 Codex 如何组织或保存聊天。默认视图和活动视图都是同一份本地历史的索引；从任一视图点同一标题，应打开同一聊天 ID 的原始正文。浏览不移动、重写或自动归档记录，也不回写 Codex 的已读状态。其他 agent 仍使用原有导航。

## 沿着一次点击找代码

1. [Sidebar.vue](../src/components/Sidebar.vue) 切换视图；[CodexChatTree.vue](../src/components/CodexChatTree.vue) 读取索引、显示标题、发出打开事件。[codexSidebar.ts](../src/codexSidebar.ts) 中的 `defaultSections` 和 `activitySections` 决定一行出现在哪里。只改分组或日期分隔时，从这里开始。
2. 如果索引本身有误，从 [codex_sidebar.rs](../src-tauri/src/agents/codex_sidebar.rs) 的 `navigation_in` 追到 [codex_layout.rs](../src-tauri/src/agents/codex_layout.rs)。布局来自本机桌面设置：读取 `.codex-global-state.json` 兼容旧版，同名设置以 `.codex-global-state.sqlite` 为准。项目归属优先采用显式记录；标成无项目的聊天不能被工作目录重新归类。没有归属记录时，才按已登记的项目根目录匹配。
3. 如果标题正确、打开的正文不对，从 [App.vue](../src/App.vue) 的 `openCodexSidebarRow` 和 [api.ts](../src/api.ts) 追到 `codex_sidebar_session`。底层在 [codex.rs](../src-tauri/src/agents/codex.rs) 与 [codex_storage.rs](../src-tauri/src/agents/codex_storage.rs)，兼容普通 JSONL、压缩记录和本地数据库历史。只读浏览不应为取得排序而启动 Codex 子进程。外部文件夹的 `bookmark:` 键走 [共用分派](../src-tauri/src/lib.rs) 和[书签读取器](../src-tauri/src/bookmarks.rs)，不能当作原生工作目录。

## 哪些差异是有意的

- 默认视图跟随用户自己的置顶、自定义分区、项目顺序和折叠状态。“历史对话”和“历史项目”是用户可建的分区，不是固定名称；它们和 Codex 的归档标记是两回事。开启归档显示后，归档聊天在单独的“已归档”分区。
- 活动视图按本地日历显示今天及前六天，依据最近活动而非创建日；日期是标题，不需要点击展开。旧聊天今天有新消息时，不能因标题是十天前设置的就被排除。归档聊天和定时任务不进入这个视图。
- 优先事项取本机记录的未读和进行中状态，不等同于置顶，也不会复现尚未落盘的实时提醒。

## 验证

从仓库根目录运行受影响的检查：

```sh
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib codex_sidebar
npm run test:run -- test/api.test.ts test/codexSidebar.test.ts test/projectSelection.test.ts test/windowsIcon.test.ts
```

[Rust 测试](../src-tauri/src/agents/codex_sidebar_tests.rs)用临时样本覆盖项目归属、旧聊天续聊和外部书签正文；[侧栏交互测试](../test/codexSidebar.test.ts)覆盖七天边界、分区去重和点击标题。检查运行界面时，先读 [AGENTS.md 的现有指引](../AGENTS.md#verifying-the-running-ui)。

Windows 本地打包用 `npm run tauri -- build --no-bundle`。[打包配置](../src-tauri/tauri.conf.json)引用的 [ICO](../src-tauri/icons/icon.ico) 首帧必须为 256×256：当前 Tauri 取首帧作窗口和托盘图标。[图标测试](../test/windowsIcon.test.ts)同时检查常见 DPI 尺寸；若改动打包配置，还要检查成品 EXE 实际嵌入的资源。
