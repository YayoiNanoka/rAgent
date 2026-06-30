# 后续扩展备忘

本文档记录当前讨论过、但暂时不在本轮实现范围内的后续扩展。`docs/Todo.md` 仍然是版本执行清单；本文档只用于保存设计方向和待评估事项。

## Instruction 与 Prompt

- `InstructionProvider`：允许基于当前 context 动态生成 `system_prompt`。
- `GlobalInstruction`：根 agent 级别的全局提示词，作用于整个 agent tree。
- 更完整的模板语法：支持转义、artifact 引用、默认值、格式化规则。
- state 注入作用域：后续可区分 app/user/session/temp state。
- prompt processor 链：把 identity、toolset instruction、output schema instruction 等按顺序追加到模型请求。

## History 与 Context

- history 压缩或 summarization，避免 session events 太长。
- history window：按 token 数或 event 数截断。
- branch 支持：多 agent 或 parallel agent 下隔离同级 agent 的 history。
- 更细的 `include_contents` 策略，例如只包含当前 agent、只包含最近 N 轮。
- 对 partial event 的存储和回放策略做统一规范。

## Tool 系统

- `Toolset`：按当前 context 动态返回 tools。
- `ToolFilter` / `Predicate`：控制哪些工具暴露给模型。
- `FunctionTool` helper：从闭包或函数快速创建 tool。
- 静态 input/output schema 和参数校验。
- tool confirmation：执行敏感工具前请求用户确认。
- long running tool：支持 pending 状态和后续恢复。
- tool callbacks：before tool、after tool、on tool error。
- AgentTool：把一个 agent 包装成 tool。
- MCP toolset：从 MCP server 动态加载工具。

## Model 与配置

- `ModelFactory`：从 `ModelConfig` 创建具体 model。
- `AgentLoader`：从配置文件恢复 agent。
- Gemini adapter。
- CLI model adapter：通过外部命令调用模型，第一阶段可只支持纯文本，tool call 需要结构化 JSON 协议。
- generation config：temperature、top_p、max_tokens 等。
- token usage、finish reason、model version 等响应元数据。
- streaming model API。

## Agent 与 Runner

- sub agents 和 agent tree。
- transfer_to_agent：通过 event action 转交给目标 agent。
- workflow agents：sequential、loop、parallel。
- callback 生命周期：before/after agent、before/after model、on error。
- Runner streaming API：逐个 yield event，而不是一次性返回 `Vec<Event>`。
- context 从 clone snapshot 演进到只读 view 或 `Arc<Session>`，降低大 session 的复制成本。

## Session、Memory 与 Artifact

- database-backed session service。
- session event 查询过滤：按时间、数量、invocation、branch。
- MemoryService：把 session 加入长期记忆并支持语义搜索。
- ArtifactService：保存和加载文件、图片、大块内容。
- EventActions 增加 artifact delta、requested confirmations、escalate、long running tool ids。

## Runtime 与生产化

- HTTP server runtime。
- REST API：创建 session、发送消息、读取 events。
- SSE streaming。
- plugin 系统。
- telemetry/tracing。
- eval support。
- A2A / remote agent。

## Google ADK 对齐

- 整理 Google ADK Go public concepts 和 r_agent 当前概念的映射表。
- 明确哪些名称保持 Google ADK 风格，哪些名称采用 Rust idiomatic 写法。
- 定期对照 Google ADK 的 `InvocationContext`、`ToolContext`、`LLMAgent`、`Toolset`、`SessionService` 做差距清单。
