# Fork 当前状态

**2026-12-10｜维护阶段。** [个人 fork](https://github.com/ryviuszero/cc-sessions-viewer) 的 `main` 已推送 [`9fc83ae`](https://github.com/ryviuszero/cc-sessions-viewer/commit/9fc83ae10d8e7ec7e6044ab8965a1ba6e517d329)，基于 [上游 v0.6.3](https://github.com/jerrywu001/cc-sessions-viewer/tree/v0.6.3)。这次交付包括 Codex 默认视图、活动视图和高清 Windows 图标；Windows 可执行文件已在本地构建，没有为这次提交发布 GitHub Release。

**当前任务：无。** 没有待续做的实施步骤或已知阻塞。上游 [设计方案](../docs/plan/) 是背景资料，不是这个 fork 的待办。

| 接手时要回答的问题 | 从哪里开始 |
| --- | --- |
| 用户怎么找当前、历史或归档聊天？ | [中文版 README：像在 Codex 里一样找聊天](../README.zh-CN.md#像在-codex-里一样找聊天) |
| 为什么聊天出现在错误的项目或日期？改动后测什么？ | [Codex 侧栏维护说明](codex-sidebar.md) |
| 其他 agent、通用应用架构或运行界面怎么查？ | [通用开发指南](../CLAUDE.md)；[运行界面检查入口](../AGENTS.md#verifying-the-running-ui) |

`9fc83ae` 交付时，6 个 Rust 侧栏测试及 45 个前端定向测试通过；Windows 成品的图标资源已提取检查。范围和复现命令见[维护说明](codex-sidebar.md#验证)。

当新的 fork 工作获准时，在这里指向对应任务说明。交付后用实际结果替换当前状态，不累加聊天日志。
