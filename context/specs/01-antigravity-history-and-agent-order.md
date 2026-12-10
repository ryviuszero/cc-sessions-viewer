# Spec 01 · Antigravity 历史对话与入口顺序

**目标：** 打开 Sessions Viewer，默认先看到 Antigravity。即使没有安装 `agy` CLI，也能从本机 Antigravity IDE 历史中选中一条聊天，读到对应的用户消息和回复。

## 历史对话从哪里来

复用 [Antigravity 读取器](../../src-tauri/src/agents/agy.rs)，IDE 和 CLI 共用一个名为 **Antigravity** 的浏览入口，内部键保持 `agy`。现有读取器扫描 `~/.gemini/antigravity/brain`（IDE）和 `~/.gemini/antigravity-cli/brain`（CLI），识别会话目录下 `.system_generated/logs/` 中的 `transcript.jsonl` 和 `transcript_full.jsonl`。因此，先验证现有读取链路，不以新建解析器作为完成条件。

列表展示可辨识的聊天标题；点击标题，按会话 ID 打开原对话。没有关联项目的聊天仍能找到。同一 ID 在两侧都有可读日志时沿用 CLI 优先的去重规则；空 CLI 目录不能遮住有效的 IDE 记录。只读浏览，不移动、改名、归档或改写源文件。本次不增加续聊、发送消息、独立计费系统或云同步。

## 入口如何排序

- **首次使用或没有有效偏好：Antigravity → Codex → Pi → Claude。** 四项默认开启，沿用最多开启四项、至少保留一项的规则；没有待恢复会话时，初始选中 Antigravity。
- **完整顺序：Antigravity → Codex → Pi → Grok → Kimi Code → opencode → Claude。** 未点名的三项保留当前相对顺序，仍可在设置中启用。Claude 在启用时始终最后。
- **已有有效偏好：保留启用集合，只重排可见项。** 例如只启用了 Claude、Pi、Antigravity 的用户，升级后看到 Antigravity → Pi → Claude，Codex 不会被自动打开。旧的超限配置沿用原先的保留策略，不能因展示排序变化而静默换掉保留的入口。
- 侧栏与欢迎页显示完整顺序中过滤后的启用项；设置的入口开关显示完整顺序。更新[可见性配置](../../src/settings.ts)时，区分展示顺序和旧配置的裁剪优先级。浏览入口用 [agent 元数据](../../src/agentMeta.ts)中的产品名，CLI 命令仍称 `agy`。

## 统计概览的范围

「全部 Agent」始终在最前，启用的产品随后按同一顺序显示。选择 Antigravity 时按本地 conversations/<UUID>.db 的生成记录统计调用和 Token；一次调用关联多个步骤仍只算一次。输入为未缓存部分，缓存读取另列，输出包含推理。同一 UUID 的 CLI/IDE 正文和计量互补；没有可用计量的正文只统计非空可见回复，工具或思考不算回复。Codex 同时读取会话目录及归档目录的 JSONL、Zstandard 压缩记录；按调用时间归属，以响应 ID 去重，避免把累计快照及新旧格式镜像再加一次。两者沿用查看器价格表；匹配时显示估算，未匹配的费用不显示为零。托盘与统计页共用新版 Codex 调用计量、去重和费用判定口径；托盘布局、支持的数据来源保持不变。

## 验收

| 场景 | 通过条件 |
| --- | --- |
| 首次打开 | 侧栏和欢迎页均显示四项默认顺序；设置里七项顺序正确。首次打开不需要先去设置启用 Antigravity。 |
| 升级并重新打开 | 合法的自定义启用集合不变；超过四项的旧配置保留与升级前相同的四项，再按新顺序显示。 |
| 只有 IDE 历史，没有 CLI | 用带已知标题、用户问题和模型回复的本地样本，从 Antigravity 列表点击标题能读到同一会话的正文，消息顺序正确，源文件内容不变。 |
| 混合历史与空目录 | 仅有 `transcript_full.jsonl` 的会话可读；同一 ID 不重复；CLI 目录为空时仍可打开 IDE 正文；无历史时显示空状态。 |
| 统计概览 | 「全部 Agent」之后按启用顺序列出产品；有用量账本时可按范围查看实际调用数、Token、每日活动及单会话；只有正文时单列可见回复且不显示伪计量。混合范围的未定价项目不显示零费用，合并项目只显示已知金额。 |
| 切换入口 | 能从 Antigravity 切到 Codex 原有默认／活动视图，再切到 Pi 和 Claude；改变入口次序不会打开另一产品的聊天。 |

实施时在 [可见性测试](../../test/settings.test.ts) 和读取器的隔离样本测试中覆盖上述规则；界面检查按 [AGENTS.md](../../AGENTS.md#verifying-the-running-ui) 操作。
