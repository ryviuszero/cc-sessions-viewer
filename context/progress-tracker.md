# Fork 当前状态

**已完成：[Spec 01 · Antigravity 历史对话与入口顺序](specs/01-antigravity-history-and-agent-order.md)。** 2026-12-10 已完成实现和 Windows 试用验证。Antigravity 首页可直接打开 IDE/CLI 聊天；全新配置按 Antigravity、Codex、Pi、Claude 排序，已有有效偏好保留。统计概览按相同顺序提供范围，Antigravity 优先读取本地逐次生成账本，没有可用计量时才单列正文回复；Codex 纳入活跃和已归档的压缩记录，按事件日期归属，以响应 ID 去重。托盘与统计页共用新版 Codex 计量口径；托盘布局与支持的数据来源未变。费用区分日志中记录的金额、按历史认证证据判定的套餐内审核，以及按价目表（审核模型必要时参考 Luna）得出的估算；估算不是实付。Windows x64 便携包与同源码的独立标识验证实例已构建；后者在无 CLI 历史的本机直接打开了 IDE 原对话，并验证了统计范围与 Codex 双视图。

**最近交付：** [个人 fork](https://github.com/ryviuszero/cc-sessions-viewer) 基于[上游 v0.6.3](https://github.com/jerrywu001/cc-sessions-viewer/tree/v0.6.3)。[`9fc83ae`](https://github.com/ryviuszero/cc-sessions-viewer/commit/9fc83ae10d8e7ec7e6044ab8965a1ba6e517d329) 已交付 Codex 双视图和高清 Windows 图标，已在本地构建，未为该提交发布 GitHub Release。[`b22cd91`](https://github.com/ryviuszero/cc-sessions-viewer/commit/b22cd914c79c92c6e9cb1ecfd4b943aa9146a4c6) 已建立项目上下文。上游[设计方案](../docs/plan/)不是这个 fork 的待办。

| 接手时要回答的问题 | 从哪里开始 |
| --- | --- |
| 用户怎么找当前、历史或归档聊天？ | [中文版 README：像在 Codex 里一样找聊天](../README.zh-CN.md#像在-codex-里一样找聊天) |
| 为什么聊天出现在错误的项目或日期？改动后测什么？ | [Codex 侧栏维护说明](codex-sidebar.md) |
| 其他 agent、通用应用架构或运行界面怎么查？ | [通用开发指南](../CLAUDE.md)；[运行界面检查入口](../AGENTS.md#verifying-the-running-ui) |

`9fc83ae` 交付时，6 个 Rust 侧栏测试及 45 个前端定向测试通过；Windows 成品的图标资源已提取检查。范围和复现命令见[维护说明](codex-sidebar.md#验证)。

当新的 fork 工作获准时，在这里指向对应任务说明。交付后用实际结果替换当前状态，不累加聊天日志。
