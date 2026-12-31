# SoftFactory 交接文档

> 交接版本：2026-12-31
> 当前分支：`main`
> 当前提交：`6ac8af2 implement enforce check pipeline`
> 远程仓库：`https://github.com/chinaxxren/SoftFactory.git`
> 本地路径：`D:\soft\software-factory`

## 1. 项目定位

SoftFactory 是一个使用 Rust + GPUI 开发的跨平台 Software Factory 控制台，目标平台为：

- Windows
- macOS
- Linux

产品流程来源于本地归档的 `@0xCodez` 帖子，核心流程为：

```text
Decide → Enforce → Split → Land → Improve
```

应用默认采用本地执行模式，不依赖云服务。

## 2. 当前已完成能力

### 资料归档

- `docs/source-post.md`：原始帖子全文
- `docs/source-post.manifest.json`：帖子媒体清单
- `docs/media/post-1.jpg` 至 `post-8.jpg`：帖子图片
- `docs/development-plan.md`：完整开发计划

### GPUI 控制台

- Overview
- Decide
- Enforce
- Split
- Land
- Improve
- 工单队列
- 工单选择
- Run factory
- New ticket
- Decision Memory
- Run Journal

### 本地持久化

状态文件：

- Windows：`%LOCALAPPDATA%\ForgeFlow\state.json`
- macOS：`~/Library/Application Support/ForgeFlow/state.json`
- Linux：`$XDG_DATA_HOME/ForgeFlow/state.json` 或 `~/.local/share/ForgeFlow/state.json`

已持久化：

- tickets
- selected ticket
- run step
- notice
- activity journal
- workspace path
- Git 状态
- diff preview
- builder workspaces
- enforce check definitions
- enforce check results

### Workspace / Git

- Workspace Gate
- `cargo +nightly check --quiet`
- Git branch/status 检查
- Git changed-file 统计
- unstaged diff preview
- Git 错误提示

### Split / Builder

- 创建 Builder A / Builder B Git worktree
- 创建位置：`<project>.forgeflow-builders/`
- 已存在 worktree 不覆盖
- 已存在普通目录标记为 BLOCKED
- 每个 Builder 独立运行 `cargo +nightly check --quiet`
- 两个 Builder 都通过后，Split 阶段自动完成
- 工单进入 `Review room`
- 工单进度至少更新到 `72%`

### Enforce

当前默认门禁：

```text
cargo +nightly check --quiet       required
cargo +nightly test --quiet        required
cargo fmt --all -- --check         optional
```

当前支持：

- 多条检查命令
- required / optional 检查
- 后台执行
- QUEUED / PASSED / FAILED / ERROR 状态
- stdout / stderr 摘要
- Cancel 操作
- 结果持久化
- Run Journal 记录
- required 检查全部通过后自动完成 Enforce
- 工单更新为 `Ready to split`，进度至少 `56%`

## 3. 关键源码位置

当前实现仍主要集中在：

```text
src/main.rs
```

后续建议按开发计划拆分为：

```text
src/
├── main.rs
├── app.rs
├── models.rs
├── persistence.rs
├── pipeline.rs
├── git.rs
├── workspace.rs
└── ui/
```

## 4. 构建与验证

GPUI 0.3 使用 nightly Rust，项目通过以下文件固定工具链：

```text
rust-toolchain.toml
```

本地验证命令：

```powershell
cd D:\soft\software-factory
cargo +nightly check
cargo +nightly test
cargo fmt --all -- --check
cargo +nightly build --release
```

当前验证结果：

```text
4 tests passed
release build passed
fmt check passed
git diff --check passed
```

可执行文件：

```text
D:\soft\software-factory\target\release\software-factory.exe
```

## 5. Git 操作注意事项

- 远程仓库：`origin`
- 远程地址：`https://github.com/chinaxxren/SoftFactory.git`
- 当前分支：`main`
- 推送失败时使用：

```powershell
git -c http.version=HTTP/1.1 push origin main
```

- 不要提交 `target/`
- `.gitignore` 已忽略 Rust 构建产物、IDE 文件和本地环境文件
- 不要把用户的 ForgeFlow 状态文件提交进仓库

## 6. 下一步开发顺序

按照 [`docs/development-plan.md`](development-plan.md) 继续：

### 下一任务：Enforce 完善

- 检查配置写入 `.forgeflow/config.toml`
- 自定义检查命令
- 实时日志流
- 更可靠的取消和子进程终止
- 检查超时
- 检查输出详情面板
- 失败检查重新运行

### 然后：Builder 分支化

- 从 detached HEAD 改为 ticket 专属分支
- 分支名格式：

```text
forgeflow/ticket-SF104-builder-a
forgeflow/ticket-SF104-builder-b
```

- Builder diff 比较
- Builder 检查结果比较
- Builder worktree 清理

### 再然后：Land

- Merge Queue
- dry-run merge
- 目标分支变化检测
- 冲突检测
- 用户确认后合并
- 安全 revert

## 7. 当前阶段状态

```text
Decide  ✅
Enforce ✅ 第一版检查管线完成
Split   ✅ 两 Builder 闭环完成
Land    ⏳ 尚未实现真实 merge queue
Improve ⏳ 尚未实现真实指标和 memory writeback
```

下一位开发者应优先完成 Enforce 的配置化和实时日志，然后再进入 Land 阶段。
