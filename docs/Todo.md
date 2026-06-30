# r_agent ADK Todo

目标：先实现一个最小可运行的 Rust ADK，再按版本逐步扩展到接近 Google ADK 的能力。

原则：

- 每个小版本都必须能独立运行或测试。
- 参考 Google ADK 的概念边界，不逐行翻译 Go 实现。
- 第一阶段功能要小，但核心边界要能继续长大。
- 优先保证 `Runner -> Agent -> Model/Tool -> Event -> Session` 主链路清楚。
- 每个版本完成后运行 `cargo check` 和对应测试。

## v0.0 项目骨架恢复

- [x] 创建 `src/lib.rs`，让项目先变成可编译的 Rust library。
- [x] 保留或补充最小 `src/main.rs`，用于后续手动跑 demo。
- [x] 建立基础模块目录：
  - [x] `content`
  - [x] `event`
  - [x] `session`
  - [x] `model`
  - [x] `tool`
  - [x] `agent`
  - [x] `llm_agent`
  - [x] `runner`
- [x] 补充基础错误类型，例如 `Error` / `Result<T>`。
- [x] 运行 `cargo check`，确认项目重新可编译。

## v0.1 内容与事件模型

- [x] 实现 `Role`：
  - [x] `User`
  - [x] `Model`
  - [x] `Tool`
- [x] 实现 `Content`，表示一条消息内容。
- [x] 实现 `Part`：
  - [x] 文本 part
  - [x] tool call part
  - [x] tool response part
- [x] 实现 `ToolCall`：
  - [x] call id
  - [x] tool name
  - [x] JSON 参数
- [x] 实现 `ToolResponse`：
  - [x] call id
  - [x] tool name
  - [x] JSON 结果
- [x] 实现 `LlmRequest` 和 `LlmResponse`。
- [x] 实现 `Event`：
  - [x] id
  - [x] invocation id
  - [x] author
  - [x] timestamp
  - [x] content
  - [x] actions
  - [x] partial 标记
- [x] 实现 `EventActions`：
  - [x] state delta
  - [x] transfer target 预留字段
  - [x] skip summarization 预留字段
- [x] 实现 `Event::is_final_response()`。
- [x] 为 `Event::is_final_response()` 写单元测试。

## v0.2 Session 与内存存储

- [x] 实现 `Session`：
  - [x] app name
  - [x] user id
  - [x] session id
  - [x] events
  - [x] state
- [x] 实现 `State`，第一版使用 `HashMap<String, serde_json::Value>`。
- [x] 定义 `SessionService` trait：
  - [x] create
  - [x] get
  - [x] list
  - [x] delete
  - [x] append_event
- [x] 实现 `InMemorySessionService`。
- [x] `append_event` 写入事件时合并 `EventActions.state_delta`。
- [x] 写测试覆盖：
  - [x] 创建 session
  - [x] 获取 session
  - [x] 追加 user event
  - [x] 追加 model event
  - [x] state delta 合并

## v0.3 Agent 与 Runner 主链路

- [x] 定义 `InvocationContext`：
  - [x] app name
  - [x] user id
  - [x] session id
  - [x] invocation id
  - [x] 当前 session
  - [x] 当前 agent 名称
  - [x] 用户输入
- [x] 定义 `Agent` trait：
  - [x] name
  - [x] description
  - [x] run
- [x] 实现 `CustomAgent`，允许用闭包或 handler 快速创建 agent。
- [x] 定义 `Runner`：
  - [x] app name
  - [x] root agent
  - [x] session service
  - [x] auto create session
- [x] 实现 `Runner::run`：
  - [x] 获取或创建 session
  - [x] 把用户输入写成 user event
  - [x] 创建 invocation context
  - [x] 调用 root agent
  - [x] 持久化 agent 产出的非 partial event
  - [x] 返回本轮 events
- [x] 写 end-to-end 测试：
  - [x] 用户输入进入 session
  - [x] custom agent 产出回复
  - [x] runner 持久化最终回复

## v0.4 Model 抽象与最小 LlmAgent

- [x] 定义 `Model` trait：
  - [x] name
  - [x] generate
- [x] 实现 `FakeModel`，用于测试固定模型响应。
- [x] 定义 `LlmAgentConfig`：
  - [x] name
  - [x] description
  - [x] system prompt
  - [x] model
- [x] 实现最小 `LlmAgent`：
  - [x] 从 session events 构造 `LlmRequest`
  - [x] 添加 system prompt
  - [x] 调用 model
  - [x] 把 `LlmResponse` 转成 agent event
- [x] 写测试覆盖：
  - [x] model 返回文本
  - [x] llm agent 产出 final event
  - [x] runner 能持久化 llm agent 的回复

## v0.5 Tool Calling Loop

- [x] 定义 `Tool` trait：
  - [x] name
  - [x] description
  - [x] input schema 可选
  - [x] run
- [x] 定义 `ToolContext`：
  - [x] invocation id
  - [x] session 只读信息
  - [x] event actions
- [x] 在 `LlmAgentConfig` 中加入 tools。
- [x] 模型请求中暴露 tool declarations。
- [x] `LlmAgent` 支持 model 返回 tool call。
- [x] tool call event 持久化到 session。
- [x] 执行匹配名称的 tool。
- [x] 生成 tool response event。
- [x] tool response event 进入下一轮 model request。
- [x] loop 直到 model 返回 final text。
- [x] 增加最大 step 限制，防止无限 tool loop。
- [x] 写 end-to-end 测试：
  - [x] fake model 第一次返回 tool call
  - [x] fake tool 返回 JSON 结果
  - [x] fake model 第二次返回最终答案
  - [x] session 中包含 user、tool call、tool response、final answer

## v0.6 Instruction 与 History 处理

- [x] 明确 `system_prompt` 的表示方式。
- [x] 支持 `include_contents`：
  - [x] none
  - [x] default
- [x] 从 session history 构造模型上下文。
- [x] 过滤 partial event。
- [x] 保留 tool call / tool response 的顺序。
- [x] 支持简单 state 注入：
  - [x] `{key}` 从 session state 读取
  - [x] `{key?}` 表示可选
- [x] 写测试覆盖：
  - [x] system_prompt 注入 state
  - [x] 缺失必需 state 时报错
  - [x] 可选 state 缺失时不报错
  - [x] history 顺序稳定

## v0.7 真实模型适配器

- [x] 选择第一个真实模型适配器：
  - [ ] Gemini adapter
  - [x] OpenAI-compatible adapter
- [x] 把内部 `Content` / `Part` 转换成目标 SDK 请求。
- [x] 把目标 SDK 响应转换回 `LlmResponse`。
- [x] 支持文本响应。
- [x] 支持 tool call 响应。
- [x] 支持基础错误转换。
- [x] 使用环境变量读取 API key。
- [x] 增加一个可手动运行的 CLI demo。
- [x] 集成测试默认跳过，只有设置 API key 时才运行。

## v0.8 Callback 生命周期

- [x] 增加 agent callbacks：
  - [x] before agent
  - [x] after agent
- [x] 增加 model callbacks：
  - [x] before model
  - [x] after model
  - [x] on model error
- [x] 增加 tool callbacks：
  - [x] before tool
  - [x] after tool
  - [x] on tool error
- [x] 明确 callback 的短路规则。
- [x] callback 可以修改 request、response 或 tool result。
- [x] 写测试覆盖：
  - [x] before model 返回缓存 response 时跳过真实 model
  - [x] before tool 返回结果时跳过真实 tool
  - [x] after tool 可以替换 tool result

## v0.9 Tool Schema 与 FunctionTool

- [x] 为 tool 增加 JSON schema 表达。
- [x] 使用 `serde_json::Value` 作为第一版参数和返回值。
- [x] 实现 `FunctionTool` helper。
- [x] 支持从闭包创建 tool。
- [x] 支持静态 input schema。
- [x] 支持静态 output schema。
- [x] tool 参数校验失败时返回结构化错误。
- [x] tool 执行 panic 或错误时转换成 `Result`。
- [x] 写测试覆盖：
  - [x] 参数合法时执行成功
  - [x] 参数缺失时报错
  - [x] tool 返回基础值时包装成 JSON 对象

## v0.10 多 Agent 基础

- [x] `Agent` 支持 sub agents。
- [x] agent tree 中按名称查找 agent。
- [x] Runner 根据 session history 选择继续运行的 agent。
- [x] 预留 branch 字段。
- [x] 实现 agent transfer action。
- [x] LlmAgent 可以通过 action 转交给目标 agent。
- [x] 写测试覆盖：
  - [x] root agent 查找子 agent
  - [x] agent transfer 后目标 agent 继续运行
  - [x] session event author 正确

## v0.11 Workflow Agents

- [x] 实现 `SequentialAgent`。
- [x] 实现 `LoopAgent`。
- [x] 明确 workflow agent 与 llm tool loop 的区别。
- [x] sequential agent 按顺序运行子 agent。
- [x] loop agent 支持 max iterations。
- [x] 写测试覆盖：
  - [x] sequential 顺序稳定
  - [x] loop 达到 max iterations 后停止
  - [x] sequential 中后续 agent 可以看到前序 agent 产生的临时 history
- [ ] `ParallelAgent` 延后实现；当前同步 trait 下不引入 async/runtime。

## v0.12 Artifact

- [x] 定义 `ArtifactService` trait：
  - [x] save
  - [x] load
  - [x] list
  - [x] load version
- [x] 实现 `InMemoryArtifactService`。
- [x] 在 `InvocationContext` / `ToolContext` 中暴露 artifact facade。
- [x] `EventActions` 记录 artifact delta。
- [x] 支持把大块 inline data 存为 artifact。
- [x] 写测试覆盖：
  - [x] 保存 artifact
  - [x] 加载最新版本
  - [x] artifact delta 写入 event

## v0.13 Memory

- [x] 定义 `MemoryService` trait：
  - [x] add session to memory
  - [x] search memory
- [x] 实现 `InMemoryMemoryService`。
- [x] 在 context 中暴露 memory facade。
- [x] 实现 `LoadMemoryTool` 或等价工具。
- [x] 写测试覆盖：
  - [x] session 可加入 memory
  - [x] query 可以检索到相关 memory
  - [x] tool 可以读取 memory

## v0.14 Plugin 系统

- [x] 定义 `Plugin` trait。
- [x] 实现 `PluginManager`。
- [x] 支持 run 级扩展点：
  - [x] on user message
  - [x] before run
  - [x] after run
  - [x] on event
- [x] 支持 agent 级扩展点：
  - [x] before agent
  - [x] after agent
- [x] 支持 model 级扩展点：
  - [x] before model
  - [x] after model
  - [x] on model error
- [x] 支持 tool 级扩展点：
  - [x] before tool
  - [x] after tool
  - [x] on tool error
- [x] 写测试覆盖：
  - [x] plugin 可以修改 user message
  - [x] plugin 可以提前结束 run
  - [x] plugin 可以修改 event

## v0.15 Streaming

- [x] 把 `Agent::run` 从返回 `Vec<Event>` 迁移或扩展为 stream。
- [x] 定义 streaming mode。
- [x] model adapter 支持 partial response。
- [x] partial event 不写入 session。
- [x] final event 写入 session。
- [x] 提供非 streaming 的兼容 API。
- [x] 写测试覆盖：
  - [x] partial event 被 yield
  - [x] partial event 不持久化
  - [x] final event 被持久化

## v0.16 Server Runtime

- [x] 实现最小 HTTP server。
- [x] 提供创建 session API。
- [x] 提供发送 message API。
- [x] 提供获取 session events API。
- [x] 支持 SSE 输出 event stream。
- [x] 增加一个 web / REST 示例。
- [x] 新增 async stream 核心链路：
  - [x] Agent async stream
  - [x] Model async stream
  - [x] Runner async stream
  - [x] LlmAgent async stream
- [x] OpenAI-compatible adapter 支持 streaming parser / aggregator。
- [x] partial event 不写入 session。
- [x] final event 写入 session。
- [x] 写集成测试覆盖：
  - [x] 创建 session
  - [x] 发送消息
  - [x] 获取事件
  - [x] SSE event stream
  - [x] async partial event 不持久化
  - [x] async tool loop 等待 final tool call

## v0.17 Tool Confirmation

- [ ] 定义 confirmation 数据结构。
- [ ] tool 支持声明是否需要确认。
- [ ] tool run 时可以请求确认。
- [ ] event actions 记录 requested confirmations。
- [ ] 用户确认后可以恢复执行对应 tool call。
- [ ] 写测试覆盖：
  - [ ] tool 请求确认时不执行真实动作
  - [ ] 用户拒绝时返回 rejected
  - [ ] 用户确认后继续执行

## v0.18 Long Running Tool

- [ ] tool 支持 long running 标记。
- [ ] event 支持 long running tool ids。
- [ ] long running tool 返回 pending 状态。
- [ ] 后续 function response 可以恢复原 invocation。
- [ ] 写测试覆盖：
  - [ ] long running tool event 被视为 final response
  - [ ] 后续 tool response 能接回原 agent

## v0.19 Telemetry

- [ ] 增加 tracing 抽象。
- [ ] 为 runner run 创建 span。
- [ ] 为 agent run 创建 span。
- [ ] 为 model generate 创建 span。
- [ ] 为 tool run 创建 span。
- [ ] 记录错误和 token usage。
- [ ] 默认实现可以是 no-op。
- [ ] 写测试覆盖：
  - [ ] no-op telemetry 不影响运行
  - [ ] test telemetry 能记录 span 顺序

## v0.20 接近 Google ADK 的兼容层

- [ ] 对照 Google ADK Go 的 public concepts 做差距清单。
- [ ] 整理 Rust ADK 与 Google ADK 的命名映射。
- [ ] 决定哪些能力保持 Rust idiomatic，不追求同名 API。
- [ ] 补齐缺失的核心模块：
  - [ ] remote agent
  - [ ] A2A
  - [ ] richer server runtime
  - [ ] database session service
  - [ ] cloud artifact backend
  - [ ] eval support
- [ ] 写迁移文档：
  - [ ] 从 MVP ADK 到完整 ADK 的模块演进
  - [ ] Google ADK 概念在 rAgent 中的对应关系

## 当前建议执行顺序

- [ ] 先完成 v0.0。
- [ ] 再连续完成 v0.1 到 v0.5，拿到第一个真正可运行的 ADK 内核。
- [ ] v0.6 到 v0.9 用来把 LlmAgent 变得实用。
- [ ] v0.10 到 v0.11 扩展多 agent。
- [ ] v0.12 到 v0.14 扩展长期能力和横切能力。
- [ ] v0.15 到 v0.19 做生产化能力。
- [ ] v0.20 再开始系统性对齐 Google ADK。

## 第一阶段完成标准

v0.0 到 v0.5 完成后，应能跑通下面的流程：

```text
用户输入
  -> Runner 写入 user event
  -> LlmAgent 调用 FakeModel
  -> FakeModel 返回 tool call
  -> LlmAgent 执行 FakeTool
  -> 写入 tool response event
  -> LlmAgent 再次调用 FakeModel
  -> FakeModel 返回 final answer
  -> Runner 写入 final event
  -> 测试断言 session history 完整
```

这条流程跑通后，rAgent 就不再只是 demo，而是已经有了 ADK 的核心骨架。
