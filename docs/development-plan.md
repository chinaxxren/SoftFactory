# SoftFactory 开发计划

> 版本：2026-12-31
> 项目：Rust + GPUI 跨平台 Software Factory 控制台
> 目标平台：Windows、macOS、Linux
> GitHub：`https://github.com/chinaxxren/SoftFactory`

## 一、总体目标

将当前的 GPUI 控制台逐步升级为一个可以在本地真实运行软件工厂流程的桌面应用：

```text
Decide → Enforce → Split → Land → Improve
```

所有自动化操作默认在本地执行，强调可追踪、可恢复、可验证和不覆盖用户代码。

## 二、已完成能力

- Rust + GPUI 桌面控制台基础界面
- Windows / macOS / Linux 路径和状态持久化设计
- 原始 X 帖子全文、清单和 8 张图片本地归档
- Decide / Enforce / Split / Land / Improve 五阶段导航
- 工单队列、工单状态和运行日志持久化
- 本地 workspace 配置
- `cargo +nightly check` 工作区门禁
- Git branch / changed files / clean 状态检查
- Git unstaged diff 预览
- Builder A / Builder B 隔离 Git worktree
- 每个 Builder 独立执行 `cargo +nightly check`
- Split 阶段完成判定：两个 Builder 都通过检查后才进入 Review room

## 三、阶段计划

### Phase 1：基础架构稳定化

目标：将单文件 MVP 拆分成可维护的模块。

计划：

- 拆分 `main.rs`
- 增加 `models.rs`
- 增加 `persistence.rs`
- 增加 `git.rs`
- 增加 `workspace.rs`
- 增加 `pipeline.rs`
- 将 UI 组件移动到 `src/ui/`
- 为状态转换和序列化增加单元测试

验收标准：

- UI、Git、命令执行和持久化逻辑解耦
- 状态模型可以脱离窗口独立测试
- `main.rs` 只保留应用启动和组装逻辑

### Phase 2：Enforce 检查管线

目标：将 Enforce 从静态展示升级为真正的多命令门禁。

计划：

- 支持多个检查命令
- 支持 required / optional 检查
- 后台执行，不能阻塞 GPUI 界面
- 显示每条检查的 queued / running / passed / failed 状态
- 保存 stdout / stderr 摘要
- 支持取消当前检查任务
- 检查完成后更新工单和 Run Journal

默认检查：

```text
cargo +nightly check --quiet       required
cargo +nightly test --quiet        required
cargo fmt --all -- --check         optional
```

后续增加：

```text
cargo clippy
自定义脚本
```

验收标准：

- 所有 required 检查通过后，Enforce 才算完成
- 失败命令有明确错误摘要
- 长时间检查不会卡死窗口
- 可以重复执行检查

### Phase 3：Split Builder 系统

目标：形成可恢复的多 Builder 调度系统。

计划：

- Builder 状态机：CREATING / READY / RUNNING / PASSED / FAILED / BLOCKED
- 使用独立分支代替 detached HEAD
- 分支名包含 ticket ID
- Builder A / Builder B 结果比较
- 显示每个 Builder 的 Git diff stat
- 显示每个 Builder 的检查结果矩阵
- 支持清理已经完成的 Builder worktree

验收标准：

- 每个 Builder 都有独立工作区和独立分支
- Builder 结果可以比较
- Builder 工作区可以恢复和清理
- 不覆盖已经存在的用户目录

### Phase 4：Land 合并队列

目标：实现安全、可审计的 Git 合并流程。

计划：

- Merge Queue
- 一次只允许一个 writer
- 每批最多 3 个变更
- 合并前执行 dry-run
- 检测目标分支是否干净
- 检测目标分支是否发生变化
- 检测冲突
- 合并前再次执行 required checks
- 记录 merge commit
- 支持安全 revert，不使用危险的 `reset --hard`

验收标准：

- 所有 Git 操作都有 Run Journal 记录
- 合并失败不会删除用户代码
- 用户确认前不执行真正合并
- 可查看并恢复中断的合并任务

### Phase 5：Improve 和 Decision Memory

目标：让软件工厂能够从历史运行中产生可搜索的经验。

计划：

- `.forgeflow/memory/decisions.md`
- `.forgeflow/memory/failures.md`
- `.forgeflow/memory/successful-patterns.md`
- 记录检查通过率、耗时、失败原因和回滚次数
- 记录 Builder 胜率
- 增加 A/B 实验模型
- 将稳定规则转成 Enforce 检查

验收标准：

- 每次运行都生成结构化结果
- 失败原因可以搜索
- 新规则可以写入本地 memory
- Improve 阶段有可见指标

### Phase 6：跨平台发布

目标：形成 Windows、macOS、Linux 可交付构建。

计划：

- Windows MSVC 构建
- macOS Apple Silicon / Intel 构建
- Linux X11 / Wayland 构建
- GitHub Actions 三平台 CI
- release artifact
- Windows 安装包
- macOS app bundle
- Linux AppImage 或 deb

验收标准：

- 三个平台自动构建成功
- 产物可以下载
- README 有安装说明
- 版本号和构建信息统一

## 四、推荐执行顺序

```text
1. Enforce 多检查命令和后台执行
2. Enforce 日志、取消和失败摘要
3. Builder 独立分支
4. Builder 结果比较
5. Merge Queue
6. Dry Run 合并
7. Revert 和恢复
8. Decision Memory 文件化
9. Improve 指标和 A/B 实验
10. Rust 模块拆分和跨平台 CI
11. 三平台发布包
```

## 五、每个阶段的完成规则

每个阶段必须满足以下条件后，才进入下一个阶段：

1. 功能已经写入代码
2. UI 有可操作入口
3. 状态可以持久化或恢复
4. 至少有一个自动化测试
5. `cargo +nightly check` 通过
6. `cargo +nightly test` 通过
7. `cargo +nightly build --release` 通过
8. 代码已提交并推送到 `origin/main`

## 六、当前进行中的任务

当前正在实现 Phase 2：Enforce 检查管线。

本阶段的结束条件：

```text
cargo check / cargo test / cargo fmt
        ↓
后台执行
        ↓
显示结果
        ↓
记录 Run Journal
        ↓
required 检查全部通过
```
