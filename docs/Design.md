# r_agent 当前设计文档

本文档记录 `r_agent` 当前已经落地的设计。后续每完成一个小版本，都应同步更新本文档，让它始终反映代码中的真实结构和设计取舍

## 设计目标

`r_agent` 的目标是用 Rust 实现一个参考 Google ADK 思想的 Agent Development Kit。当前阶段不追求完整复刻 Google ADK，而是先建立最小、清晰、可测试的核心骨架。

当前主线是：

```text
Content / Part
  -> LlmRequest / LlmResponse
  -> Event / EventActions
  -> Session
  -> Runner
  -> Agent / LlmAgent / Tool loop
```

第一阶段的设计原则是：

- 功能小，但边界要能继续扩展。
- 参考 Google ADK 的概念，不逐行翻译 Go 实现。
- 内部数据结构优先保持 Rust idiomatic。
- server runtime 已提供最小 REST / SSE 能力；telemetry 已有第一版 no-op / test 抽象。
- 每个版本都必须有测试证明核心行为。

## 当前模块结构

当前 crate 名称是 `r_agent`。

源码模块：

```text
src/
  lib.rs
  main.rs
  error.rs
  content/
  event/
  model/
  session/
  artifact/
  memory/
  tool/
  agent/
  llm_agent/
  plugin/
  runner/
  server/
  telemetry/
  workflow/
```

当前已经有实际数据结构的模块是：

- `content`：消息内容模型。
- `model`：LLM 请求和响应边界、模型配置和模型工厂。
- `event`：ADK 内部事件模型。
- `session`：会话、状态、内存会话存储和数据库会话存储。
- `artifact`：运行产物存储抽象、内存实现和 context facade。
- `memory`：长期记忆存储抽象、内存实现和读取工具。
- `agent`：Agent 抽象、调用上下文、自定义 Agent 和 AgentLoader。
- `runner`：一次用户输入的运行编排。
- `llm_agent`：基于模型的最小 Agent 实现。
- `tool`：可被模型调用的工具抽象、工具运行上下文、Toolset 和工具注册表。
- `plugin`：全局插件接口和插件调度器。
- `server`：基于 axum 的最小 REST / SSE runtime。
- `telemetry`：运行观测抽象、no-op 实现和测试实现。
- `error`：基础错误类型和 `Result<T>` 别名。

## 阶段增量设计

本节用于记录每个 phase 完成后新增的设计。后续每完成一个 phase，都在这里追加对应小节，避免主文档只描述早期骨架。

### Phase 1：SDK 可用性补齐

Phase 1 的目标是把“手写代码组装一个 demo”的骨架，推进到“可以通过 loader/config/registry 组织 SDK 应用”的形态。

本阶段新增：

- `AgentLoader`：统一 agent 加载入口。
- `SingleAgentLoader` / `MultiAgentLoader`：分别支持单 root agent 和多 agent registry。
- `TomlAgentLoader`：从 TOML 配置构造第一版 `LlmAgent`。
- `ModelFactory` / `DefaultModelFactory`：从 `ModelConfig` 构造具体 `Model`。
- `GenerateContentConfig`：表达 temperature、top_p、max_output_tokens、stop_sequences 等通用生成参数。
- `Toolset` / `StaticToolset` / `FilterToolset`：支持根据 context 动态决定本轮暴露给模型的工具。
- `ToolRegistry` / `ToolsetRegistry`：让配置文件可以通过名称引用代码中注册的工具和工具集。
- scoped state：支持 `app:`、`user:`、`temp:` 状态作用域。
- `DatabaseSessionService<S: SessionStore>`：数据库版 session service 的通用上层实现。
- `SqliteSessionStore`：第一版 SQLite 存储后端。

本阶段也把 agent 持有方式从 `Box<dyn Agent>` 调整为 `Arc<dyn Agent>`，让 loader、runner、server 和多 agent registry 可以共享 agent 实例。

设计取舍：

- 配置文件第一版只支持 `LlmAgent`，不支持 workflow/custom/remote agent。
- model adapter 不给 Gemini 特殊优待，采用 protocol-based 扩展方向；当前 `DefaultModelFactory` 支持 `openai-compatible`。
- Toolset 只解决“本轮暴露哪些工具”，不实现 sandbox runtime。后续 sandbox 可以接在 tool visibility 校验之后、tool 执行之前。
- SQLite 是第一版测试和本地开发后端。`SessionStore` trait 用于后续接入 Postgres/MySQL/cloud store。

### Phase 2：LlmAgent 与 Tool 能力增强

Phase 2 的目标是增强 `LlmAgent` 的模型上下文、结构化输出、多 agent 转交和内置工具能力，让 SDK 更接近 Google ADK 的核心使用方式。

本阶段新增：

- `GlobalInstruction`：`LlmAgentConfig.global_instruction` 会在 agent 本地 `system_prompt` 之前进入本轮 system prompt。
- `InstructionProvider`：通过闭包基于 `InvocationContext` 和 session snapshot 动态生成 instruction。
- `InputSchema` / `OutputSchema` / `OutputKey`：表达 agent 输入输出约束，并支持把最终输出写入 state。
- OpenAI-compatible structured output：没有工具时使用 adapter 原生 `response_format`。
- `set_model_response` 内部工具：当 `OutputSchema` 和业务 tools 同时存在时，要求模型用内部工具提交最终结构化输出。
- `TransferPolicy`：控制 `transfer_to_agent` 是否暴露 sub agent、parent agent 和 peer agent。
- parent / peer relationship：`Runner` 会根据 agent tree 在 `InvocationContext` 中填充 parent 和 peers。
- request processor：`Tool` 增加 `process_request` 和 `is_model_visible` 默认扩展点。
- `PreloadMemoryTool`：作为不可见 request processor，在每次模型请求前用当前用户 query 搜索 memory，并注入 system prompt。
- `LoadArtifactsTool`：读取当前 session artifact，并在 request preprocessing 阶段把可用 artifact 名称注入 system prompt。
- `AgentTool`：把 agent 包装成可调用工具。
- `ExitLoopTool`：让模型显式结束当前 tool loop。
- parallel function calls 基础支持：同一个模型响应中的多个 tool call 会在下一轮模型请求前全部执行并进入 session。
- `LlmResponseMetadata`：支持 finish reason、model version、structured model error、citation 和 grounding metadata。

设计取舍：

- `PreloadMemoryTool` 不暴露为模型可调用 function tool，这一点贴近 Google ADK；它只在 request preprocessing 阶段运行。
- 当前 parallel function calls 是“同一轮多个工具调用全部执行”的语义，不保证真正并发执行。后续如果工具是 async，可再扩展为并发调度。
- `AgentTool` 第一版使用轻量 `InvocationContext` 调用被包装 agent，后续可以增强为更完整的上下文继承和 schema 配置。
- artifact instruction 第一版由 `LoadArtifactsTool::process_request` 实现，只注入当前 session 可用 artifact 名称，不把 artifact 内容自动塞进上下文。
- contents processor 已有 current-turn、partial 过滤、foreign agent event 转换，但 branch filtering、internal event filtering、history 压缩/摘要仍保留给后续阶段。

## content 模块

`content` 模块描述“消息本身长什么样”。它不负责运行逻辑，也不负责真正执行工具。

### Role

`Role` 表示一条消息由谁产生：

```rust
pub enum Role {
    User,
    Model,
    Tool,
}
```

含义：

- `User`：最终用户输入。
- `Model`：模型或 agent 生成的内容。
- `Tool`：工具执行后的返回内容。

`Role` 是 enum，不是 trait。它只是消息协议中的身份标记。

### Content

`Content` 表示一条消息：

```rust
pub struct Content {
    pub role: Role,
    pub parts: Vec<Part>,
}
```

一条消息使用 `Vec<Part>`，而不是单个 `String`，是为了支持非纯文本内容。现在支持文本、工具调用和工具结果，后续可以继续扩展文件、图片、音频等 part。

### Part

`Part` 表示消息中的一个片段：

```rust
pub enum Part {
    Text(String),
    ToolCall(ToolCall),
    ToolResponse(ToolResponse),
}
```

当前三种 part：

- `Text`：普通文本。
- `ToolCall`：模型请求调用某个工具。
- `ToolResponse`：工具执行后的结果。

### ToolCall

`ToolCall` 是模型请求调用工具时产生的数据：

```rust
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: serde_json::Value,
}
```

字段含义：

- `id`：本次工具调用 ID，用于和工具结果对应。
- `name`：工具名称，例如 `get_weather`。
- `args`：工具参数，使用 `serde_json::Value` 表示动态 JSON。

`ToolCall` 不是工具实现。真正可执行的工具后续会放在 `tool` 模块中。

### ToolResponse

`ToolResponse` 是工具执行后的结果：

```rust
pub struct ToolResponse {
    pub call_id: String,
    pub name: String,
    pub result: serde_json::Value,
}
```

字段含义：

- `call_id`：对应原始 `ToolCall.id`。
- `name`：工具名称。
- `result`：工具返回值，使用 `serde_json::Value` 表示动态 JSON。

## model 模块

`model` 模块描述 ADK 和底层 LLM 之间的数据边界。

### LlmRequest

```rust
pub struct LlmRequest {
    pub model: String,
    pub system_prompt: Option<String>,
    pub contents: Vec<Content>,
    pub tools: Vec<ToolDeclaration>,
    pub generate_content_config: Option<GenerateContentConfig>,
}
```

含义：

- `model`：目标模型名称。
- `system_prompt`：本次请求的系统提示词。
- `contents`：发给模型的上下文消息列表。
- `tools`：本次请求暴露给模型的工具声明。
- `generate_content_config`：本次请求的通用生成参数。

`LlmRequest` 不保存 `api_key` 或 `base_url`。这些是具体 model adapter 的连接配置，放在 `ModelConfig` 和具体 `Model` 实例中。

### LlmResponse

```rust
pub struct LlmResponse {
    pub content: Option<Content>,
    pub partial: bool,
    pub usage: Option<ModelUsage>,
}
```

含义：

- `content`：模型返回的主要内容。
- `partial`：是否是流式输出中的中间片段。
- `usage`：模型 token usage，当前包含 prompt、completion 和 total tokens。

当前先不加入 finish reason、model version、grounding metadata 等字段。这些属于后续真实模型适配和生产观测阶段的需求。

### ModelUsage

```rust
pub struct ModelUsage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub total_tokens: u64,
}
```

`ModelUsage` 是模型响应的一部分。`LlmAgent` 会在 telemetry model span 上记录 usage，但不会把它写入 session event。

### Model

```rust
pub trait Model: Send + Sync {
    fn name(&self) -> &str;
    fn generate(&self, request: LlmRequest) -> Result<LlmResponse>;
    fn generate_stream(&self, request: LlmRequest) -> LlmResponseStream<'_>;
    fn generate_async_stream(&self, request: LlmRequest) -> AsyncLlmResponseStream<'_>;
}
```

`Model` 是底层 LLM 的运行接口。`LlmAgent` 只依赖这个 trait，不关心具体模型来自哪个 provider。

`generate_stream` 是同步 iterator-like 响应流接口。`generate_async_stream` 是 async stream 接口，用于 server runtime 和真实 token streaming。默认 async 实现会包装同步 stream；真实 streaming model 可以覆盖它并返回多个 partial/final response。

### ModelConfig

`ModelConfig` 是模型配置数据，包含 provider、protocol、model、base url、api key 环境变量名等字段。它描述“如何创建一个模型”，但它本身不负责调用模型。

### GenerateContentConfig

`GenerateContentConfig` 是通用生成参数：

```rust
pub struct GenerateContentConfig {
    pub temperature: Option<f64>,
    pub top_p: Option<f64>,
    pub max_output_tokens: Option<u32>,
    pub stop_sequences: Vec<String>,
}
```

它放在 `LlmAgentConfig` 中，运行时进入 `LlmRequest.generate_content_config`。具体 model adapter 负责把这些通用字段转换成目标协议字段。例如 OpenAI-compatible adapter 会转换成 `temperature`、`top_p`、`max_tokens` 和 `stop`。

### ModelFactory

`ModelFactory` 把配置数据转换成可运行的模型实例：

```rust
pub trait ModelFactory: Send + Sync {
    fn create(&self, config: ModelConfig) -> Result<Box<dyn Model>>;
}
```

`DefaultModelFactory` 当前支持：

```text
protocol = "openai-compatible"
protocol = "openai-chat-completions"
```

后续新增 Anthropic、Gemini GenerateContent、CLI、custom HTTP 等协议时，应优先扩展 factory，而不是把 provider 分支写进 `LlmAgent`。

### FakeModel

`FakeModel` 是测试模型。它可以返回固定的 `LlmResponse`，也可以按顺序返回多轮响应，并记录收到过的 `LlmRequest`，用于测试 `LlmAgent` 是否正确构造模型请求和 tool loop。`FakeModel::new_stream` 用于测试 partial/final response stream。

### OpenAI-compatible adapter

`OpenAiCompatibleModel` 是第一个真实模型适配器。它实现 `Model` trait，并通过 OpenAI-compatible HTTP API 调用真实模型。

它负责在两种格式之间转换：

```text
r_agent: LlmRequest / Content / Part / ToolDeclaration
  <-> OpenAI-compatible: chat completions messages / tools / tool_calls
```

当前支持：

- 文本 user/model message。
- tool call request message。
- tool response message。
- OpenAI-compatible 文本响应转 `Part::Text`。
- OpenAI-compatible `tool_calls` 响应转 `Part::ToolCall`。
- OpenAI-compatible streaming text delta 转 partial `LlmResponse`。
- OpenAI-compatible streaming tool call arguments 在 adapter 内部聚合，final response 才暴露完整 tool call。
- 从 `ModelConfig.base_url` 读取 API 地址。
- 从 `ModelConfig.api_key_env` 指定的环境变量读取 API key。
- 基础 HTTP status、transport、JSON 解析错误转换。

目录结构：

```text
src/model/openai_compatible/
  mod.rs
  convert.rs
  model.rs
```

手动运行 demo 位于：

```text
examples/openai_compatible_demo.rs
```

它是命令行 demo，不是 CLI model adapter。CLI model adapter 指“通过外部命令调用模型”，目前仍放在后续扩展中。

## llm_agent 模块

`llm_agent` 模块把 agent、model、session history 和 tools 串起来。它负责构造 `LlmRequest`、调用模型、处理 tool call loop，并把模型响应转换成 event。

### LlmAgentConfig

核心字段：

```rust
pub struct LlmAgentConfig {
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    pub model: Box<dyn Model>,
    pub generate_content_config: Option<GenerateContentConfig>,
    pub tools: Vec<Box<dyn Tool>>,
    pub toolsets: Vec<Arc<dyn Toolset>>,
    pub sub_agents: Vec<Arc<dyn Agent>>,
    pub max_steps: usize,
    pub include_contents: IncludeContents,
    pub callbacks: LlmAgentCallbacks,
}
```

`system_prompt` 是 agent 的稳定系统提示词。它会进入 `LlmRequest.system_prompt`，不会混入 `contents`。

`tools` 是静态工具列表。`toolsets` 是动态工具提供器，`LlmAgent` 每次构造 `LlmRequest` 前都会根据当前 context 解析本轮 visible tools。

### LlmAgentCallbacks

`LlmAgentCallbacks` 是 `LlmAgent` 生命周期扩展点，当前通过闭包保存：

```rust
pub struct LlmAgentCallbacks {
    pub before_agent: Vec<BeforeAgentCallback>,
    pub after_agent: Vec<AfterAgentCallback>,
    pub before_model: Vec<BeforeModelCallback>,
    pub after_model: Vec<AfterModelCallback>,
    pub on_model_error: Vec<OnModelErrorCallback>,
    pub before_tool: Vec<BeforeToolCallback>,
    pub after_tool: Vec<AfterToolCallback>,
    pub on_tool_error: Vec<OnToolErrorCallback>,
}
```

callback 的插入点：

```text
before_agent
  -> before_model
  -> model.generate
  -> after_model / on_model_error
  -> before_tool
  -> tool.run
  -> after_tool / on_tool_error
after_agent
```

短路规则：

- `before_agent` 返回 content 时，跳过本次 agent 主流程，直接生成一个 agent event。
- `before_model` 返回 `LlmResponse` 时，跳过真实模型调用。
- `before_tool` 返回 JSON result 时，跳过真实工具调用。
- `on_model_error` 返回 `LlmResponse` 时，恢复模型错误。
- `on_tool_error` 返回 JSON result 时，恢复工具错误。
- `after_model` 可以替换模型响应。
- `after_tool` 可以替换工具结果。
- `after_agent` 可以追加一个 agent event。

### IncludeContents

```rust
pub enum IncludeContents {
    None,
    Default,
}
```

`IncludeContents::Default` 会把 session 中所有非 partial event 的 content 按原始顺序放入模型请求。

`IncludeContents::None` 只保留当前 `invocation_id` 对应的非 partial event content。它用于不希望旧历史影响当前模型请求的场景。

### History 构造

构造模型上下文时会：

- 过滤 `partial == true` 的 event。
- 保留 session event 的原始顺序。
- 保留 tool call 和 tool response 的相对顺序。
- 根据 `include_contents` 决定是否包含旧 invocation 的 history。

这保证 tool loop 中下一轮模型请求可以看到：

```text
User
Model ToolCall
Tool ToolResponse
```

### system_prompt state 注入

`system_prompt` 支持从 session state 注入简单占位符：

```text
{key}   必需值，缺失时报错。
{key?}  可选值，缺失时替换为空字符串。
```

如果 state value 是 JSON string，则注入字符串本身；其他 JSON 值使用 JSON 文本表示。

## artifact 模块

`artifact` 模块保存 agent / tool 产生的大块运行产物，例如文件、图片、二进制数据或较大的文本。`Event` 只记录 artifact 的名称和版本，不直接保存大块数据。

### Artifact

```rust
pub struct Artifact {
    pub mime_type: String,
    pub data: Vec<u8>,
}
```

当前 `Artifact` 是独立类型，后续可以和 `content::Part` 增加互转或合并。第一版用 `mime_type + bytes` 表示文本和二进制内容。

### ArtifactService

```rust
pub trait ArtifactService: Send + Sync {
    fn save(&self, request: SaveArtifactRequest) -> Result<SaveArtifactResponse>;
    fn load(&self, request: LoadArtifactRequest) -> Result<LoadArtifactResponse>;
    fn list(&self, request: ListArtifactsRequest) -> Result<ListArtifactsResponse>;
    fn load_version(&self, request: LoadArtifactRequest, version: i64) -> Result<LoadArtifactResponse>;
}
```

API 使用 Request / Response struct，方便后续增加 metadata、namespace、canonical uri 等字段。

### InMemoryArtifactService

`InMemoryArtifactService` 是第一版内存实现，按以下维度定位 artifact：

```text
app_name + user_id + session_id + name + version
```

同名 artifact 每次保存会产生新版本。`load` 默认读取最新版本，`load_version` 读取指定版本。

### ArtifactFacade

`ArtifactFacade` 绑定当前 invocation 的 app、user、session 和底层 service。`InvocationContext` 和 `ToolContext` 都通过 facade 访问 artifact。

`ToolContext::save_artifact` 会在保存成功后自动写入：

```rust
ctx.actions.artifact_delta["report.md"] = version;
```

这与 Google ADK 的 tracked artifact 思路一致：真实数据进入 artifact service，event actions 只记录本次保存了哪个 artifact 版本。

## memory 模块

`memory` 模块保存跨 session 的长期记忆。它和 `SessionService` 不同：session 是当前会话历史，memory 是按 `app_name + user_id` 作用域检索的历史信息。

### MemoryEntry

```rust
pub struct MemoryEntry {
    pub id: String,
    pub author: String,
    pub content: Content,
    pub timestamp: SystemTime,
}
```

第一版 memory entry 直接保存 event 中的文本内容、作者和时间。后续可以继续扩展 metadata、score、source session id 等字段。

### MemoryService

```rust
pub trait MemoryService: Send + Sync {
    fn add_session_to_memory(&self, session: Session) -> Result<()>;
    fn search_memory(&self, request: SearchMemoryRequest) -> Result<SearchMemoryResponse>;
}
```

`add_session_to_memory` 把一个 session 的非 partial 文本 event 摄入长期记忆。`search_memory` 按 query 检索当前 app 和 user 范围内的记忆。

### InMemoryMemoryService

`InMemoryMemoryService` 是第一版内存实现，内部按以下维度保存：

```text
app_name + user_id -> memory entries
```

当前搜索实现是简单关键词匹配，不是 embedding / vector search。它用于验证 ADK 内部边界，不作为生产级检索方案。

### MemoryFacade

`MemoryFacade` 绑定当前 invocation 的 app、user 和底层 service。`InvocationContext` 和 `ToolContext` 都通过 facade 搜索 memory。

### LoadMemoryTool

`LoadMemoryTool` 是内置工具，工具名为 `load_memory`。模型可以通过 tool call 传入 `query`，tool 再调用 `ToolContext::search_memory` 返回匹配的 memories。

## tool 模块

`tool` 模块描述“模型可以调用什么能力”。当前实现了静态工具、动态 Toolset、函数工具、tool schema、tool confirmation、long running tool 和 transfer tool。

### Tool

```rust
pub trait Tool {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn input_schema(&self) -> Option<&serde_json::Value>;
    fn output_schema(&self) -> Option<&serde_json::Value>;
    fn is_long_running(&self) -> bool;
    fn confirmation(&self, args: &serde_json::Value) -> Option<ToolConfirmation>;
    fn run(&self, ctx: &mut ToolContext, args: serde_json::Value) -> Result<serde_json::Value>;
}
```

`Tool` 可以直接挂在 `LlmAgentConfig.tools` 下，也可以由 `Toolset` 动态返回。`LlmAgent` 每轮都会解析当前 visible tools，并把它们转换成 `ToolDeclaration` 暴露给模型。

`confirmation` 默认返回 `None`。如果工具返回 `Some(ToolConfirmation)`，`LlmAgent` 会先生成确认请求事件，而不是立即执行真实工具动作。

`is_long_running` 默认返回 `false`。如果工具返回 `true`，`LlmAgent` 会把该工具的首次 `ToolResponse` 标记为 pending/final 语义，结束当前 run，等待后续外部 `ToolResponse` 接回 session history。

### ToolContext

```rust
pub struct ToolContext {
    pub invocation_id: String,
    pub tool_call_id: Option<String>,
    pub session_snapshot: Session,
    pub actions: EventActions,
    pub confirmation: Option<ToolConfirmation>,
    pub artifacts: ArtifactFacade,
    pub memory: MemoryFacade,
}
```

`ToolContext` 是工具执行环境。工具可以读取当前 session 快照，也可以通过 `actions.state_delta` 写入状态变更。状态变更会随着 tool response event 持久化进 session。

工具也可以通过 `save_artifact` 保存运行产物。保存成功后，`ToolContext` 会自动把 artifact 版本记录到 `actions.artifact_delta`。

工具可以通过 `search_memory` 搜索当前 app/user 范围内的长期记忆。`LoadMemoryTool` 就是基于这个能力实现的内置工具。

工具可以调用 `request_confirmation` 请求用户确认。该方法会把确认请求写入 `actions.requested_tool_confirmations`，并返回 confirmation-required 错误，让上层暂停真实工具执行。

### FunctionTool

`FunctionTool` 用闭包快速创建工具，避免每个简单工具都手写 struct 和 `impl Tool`。

示例：

```rust
let tool = FunctionTool::new("get_weather", "Gets weather for a city.", |_, args| {
    Ok(json!({
        "forecast": "sunny",
        "city": args["city"],
    }))
})
.with_input_schema(json!({
    "type": "object",
    "required": ["city"]
}))
.with_output_schema(json!({
    "type": "object",
    "properties": {
        "forecast": { "type": "string" }
    }
}));
```

当前 `FunctionTool` 使用 `serde_json::Value` 作为参数和返回值。执行时会：

- 根据 input schema 做最小参数校验。
- 把 handler panic 转换成 `Result::Err`。
- 把非 object 返回值包装成 `{ "result": value }`。
- 通过 `with_confirmation` 声明执行前需要用户确认。
- 通过 `with_long_running` 声明工具会启动长任务。

### Tool confirmation

`ToolConfirmation` 描述一次工具确认请求：

```rust
pub struct ToolConfirmation {
    pub hint: String,
    pub confirmed: Option<bool>,
    pub payload: serde_json::Value,
}
```

当前确认流程：

```text
Model -> 原始 ToolCall
LlmAgent -> adk_request_confirmation ToolCall
User/Client -> adk_request_confirmation ToolResponse { confirmed: true/false }
LlmAgent -> 恢复原始 ToolCall，或返回 rejected ToolResponse
```

确认请求使用特殊工具名 `adk_request_confirmation`。这个名字不会作为普通业务工具暴露给模型，而是 ADK 内部用来把“等待用户确认”表达成标准 `ToolCall` / `ToolResponse` history。

确认请求 event 会写入 `EventActions.requested_tool_confirmations`，key 是原始 `ToolCall.id`。用户确认后，`LlmAgent` 从 session history 中找到对应 confirmation response，再恢复原始 tool call 执行。用户拒绝时不会执行真实工具动作，而是生成结构化 rejected tool response。

### Long running tool

Long running tool 表示工具动作已经启动，但最终结果不会在当前 run 内完成。

当前流程：

```text
Model -> ToolCall
Tool -> ToolResponse { status: "pending", ... }
LlmAgent -> 标记 EventActions.long_running_tool_ids，结束当前 run
External runtime / Client -> 后续提交同 call_id 的 ToolResponse { status: "completed", ... }
LlmAgent -> 从 session history 继续构造 LlmRequest，让模型生成最终回答
```

`LlmAgent` 不负责后台调度、轮询或等待长任务完成。它只负责把 pending event 持久化，并确保后续同一个 `tool_call_id` 的 tool response 能进入模型上下文。

Long running tool response event 会设置：

```rust
actions.long_running_tool_ids.push(tool_call.id.clone());
actions.skip_summarization = true;
```

因此该 event 会被视为本轮 final response，但它表示“任务已启动/挂起”，不是业务结果已经完成。

### Tool schema

当前只实现最小 JSON schema 校验：

```text
type == "object" 时，参数必须是 object。
required 中列出的字段必须存在。
```

这不是完整 JSON Schema 实现。完整类型校验、嵌套校验和输出校验放到后续版本。

### TransferToAgentTool

`TransferToAgentTool` 是内置转交工具，工具名固定为 `transfer_to_agent`。它接收 `agent_name` 参数，执行时写入：

```rust
ctx.actions.transfer_to_agent = Some(agent_name)
```

这个 tool 不直接调用目标 agent。目标 agent 的查找和继续运行由 `Runner` 处理。

### ToolDeclaration

`ToolDeclaration` 是暴露给模型的工具声明，包含 name、description、可选 input schema 和可选 output schema。

### Toolset

`Toolset` 是工具集合提供器：

```rust
pub trait Toolset: Send + Sync {
    fn name(&self) -> &str;
    fn tools(&self, ctx: &ToolsetContext) -> Result<Vec<Arc<dyn Tool>>>;
}
```

`ToolsetContext` 包含当前 app、user、session、invocation、agent 名称和 session 快照。Toolset 可以根据这些信息动态决定本轮返回哪些工具。

当前有：

- `StaticToolset`：固定返回一组工具。
- `allowed_tools_predicate`：根据工具名构造 predicate。
- `filter_toolset`：用 predicate 包装已有 Toolset。

动态工具解析流程：

```text
LlmAgent
  -> resolve_tools(ctx, session_snapshot)
  -> static tools + toolsets.tools(ctx)
  -> 去重并生成 ToolDeclaration
  -> 放入 LlmRequest.tools
  -> model 返回 ToolCall
  -> 只允许执行本轮 visible tools 中存在的工具
```

因此 tool visibility 不是由 LLM 决定，而是由 ADK runtime 根据 context 和配置决定。

### ToolRegistry

`ToolRegistry` 和 `ToolsetRegistry` 用于配置加载。TOML 配置只能引用工具名，不能直接写 Rust 闭包，所以 loader 通过 registry 把名称解析为真实工具对象。

## event 模块

`event` 模块描述 ADK 运行过程中发生的一件事。它比 `Content` 多了运行时元数据和副作用。

### Event

```rust
pub struct Event {
    pub id: String,
    pub invocation_id: String,
    pub branch: Option<String>,
    pub author: String,
    pub timestamp: SystemTime,
    pub content: Option<Content>,
    pub actions: EventActions,
    pub partial: bool,
}
```

字段含义：

- `id`：事件 ID。
- `invocation_id`：本次用户请求对应的一次 invocation ID。
- `branch`：预留给 workflow / parallel agent 的分支标记，当前先不实现分支隔离。
- `author`：事件作者，例如 `user`、agent 名称或 tool 名称。
- `timestamp`：事件创建时间，当前使用 `std::time::SystemTime`。
- `content`：事件携带的消息内容。
- `actions`：事件带来的副作用。
- `partial`：是否是 streaming 中间事件。

### timestamp

`timestamp` 是事件时间戳。

当前内部类型使用：

```rust
std::time::SystemTime
```

原因：

- 标准库类型，不额外引入时间库。
- 有明确时间语义，适合比较和排序。
- 后续做 JSON API 或持久化时，可以再转换成 RFC3339 字符串或 Unix timestamp milliseconds。

### partial

`partial` 表示这个 event 是否是流式输出中的中间片段。

例如 streaming 输出可能是：

```text
partial: true   "上海"
partial: true   "上海现在"
partial: false  "上海现在 30 度。"
```

`partial = true` 的 event 后续通常只用于 UI 展示，不应写入 session history。完整的 `partial = false` event 才适合持久化。

当前 v0.1 还没有实现 streaming，但 `partial` 已经会参与 `Event::is_final_response()` 的判断。

## EventActions

`EventActions` 表示某个 event 带来的副作用：

```rust
pub struct EventActions {
    pub state_delta: Map<String, Value>,
    pub artifact_delta: HashMap<String, i64>,
    pub requested_tool_confirmations: HashMap<String, ToolConfirmation>,
    pub long_running_tool_ids: Vec<String>,
    pub transfer_to_agent: Option<String>,
    pub skip_summarization: bool,
}
```

字段含义：

- `state_delta`：事件对 session state 的修改。v0.2 `append_event` 会合并它。
- `artifact_delta`：事件保存 artifact 后记录的 artifact 版本变化。
- `requested_tool_confirmations`：事件请求用户确认的工具调用。
- `long_running_tool_ids`：事件启动但尚未完成的长任务 tool call id。
- `transfer_to_agent`：当前事件请求把控制权转交给目标 agent。
- `skip_summarization`：表示这个 event 可以直接视为最终事件，不需要再交给模型总结。

### transfer_to_agent

`transfer_to_agent` 表示当前 agent 决定把控制权交给另一个 agent。

例如：

```text
root_agent -> weather_agent
```

这个字段不是消息内容，而是运行控制指令，因此放在 `EventActions` 中。

当前 `LlmAgent` 使用 `transfer_to_agent` tool 触发转交。模型先产生 tool call，tool 执行时写入 `ToolContext.actions.transfer_to_agent`，随后 `Runner` 根据 event action 找到目标 agent 并继续运行。

### skip_summarization

普通工具链路通常是：

```text
Model: call tool
Tool: result JSON
Model: summarize result into final answer
```

如果某个 event 设置了 `skip_summarization = true`，表示不需要再走最后一步总结，这个 event 可以直接结束当前轮。

## EventKind 与事件类型推导

当前没有在 `Event` 里存储 `event_type` 字段，而是提供派生方法：

```rust
pub enum EventKind {
    UserMessage,
    ModelToolCall,
    ToolResponse,
    ModelResponse,
    Unknown,
}
```

使用：

```rust
event.kind()
```

这样做的原因是避免重复状态。因为 `Content.role` 和 `Part` 已经能表达事件类型，如果再存一个 `event_type` 字段，可能出现不一致。

推导规则：

```text
没有 content              -> Unknown
包含 ToolCall part        -> ModelToolCall
包含 ToolResponse part    -> ToolResponse
Role::User                -> UserMessage
Role::Model               -> ModelResponse
Role::Tool                -> ToolResponse
```

## Event::is_final_response()

`Event::is_final_response()` 判断某个 event 是否可以作为当前 agent 本轮的最终响应。

当前规则：

```text
skip_summarization = true -> final
partial = true            -> not final
没有 content              -> not final
包含 ToolCall             -> not final
包含 ToolResponse         -> not final
其他普通内容              -> final
```

这条规则服务于后续 LLM tool loop：

```text
模型返回普通文本       -> 可以结束
模型返回工具调用       -> 需要执行工具
工具返回结果           -> 需要继续交给模型总结
streaming 中间片段     -> 不能结束
```

## session 模块

`session` 模块负责保存一条对话线程中的事件历史和当前状态。

### Session

```rust
pub struct Session {
    pub app_name: String,
    pub user_id: String,
    pub id: String,
    pub events: Vec<Event>,
    pub state: State,
}
```

字段含义：

- `app_name`：应用名称。
- `user_id`：用户 ID。
- `id`：session ID。
- `events`：这条 session 中按追加顺序保存的事件历史。
- `state`：当前 session 的键值状态。

### State

```rust
pub type State = HashMap<String, serde_json::Value>;
```

第一版使用 `HashMap<String, Value>` 表示 session 状态。它和 `events` 不同：`events` 记录发生过什么，`state` 记录当前保存了什么。

当前支持 scoped state key：

```text
app:   app 级状态，跨用户和 session 共享。
user:  user 级状态，同一 app + user 下跨 session 共享。
temp:  临时状态，不持久化到 session state 或 event state_delta。
其他 key：session 级状态，只属于当前 session。
```

`temp:` 的语义是本轮运行内部临时值。`append_event` 时会过滤掉 `temp:` state delta，避免它进入持久化状态和事件历史。

### SessionService

`SessionService` 是会话存储接口：

```rust
pub trait SessionService: Send + Sync {
    fn create(&self, ...);
    fn get(...);
    fn list(...);
    fn delete(&self, ...);
    fn append_event(&self, ...);
}
```

`Runner` 依赖这个 trait，而不是依赖某个具体存储实现。写操作使用 `&self`，具体 service 负责内部并发控制。

### InMemorySessionService

`InMemorySessionService` 是 `SessionService` 的内存实现，内部使用：

```rust
Arc<RwLock<HashMap<SessionKey, Session>>>
```

`SessionKey` 由 `app_name`、`user_id`、`session_id` 组成，用来唯一定位一条 session。

`append_event` 会做两件事：

```text
1. 把 event 追加到 session.events
2. 把 event.actions.state_delta 合并到 session.state
```

对于 scoped state：

- `app:` 会进入 app 级共享 state。
- `user:` 会进入 app + user 级共享 state。
- session key 会进入当前 session state。
- `temp:` 会被丢弃。

### DatabaseSessionService

`DatabaseSessionService<S: SessionStore>` 是数据库版 session service 的通用上层实现。它仍然实现 `SessionService`，因此 `Runner` 不需要关心底层是内存、SQLite 还是未来的 Postgres/cloud store。

第一版底层实现是 `SqliteSessionStore`：

```text
SessionService
  -> DatabaseSessionService<S: SessionStore>
    -> SqliteSessionStore
```

SQLite 存储内容：

- `sessions`：session 元数据和 session state 快照。
- `events`：按追加顺序保存 event JSON。
- `app_states`：app scoped state。
- `user_states`：user scoped state。

`events` 是历史事实，`state_json` 是当前状态快照。`append_event` 在事务里插入 event、合并 state delta，并更新 state snapshot。

## agent 模块

`agent` 模块定义 Agent 的统一运行协议。

### InvocationContext

```rust
pub struct InvocationContext {
    pub app_name: String,
    pub user_id: String,
    pub session_id: String,
    pub invocation_id: String,
    pub session_snapshot: Session,
    pub agent_name: String,
    pub user_input: Content,
    pub artifacts: ArtifactFacade,
    pub memory: MemoryFacade,
    pub plugin_manager: PluginManager,
}
```

`session_snapshot` 是当前 invocation 创建时的 session 快照，不是长期持有的 session 存储本体。`artifacts` 是当前 session 绑定的 artifact facade，用于读取或保存运行产物。`memory` 是当前 app/user 绑定的长期记忆 facade，用于跨 session 搜索。`plugin_manager` 是当前运行链路的全局插件调度器。

### Agent

```rust
pub trait Agent: Send + Sync {
    fn name(&self) -> &str;
    fn description(&self) -> &str;
    fn sub_agents(&self) -> &[Arc<dyn Agent>];
    fn run(&self, ctx: InvocationContext) -> Result<Vec<Event>>;
    fn run_stream(&self, ctx: InvocationContext) -> EventStream<'_>;
    fn run_async_stream(&self, ctx: InvocationContext) -> AsyncEventStream<'_>;
}
```

`run_stream` 是同步 iterator-like 事件流接口，返回 `Iterator<Item = Result<Event>>`。`run_async_stream` 是 async stream 接口，用于 server SSE 和真实模型 streaming。`run` 是兼容 API，默认收集事件结果并返回 `Vec<Event>`。

`find_agent(root, name)` 会从 agent tree 中按名称递归查找 agent。`Runner` 使用它处理 agent transfer 和 session history 续跑。

### AgentLoader

`AgentLoader` 是 agent 加载入口：

```rust
pub trait AgentLoader: Send + Sync {
    fn list_agents(&self) -> Result<Vec<String>>;
    fn load_agent(&self, name: &str) -> Result<Arc<dyn Agent>>;
    fn root_agent(&self) -> Result<Arc<dyn Agent>>;
}
```

当前实现：

- `SingleAgentLoader`：包装一个 root agent。
- `MultiAgentLoader`：按名称管理多个 agent。
- `TomlAgentLoader`：从 TOML 配置构造 `LlmAgent` tree。

agent tree 中的 name 必须唯一。`validate_agent_names` 会递归检查重复名称，避免 transfer 或 loader lookup 产生歧义。

### CustomAgent

`CustomAgent` 用闭包创建 Agent，主要用于测试、demo 和自定义逻辑。它支持通过 `with_sub_agent` / `with_sub_agents` 挂载子 agent。

## llm_agent 模块

`llm_agent` 模块提供最小的模型 Agent 实现。

### LlmAgentConfig

```rust
pub struct LlmAgentConfig {
    pub name: String,
    pub description: String,
    pub system_prompt: String,
    pub model: Box<dyn Model>,
    pub generate_content_config: Option<GenerateContentConfig>,
    pub tools: Vec<Box<dyn Tool>>,
    pub toolsets: Vec<Arc<dyn Toolset>>,
    pub sub_agents: Vec<Arc<dyn Agent>>,
    pub max_steps: usize,
    pub include_contents: IncludeContents,
    pub callbacks: LlmAgentCallbacks,
}
```

`system_prompt` 是这个 Agent 的系统提示词。运行时它会进入 `LlmRequest.system_prompt`，不会混入 `contents`。

### LlmAgent

`LlmAgent` 实现 `Agent` trait。当前 `run` 流程：

```text
1. 执行 plugin before_agent，然后执行 agent callbacks
2. 从 ctx.session_snapshot.events 构造 LlmRequest
3. 执行 plugin before_model，然后执行 model callbacks
4. 同步路径调用 model.generate_stream(request)，async 路径调用 model.generate_async_stream(request)，或由 callback 短路返回 LlmResponse
5. 执行 model error / after model 的 plugin 和 callbacks
6. 把每个 LlmResponse 包装成 model event
7. 如果模型返回 tool call，则执行 plugin/tool callbacks 和 tool.run
8. 把 tool result 包装成 tool response event，进入下一轮模型请求
9. 如果 tool event 带有 `actions.transfer_to_agent`，立即返回本轮 events 交给 Runner 处理转交
10. 没有 tool call 时执行 after_agent callbacks 和 plugin after_agent，并返回本轮 events
```

`LlmAgent` 当前支持有限步数的 tool calling loop，通过 `max_steps` 防止无限循环。

当模型返回 `partial = true` 的响应时，`LlmAgent` 会生成 partial event 并返回给调用方，但不会把它加入临时 session snapshot，也不会基于 partial event 触发 tool call。只有 final event 会进入后续 history / tool loop。

当 `LlmAgentConfig.sub_agents` 非空时，`LlmAgent` 会自动暴露 `transfer_to_agent` tool。该 tool 的 input schema 会把可转交的子 agent 名称放入 `agent_name` 枚举。

## workflow 模块

`workflow` 模块提供程序驱动的 agent 编排。它和 `LlmAgent` 的 tool loop 不同：

```text
LlmAgent tool loop 由模型决定是否调用工具、调用哪个工具、何时结束。
Workflow agent 由代码结构决定子 agent 的执行顺序和次数。
```

### SequentialAgent

`SequentialAgent` 按顺序运行所有 sub agents：

```text
agent_a -> agent_b -> agent_c
```

每个子 agent 运行后，它产生的非 partial events 会追加到临时 `session_snapshot`，因此后续子 agent 可以看到前序子 agent 的输出。真正的持久化仍由 `Runner` 负责。

### LoopAgent

`LoopAgent` 在 `max_iterations` 次循环内重复运行 sub agents：

```text
max_iterations = 2, sub_agents = [agent_a, agent_b]
运行顺序: agent_a -> agent_b -> agent_a -> agent_b
```

当前只支持固定最大迭代次数，不实现模型驱动停止条件。若某轮子 agent 产生 `actions.transfer_to_agent`，loop 会停止并把事件交还给 `Runner` 处理转交。

### ParallelAgent

当前没有实现 `ParallelAgent`。现有核心 trait 仍是同步接口，暂不引入 async runtime 或线程并发要求。`Event.branch` 已预留给后续 parallel / workflow branch 隔离。

## plugin 模块

`plugin` 模块提供全局中间件机制。它不替代 `LlmAgentCallbacks`，而是作为 Runner 持有的全局扩展点，覆盖 run、agent、model、tool 生命周期。

### Plugin

`Plugin` trait 为所有 hook 提供默认 no-op 实现。插件只需要实现自己关心的 hook。

当前支持：

```text
run:   on_user_message / before_run / after_run / on_event
agent: before_agent / after_agent
model: before_model / after_model / on_model_error
tool:  before_tool / after_tool / on_tool_error
```

其中 `before_*` 和 error hook 可以返回 `Some(...)` 来短路后续流程，例如跳过真实 model 调用或 tool 执行。`on_user_message` 和 `on_event` 通过可变引用直接修改输入或 event。

### PluginManager

`PluginManager` 按注册顺序执行插件 hook，并检查插件名称不能重复。它是可 clone 的轻量句柄，内部共享同一组插件，因此可以放入 `InvocationContext` 并传给 `LlmAgent`。

## telemetry 模块

`telemetry` 模块提供 ADK 自己的运行观测抽象。它不直接绑定 `tracing` crate 或 OpenTelemetry；后续可以通过 adapter 接入这些后端。

### Telemetry

```rust
pub trait Telemetry: Send + Sync {
    fn start_span(&self, name: &'static str, attributes: SpanAttributes) -> SpanId;
    fn end_span(&self, span_id: SpanId);
    fn record_error(&self, span_id: SpanId, error: &Error);
    fn record_model_usage(&self, span_id: SpanId, usage: &ModelUsage);
}
```

当前 span 名称：

```text
runner.run
agent.run
model.generate
tool.run
```

`Runner` 持有 `Arc<dyn Telemetry>`，并把它放入 `InvocationContext`。`LlmAgent` 通过 context 记录 model/tool span。

### NoopTelemetry

`NoopTelemetry` 是默认实现。它会分配 span id，但不记录任何内容，因此不会影响默认运行行为。

### TestTelemetry

`TestTelemetry` 用于测试。它记录 span start/end、error 和 model usage，测试可以断言 span 顺序和 usage 是否被记录。

## runner 模块

`Runner` 负责一次用户输入的外层编排。

```rust
pub struct Runner<S: SessionService> {
    pub app_name: String,
    pub root_agent: Arc<dyn Agent>,
    pub session_service: S,
    pub auto_create_session: bool,
    pub artifact_service: Arc<dyn ArtifactService>,
    pub memory_service: Arc<dyn MemoryService>,
    pub plugin_manager: PluginManager,
    pub telemetry: Arc<dyn Telemetry>,
}
```

`session_service` 使用泛型 `S: SessionService`，这样 Runner 不绑定某个具体存储实现。`artifact_service`、`memory_service` 和 `telemetry` 使用 trait object，和 Google ADK 中 Runner 持有 service interface 的设计更接近。`plugin_manager` 是全局插件调度器。`root_agent` 使用 `Arc<dyn Agent>`，这样 Runner、AgentLoader、server runtime 和多 agent registry 可以共享同一个 agent 实例。

### Runner::run / run_async_stream

当前 `Runner::run` 是非 streaming 兼容 API，内部会收集 `Runner::run_stream` 的结果。`Runner::run_stream` 返回同步 iterator-like `EventStream`。

`Runner::run_async_stream` 是 async 事件流接口。它会在运行过程中逐个 yield event，partial event 只输出不持久化，final event 会写入 session。server SSE 使用这个接口输出 Event-based SSE。

当前主流程：

```text
1. 获取 session；如果不存在且 auto_create_session=true，则创建 session
2. 创建带有 artifact / memory / plugin manager 的 InvocationContext
3. 执行 plugin on_user_message，允许修改用户输入
4. 把用户输入包装成 user event，执行 plugin on_event 后写入 session
5. 执行 plugin before_run，允许提前返回
6. 根据 session history 选择当前要运行的 agent，同步路径调用 agent.run_stream(ctx)，async 路径调用 agent.run_async_stream(ctx)
7. agent 返回的 event 先执行 plugin on_event，再持久化非 partial event
8. 如果 event.actions.transfer_to_agent 指向目标 agent，则继续运行该 agent
9. 执行 plugin after_run，返回本轮 events
```

`partial = true` 的 agent event 会返回给调用方，但不会写入 session history。

### StreamingMode

```rust
pub enum StreamingMode {
    None,
    Sse,
}
```

当前 `StreamingMode` 是运行配置字段。SSE server 路径使用 `run_async_stream` 输出事件。

session history 续跑规则当前很简单：Runner 倒序查看 session events，优先使用最近的 `transfer_to_agent` 目标；否则使用最近一个能在 agent tree 中找到的非 user event author；都找不到时回到 root agent。

## server 模块

`server` 模块提供基于 `axum` 的最小 HTTP runtime。

### DTO

server 层使用独立 DTO，不直接把内部结构原样暴露给 HTTP API：

```text
CreateSessionRequest
SendMessageRequest
ContentDto
PartDto
EventActionsDto
EventResponse
```

`EventResponse.timestamp` 使用 RFC3339 字符串表示。

### REST API

当前提供：

```text
POST /sessions
POST /messages
GET  /sessions/:user_id/:session_id/events
POST /messages/stream
```

`POST /messages` 返回本轮 event list。`POST /messages/stream` 返回 SSE。

### Event-based SSE

SSE 使用 event-based 格式，每个 frame 对应一个 `EventResponse`：

```text
event: event
data: <EventResponse JSON>
```

错误使用：

```text
event: error
data: {"error":"..."}
```

SSE 会输出 partial 和 final event。partial event 不写入 session，final event 写入 session。
