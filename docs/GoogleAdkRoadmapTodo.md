# Google ADK 对齐路线 TODO

目标：在当前 `r_agent` 核心骨架已经完成的基础上，逐步补齐 Google ADK 已有但我们还缺失的主要能力。

原则：

- 先补横向基础能力，再补单点高级能力。
- 优先实现能让 SDK 更好用、更可配置、更可持久化的模块。
- 不追求一次性完整复刻 Google ADK，按阶段逐步靠近。
- 每个阶段完成后，需要更新 `docs/GoogleAdkGap.md` 和设计文档。

## Phase 1：SDK 可用性补齐

- [x] 实现 `AgentLoader` 抽象。
- [x] 实现 `SingleAgentLoader` / `MultiAgentLoader`。
- [x] 实现从 TOML 配置文件构造 `LlmAgent`。
- [x] 约定正式 agent 配置目录：`configs/agents/`。
- [x] 提供默认 agent 配置：`configs/agents/default.toml`。
- [x] 实现 `ModelFactory`，支持从 `ModelConfig` 构造 model。
- [x] 系统化 agent name 唯一性校验。
- [x] 扩展 `LlmAgentConfig`，加入 `GenerateContentConfig`。
- [x] 实现 `Toolset` 抽象。
- [x] 支持 dynamic tools，根据 context 动态返回可用工具。
- [x] 支持 tool predicate / filter。
- [x] 实现 scoped state key：
  - [x] `app:`
  - [x] `user:`
  - [x] `temp:`
- [x] 实现 temp state cleanup。
- [x] 实现数据库版 `SessionService`。
- [x] 实现 SQLite 版 `SessionStore`。
- [x] 保留 protocol-based model adapter 方向，当前支持 `openai-compatible`。

说明：本阶段不实现 Gemini adapter。`r_agent` 参考 Google ADK 的设计思想，但模型适配优先按协议扩展，而不是给某个供应商特殊优待。

## Phase 2：LlmAgent 与 Tool 能力增强

- [x] 支持 `InstructionProvider`。
- [x] 支持 `GlobalInstruction`。
- [x] 支持 artifact instruction 注入。
- [x] 支持 `InputSchema`。
- [x] 支持 `OutputSchema`。
- [x] 支持 `OutputKey`，把模型最终输出写入 state。
- [x] 支持 OpenAI-compatible 原生 structured output 请求格式。
- [x] 实现 `set_model_response` 内部工具，用作 `OutputSchema + tools` 场景的 fallback。
- [x] 支持 transfer parent / peer policy。
- [x] 实现基础 contents processor。
- [x] `include_contents = "none"` 改为 current-turn 语义。
- [x] 支持 foreign agent event 转换为当前 agent 可读的 user context。
- [ ] 完善 contents processor：
  - [ ] branch filtering
  - [ ] internal event filtering
  - [ ] long running / async tool response 重排
  - [ ] history 压缩或摘要策略
- [x] 实现 `AgentTool`。
- [x] 实现 `ExitLoopTool`。
- [x] 实现 `LoadArtifactsTool`。
- [x] 实现 `PreloadMemoryTool`。
- [x] 支持 parallel function calls。
- [x] 扩展 `LlmResponse` metadata：
  - [x] finish reason
  - [x] structured model error
  - [x] model version
  - [x] citation / grounding metadata

## 当前已实现范围

当前 `r_agent` 已经具备以下核心能力：

- Rust library 基础骨架和模块拆分。
- `Content` / `Part` / `Event` / `EventActions` 等核心事件模型。
- `SessionService`、`InMemorySessionService`、数据库版 session service 和 SQLite store。
- `Agent` / `CustomAgent` / `LlmAgent` / `Runner` 主链路。
- tool calling loop，包括 tool call、tool response、最大 step 限制。
- `Tool` / `FunctionTool` / tool schema / tool registry。
- dynamic `Toolset`、tool predicate / filter。
- tool confirmation。
- long running tool 的 pending event 语义。
- artifact service、memory service、load memory tool。
- callback 生命周期和 plugin manager。
- streaming / async streaming / HTTP server runtime / SSE。
- multi-agent transfer 基础能力。
- `SequentialAgent` / `LoopAgent`。
- telemetry 抽象和 no-op / test telemetry。
- OpenAI-compatible model adapter，包括文本、tool call、基础 streaming 聚合。
- TOML `AgentLoader`、`ModelFactory` 和 protocol-based model config。
- scoped state key：`app:`、`user:`、`temp:`。
- `GenerateContentConfig`。
- 基础 contents processor，对齐 Google ADK 的 current-turn 设计方向。
- dynamic instruction：
  - `GlobalInstruction`
  - `InstructionProvider`
- structured output：
  - `InputSchema`
  - `OutputSchema`
  - `OutputKey`
  - OpenAI-compatible `response_format`
  - `set_model_response` fallback tool
- transfer policy：
  - sub agent transfer
  - parent transfer
  - peer transfer
- Phase 2 内置工具：
  - `AgentTool`
  - `ExitLoopTool`
  - `LoadArtifactsTool`
  - `PreloadMemoryTool`
- parallel function calls 基础支持：同一个模型响应里的多个 tool call 会在下一轮模型请求前全部执行并写入 session。
- `LlmResponseMetadata`：
  - finish reason
  - structured model error
  - model version
  - citation metadata
  - grounding metadata
- 正式配置目录约定：`configs/agents/default.toml`。

## Phase 3：生产级后端与 Runtime

- [ ] 实现云端或文件系统 artifact backend。
- [ ] 实现 cloud memory backend。
- [ ] 实现 richer REST API。
- [ ] 实现 CLI。
- [ ] 实现 debug trace API。
- [ ] 实现 event graph API。
- [ ] 实现 OpenTelemetry adapter。
- [ ] 支持 OTLP exporter。
- [ ] 支持 GenAI semantic attributes。
- [ ] 实现 built-in logging plugin。
- [ ] 实现 retry / reflect plugin。
- [ ] 实现 record / replay plugin。
- [ ] 实现 HTTP record / replay。
- [ ] 建立 provider compatibility test suite。

## Phase 4：多 Agent 与高级协作

- [ ] 实现 `ParallelAgent`。
- [ ] 实现 branch history 隔离。
- [ ] 实现 parallel event merge 策略。
- [ ] 实现 `RemoteAgent`。
- [ ] 实现 A2A client。
- [ ] 实现 A2A server。
- [ ] 实现 MCP Toolset。
- [ ] 实现 Skill Toolset。

## Phase 5：Live / Bidi / 高级 Streaming

- [ ] 实现 live session abstraction。
- [ ] 支持 bidirectional streaming。
- [ ] 支持 realtime input。
- [ ] 支持 audio input / output。
- [ ] 支持 transcription metadata。
- [ ] 支持 session resumption。
- [ ] 支持 streaming tool。
- [ ] 支持 stop streaming。

## 当前建议的下一步

Phase 1 已完成。Phase 2 已完成 dynamic instruction、structured output、transfer policy、内置工具、parallel function calls 和 response metadata 的基础能力。下一步建议继续补齐 Phase 2 剩余能力，优先顺序如下：

1. artifact instruction 注入。
1. contents processor 高级能力：
   - branch filtering
   - internal event filtering
   - long running / async tool response 重排
   - history 压缩或摘要策略
2. 让 `AgentTool` 支持更完整的上下文继承和可配置输入/输出 schema。
3. 让 `PreloadMemoryTool` 支持更强的检索策略，例如 top_k、score threshold、向量检索 backend。
4. 扩展 OpenAI-compatible / 其他 adapter 的 metadata 映射。

原因是 Phase 2 的主链路能力已经基本补齐，剩余部分更偏向上下文质量、检索质量和 adapter 丰富度。
