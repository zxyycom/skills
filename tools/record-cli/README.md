# Record CLI 维护

本目录维护 Decision Records、Investigation Report 和 Resource Records 的原生业务运行时：一个 Cargo package 和各领域独立可执行文件。内部 library 不是公开 Rust SDK；各 skill 独立分发，程序化消费者使用 CLI JSON，不提供领域 TypeScript SDK。

## 构建与调用

从仓库根目录使用目录内 `rust-toolchain.toml` 固定的工具链（含 rustfmt、clippy），依赖由 `Cargo.lock` 锁定：

```sh
cargo +1.98.1 build --manifest-path tools/record-cli/Cargo.toml --locked --release --bins
cargo +1.98.1 run --manifest-path tools/record-cli/Cargo.toml --locked --bin decision-records -- --help
cargo +1.98.1 run --manifest-path tools/record-cli/Cargo.toml --locked --bin investigation-report -- help list
cargo +1.98.1 run --manifest-path tools/record-cli/Cargo.toml --locked --bin resource-records -- --help
bun run test:record-rust
bun run smoke:record-rust
bun run test:record-delivery
bun run check -- --scope record-rust
```

构建后用各二进制的帮助核对实际参数。决策和调查用 `help <command>`，以 `--root` 指定工作区；资源用 `resource-records --help`，分别按 [Markdown 或 Eagle 绑定](../../skills/resource-records/references/cli-operations.md#绑定目标和授权)操作。Windows Eagle 的[固定索引插件](eagle-fixed-index-service/README.md)只接收单向替换请求，CLI 按固定条目 ID 回读整文件摘要；常规查询不依赖此插件。真实资料变更的Eagle 条目展示由 CLI 通过 Eagle 内置 HTTP v2（Build 21+）更新名称和条目注释并独立回读；仅修名的维护入口只提交名称。验收与单一写方要求见[写入指南](../../skills/resource-records/references/eagle-write.md)。

`smoke:record-rust` 默认读取 `tools/record-cli/target/release` 下的三个领域可执行文件，并自行创建私有 Git fixture；若构建时指定了 `--target` 或其他目标目录，用 `RECORD_CLI_BIN_DIR` 指向三份同版可执行文件所在的 release 目录。验证写操作用独立 fixture；涉及 Git 的验收使用真实 Git 状态。`test:record-rust` 运行 Cargo 全 target 测试及 ignored 节点；`record-rust` scope 还包含格式、Clippy、离线交付和项目代码质量检查。quick 不要求 Rust 工具链。

## 仓库运行时

`bun run prepare:record-native` 在被忽略的 `.local/record-cli/` 准备本机程序，`bun run prepare:record-native -- --check` 只读核对来源、目标与摘要。仓库短命令由仅依赖 Node 内置模块的调度器调用已准备程序并透传参数、stdio 和退出码；不会自动下载、构建或回退旧后端。安装后的 skill 直接调用各自 `bin/` 中的原生程序。

## 契约与责任

领域行为由 [Decision Records](../../skills/decision-records/SKILL.md)、[Investigation Report](../../skills/investigation-report/SKILL.md) 和 [Resource Records](../../skills/resource-records/SKILL.md) 分别承接；[共同操作模型](../record-operations/model.md)及[机器协议](protocol.md)承接决策与调查两域的操作、JSON 和恢复边界；资源领域的独立协议见其 [CLI 契约](../../skills/resource-records/references/cli-operations.md)。`tools/record-contracts/schemas/` 是记录机器 Schema 的来源，不是 SDK。合法 Unicode 文本受支持，孤立 UTF-16 代理项明确拒绝。

Investigation 的[来源配置与帮助](../../skills/investigation-report/references/source-selection.md)和 [CLI 操作契约](../../skills/investigation-report/references/cli-operations.md)分别承接配置展开及读写路由；维护来源选择时，按这两个 owner 核对行为与验证范围。

## 源码导航

参数位于 [`src/cli/arguments/`](src/cli/arguments/)，输出映射位于 [`src/cli/output/`](src/cli/output/)；同步索引及生命周期实现位于 `src/mutations/`。内部模块不构成公开 SDK。

## 交付与验证边界

正式支持 Linux x64 Ubuntu 22.04 / glibc 2.35 和 Windows x64 MSVC；平台与发布证明以实际 revision、构建、资产和测试结果为准。源码包与原生二进制分别发布并绑定身份；[源码分发](../../docs/tooling-distribution.md)与[发布操作](../../docs/tooling-delivery.md)承接交付。离线 fixture 不证明正式发布、线上更新或真实用户安装。

### Windows 单角色隔离候选

**使用候选不需要构建。** 接收方先用独立交付的 SHA-256 核实 `candidate.json`，再按其中的路径、大小和摘要核对资源包（含 EXE）和独立插件目录。用候选包内的 [Eagle 隔离示例](../../skills/resource-records/references/examples.md#eagle-隔离版本登记)试跑，只绑定该 EXE、隔离库和库外缓存。不用已安装的日用入口验证候选，也不因收到插件就启用写入。

**以下仅供构建方。** 协调方确认停写并获准暂存后，先冻结已核准的原生输入（本目录含 README、插件、Cargo 版本与锁），再运行 `bun run sync:resource-records-cli`，核对并暂存资源包及 schema 维护源／分发登记。`native-runtime.json` 的运行时版本和源码摘要来自 Git **暂存区**，不是工作树。任一输入后续变动，都要重新冻结、同步、构建和验真；不能用旧描述符配新 EXE。隔离候选不需要提交或安装；正式三角色发布另走上述发布流程。

在子仓根用**单独的 PowerShell 7.3+ 进程**运行以下代码。前置：已装固定工具链和依赖缓存，`RR_CANDIDATE_DIR` 是本次明确授权的**新目录或空目录**的本机绝对路径，不是库、安装目录或源码目录。检查失败立即停；保留失败现场，不对已有输出覆盖重试。

```powershell
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$out = $env:RR_CANDIDATE_DIR
if (!$out -or ![IO.Path]::IsPathFullyQualified($out)) { throw '需指定获准的候选绝对路径' }
if ((Test-Path -LiteralPath $out) -and
    (!(Test-Path -LiteralPath $out -PathType Container) -or
     (Get-ChildItem -Force -LiteralPath $out | Select-Object -First 1))) { throw '目标非空或不是目录' }
$paths = 'tools/record-cli','tools/record-contracts/schemas','skills/resource-records',
         'tools/skill-package/src/native-release-manifest.ts'
git diff --exit-code -- @paths
if (git ls-files --others --exclude-standard -- @paths) { throw '冻结输入尚有未跟踪文件' }
bun run check:resource-records-cli
$base = git rev-parse HEAD
$inventory = git -c core.quotepath=false ls-files --stage -- @paths
$stage = [IO.Directory]::CreateTempSubdirectory('rr-build-').FullName
$prefix = $stage.Replace('\','/') + '/'
git -c core.quotepath=false ls-files -- @paths | git -c core.autocrlf=false checkout-index "--prefix=$prefix" --stdin
$crate = Join-Path $stage 'tools/record-cli'
$skill = Join-Path $stage 'skills/resource-records'
$desc = Get-Content -Raw -LiteralPath "$skill/native-runtime.json" | ConvertFrom-Json
$target = 'x86_64-pc-windows-msvc'
cargo +1.98.1 build --locked --offline --release --target $target --target-dir "$stage/target" --manifest-path "$crate/Cargo.toml" --bin resource-records
$bin = New-Item -ItemType Directory -Path "$skill/bin"
Copy-Item -LiteralPath "$stage/target/$target/release/resource-records.exe" -Destination $bin.FullName
$exe = "$bin/resource-records.exe"
if ((& $exe --version) -cne "resource-records $($desc.runtimeVersion)") { throw '程序与描述符不同版' }
$help = (& $exe help batch) -join "`n"
foreach ($flag in '--preview','--expect-plan') { if (!$help.Contains($flag)) { throw "缺少 $flag" } }
```

同一进程继续。摘要从构建输入侧计算，复制后逐文件比对；`inputs.txt` 是该次 Git 暂存条目清单（`base` 只是基线，不冒充包含所有待提交改动的 revision）。临时构建目录在交付核完后由操作员处理。

```powershell
if (!(Test-Path -LiteralPath $out)) { New-Item -ItemType Directory -Path $out | Out-Null }
$rows = foreach ($src in $skill,"$crate/eagle-fixed-index-service") {
  $name = Split-Path -Leaf $src
  Copy-Item -LiteralPath $src -Destination (Join-Path $out $name) -Recurse
  foreach ($f in (Get-ChildItem -Force -Recurse -File -LiteralPath $src)) {
    $rel = "$name/" + [IO.Path]::GetRelativePath($src,$f.FullName).Replace('\','/')
    $hash = (Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash
    if ((Get-FileHash -LiteralPath (Join-Path $out $rel) -Algorithm SHA256).Hash -ne $hash) { throw "复制不符：$rel" }
    [ordered]@{path=$rel; bytes=$f.Length; sha256=$hash.ToLowerInvariant()}
  }
}
$inventory | Set-Content -LiteralPath "$out/inputs.txt" -Encoding utf8NoBOM
[ordered]@{base=$base; target=$target; runtime=$desc.runtimeVersion; sourceHash=$desc.sourceHash;
  inputsSha256=(Get-FileHash -LiteralPath "$out/inputs.txt").Hash; files=@($rows)} |
  ConvertTo-Json -Depth 5 | Set-Content -LiteralPath "$out/candidate.json" -Encoding utf8NoBOM
Get-FileHash -LiteralPath "$out/candidate.json" -Algorithm SHA256
& "$out/resource-records/bin/resource-records.exe" --version
```

交接时给出候选目录、清单的独立摘要、`inputs.txt`、skill／CLI／插件版本和目标平台；分别注明已通过的离线检查、隔离库新进程回读、原卡展示回读、客户端实看及未验项。候选证据仅适用于清单标识的构建，不能沿用作新版实机验收。安装位置和旧版备份由宿主项目记录。退出试跑只解除候选绑定；若写过库，先停写并核对索引、卡及原件，换回旧程序不是数据回退。
