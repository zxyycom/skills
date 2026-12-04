# Record CLI 维护

本目录维护 Decision Records、Investigation Report 和 Resource Records 的原生业务运行时：一个 Cargo package 和各领域独立可执行文件。内部 library 不是公开 Rust SDK；各 skill 独立分发，程序化消费者使用 CLI JSON，不提供领域 TypeScript SDK。

## 构建与调用

从仓库根目录使用目录内 `rust-toolchain.toml` 固定的工具链（含 rustfmt、clippy），依赖由 `Cargo.lock` 锁定：

```sh
cargo +1.98.1 build --manifest-path tools/record-cli/Cargo.toml --locked --release --bins
cargo +1.98.1 run --manifest-path tools/record-cli/Cargo.toml --locked --bin decision-records -- --help
cargo +1.98.1 run --manifest-path tools/record-cli/Cargo.toml --locked --bin investigation-report -- help show
cargo +1.98.1 run --manifest-path tools/record-cli/Cargo.toml --locked --bin resource-records -- --help
bun run test:record-rust
bun run smoke:record-rust
bun run test:record-delivery
bun run check -- --scope record-rust
```

构建后以帮助核对实际参数。决策和调查用 `help <command>`，以 `--root` 指定工作区；资源用 `resource-records --help`，按 [Markdown 或 Eagle 绑定](../../skills/resource-records/references/cli-operations.md#绑定目标和授权)操作。

`smoke:record-rust` 默认读取 `tools/record-cli/target/release` 下的三个领域可执行文件，并自行创建私有 Git fixture；若构建时指定了 `--target` 或其他目标目录，用 `RECORD_CLI_BIN_DIR` 指向三份同版可执行文件所在的 release 目录。验证写操作用独立 fixture；涉及 Git 的验收使用真实 Git 状态。`test:record-rust` 运行 Cargo 全 target 测试及 ignored 节点；`record-rust` scope 还包含格式、Clippy、离线交付和项目代码质量检查。quick 不要求 Rust 工具链。

修改 Gate 命令、测试入口清单或查询源码的重复豁免时，追加 `--scope gate-tests`。修改 Eagle Windows 原件服务或其夹具时，按[插件隔离验证](eagle-replace-service/README.md#隔离验证)选择独立的 Node 验证。

## 仓库运行时

`bun run prepare:record-native` 在被忽略的 `.local/record-cli/` 准备本机程序，`bun run prepare:record-native -- --check` 只读核对来源、目标与摘要。仓库短命令由仅依赖 Node 内置模块的调度器调用已准备程序并透传参数、stdio 和退出码；不会自动下载、构建或回退旧后端。安装后的 skill 直接调用各自 `bin/` 中的原生程序。

## 契约与责任

领域行为由 [Decision Records](../../skills/decision-records/SKILL.md)、[Investigation Report](../../skills/investigation-report/SKILL.md) 和 [Resource Records](../../skills/resource-records/SKILL.md) 分别承接；[共同操作模型](../record-operations/model.md)及[机器协议](protocol.md)承接决策与调查两域的操作、JSON 和恢复边界；资源领域的独立协议见其 [CLI 契约](../../skills/resource-records/references/cli-operations.md)。`tools/record-contracts/schemas/` 是记录机器 Schema 的来源，不是 SDK。合法 Unicode 文本受支持，孤立 UTF-16 代理项明确拒绝。

Investigation 的[来源配置与帮助](../../skills/investigation-report/references/source-selection.md)和 [CLI 操作契约](../../skills/investigation-report/references/cli-operations.md)分别承接配置展开及读写路由；维护来源选择时，按这两个 owner 核对行为与验证范围。

## 源码导航

决策与调查的参数位于 [`src/cli/arguments/`](src/cli/arguments/)，输出映射位于 [`src/cli/output/`](src/cli/output/)；同步索引及生命周期实现位于 `src/mutations/`。

资源命令从 [`src/resource_records/cli.rs`](src/resource_records/cli.rs) 分派。CLI 负责主索引、媒体登记回执、固定副本发布／恢复与原生展示；需要原件读取或固定项替换时使用按活动库授权的 [Windows 原件服务](eagle-replace-service/README.md)。使用旧信箱包时只读其[配套协议](eagle-fixed-index-service/README.md)。客户端的结果判断见[发布与恢复契约](../../skills/resource-records/references/eagle-write.md#显式发布与恢复)。

## 交付与验证边界

原生二进制的发布平台为 Linux x64 Ubuntu 22.04 / glibc 2.35 和 Windows x64 MSVC；这不意味着 Linux 能操作需要 Windows 原件服务的 Eagle 路径。平台与发布证明以实际 revision、构建、资产和测试结果为准。源码包与原生二进制分别发布并绑定身份；[源码分发](../../docs/tooling-distribution.md)与[发布操作](../../docs/tooling-delivery.md)承接交付。离线 fixture 不证明正式发布、线上更新或真实用户安装。

### 隔离试跑与来源

构建与只读校验分别使用上文的 Cargo 构建、`bun run check:resource-records-cli`；后者检查生成内容一致性，不生成候选包。`bun run sync:resource-records-cli` 是写入生成物的同步入口，其原生运行时描述符取自 Git 暂存区，执行前须确认授权和冻结输入。源码、描述符与二进制须对应同一来源，见[源码分发](../../docs/tooling-distribution.md#源码入口与使用者)。

隔离试跑使用已验真、同一源码快照的包与程序。工作树 `Cargo.toml` 的版本是待构建源码版本；若与包内 `native-runtime.json` 不同，不要将新 EXE 与旧描述符拼包，也不将源码版本当成安装或发布版本。

按 [Eagle 隔离示例](../../skills/resource-records/references/eagle-examples.md)选择无绑定静态预检或已授权的隔离库应用。注明使用 SDK 替身还是真实 Eagle；本地索引回读、固定项发布回执、条目 API 回读和客户端实看分别记录，只报告实际取得的证据。这些入口不自动生成隔离候选包；正式交付走[发布操作](../../docs/tooling-delivery.md)。
