# 本轮离线验收记录

本页记录 `win` 基线 `90af141e` 上本轮共享工作树的 Windows 离线源码测试。使用临时目录、假 Eagle 传输和本机测试进程；本页所列离线运行未连接真实 Eagle 或资源库；另列的 Astra VM 试验不计入离线结果。不是[冻结 0.2.15 候选证据](windows-candidate-evidence.md)，不证明发布、安装或实际 Windows 写入启用。

## 批次、登记和引用

从上游仓库根执行 `cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --offline --locked --lib resource_records`，本组阶段结果 **51 通过**。fetch 组最终交接为资源 lib **52 通过**、资源 CLI **50 通过（48+2）**，覆盖 pack、关系与查询引用原样交给 YAML。

- **1.6：** 已去掉强制恢复日志、确认／解锁和 `--recovery-dir`。已登记引用查当前索引；新导入附登记键标记，仅按该标记查未发布的同键对象，导入后按回执对象 ID 验真。普通路径不遍历无关备注。`published_registration_with_lost_receipt_is_proved_by_id_without_scanning_annotations` 用坏备注验证不误扫；`a_published_object_with_a_rejected_index_is_not_imported_twice` 验首次导入后索引拒绝报 `unknown`，重复提交同键仍只有一个对象、无关登记可执行。
- **2.2（部分）：** `markdown_preview_does_not_require_or_create_a_library` 验静态预检不创建库；`markdown_conflict_keeps_verified_prefix_and_stops_the_suffix` 以新 CLI 进程验证已生效前缀、前提失败、未执行后缀及之后无恢复目录的无关标签写入。Eagle fixture 另验可核实的丢回执、已证实未生效与未执行的区别，以及未知操作只停本批、不自动重放且旧日志不变。标签和关系增删经重开的 Eagle 适配器回读，不代替新操作系统进程验证。**最小剩余用例，并入后续获准的隔离库验收：**同一候选二进制经公开 `batch --apply` 新增一条已知 ID、确切端点的关系；启动独立 `trace --json` 进程确认该边；经另一 `batch --apply` 删除同一 ID；再启动新 `trace --json` 进程确认边消失。只补此项，不重跑已有的标签与中断分支。离线取舍：现有 Eagle fixture 的对象目录信息在进程内 `Rc<RefCell<_>>` 中，虽有磁盘索引字节，也不能直接供真实 CLI 跨进程绑定；生产 Eagle 入口及 VM trial 的读取均走固定回环端口。另做磁盘状态接力与测试编译注入，只能证明注入后的测试入口，不能证明同一正式二进制的绑定和读写路径。已有重开适配器测试证明关系语义，故不另造后端或注入层；2.2 保持未勾。
- **2.5：** 除普通登记不扫备注外，`relation_edits_preserve_explicit_main_separately_from_whole_version` 已验关系写入、幂等与重开回读保留显式 `/main`；`cold_cache_reads_once_and_warm_cache_does_not_open_the_original` 已验冷取件一次读取，`exact_fetch_validates_alias_original_and_local_cache_before_publish` 验原件摘要不符时不发布新缓存且已有缓存不变，也验损坏缓存不被覆盖；`markdown_readback_does_not_confuse_updated_card_with_published_index` 已验卡片与索引不一致不报成功、不覆盖人工内容。修复前 `--test resource_records` 为 **45 通过、1 失败**：`show_exact_references_can_be_passed_unchanged_to_fetch_and_yaml` 取件成功，但 YAML 拒绝 `take@v1/main`。主线程修复后实跑 `cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --locked --offline --test resource_records --test resource_batch_cli` 成功，其中 `resource_records` **48 通过、0 失败**；fetch 组另确认 `/main` 静态预检。Astra 另有查询 **6/6** 通过，不与 fetch 组套件相加。

## 1.7 同版候选验证

**1.7 已验。** Windows release 构建候选来自 `90af141e` 加最终工作树指纹，并非正式发布。子仓 `.local/resource-records-candidate-90af141e-b95beaa567fe-94196591/identity.json` 记录了输入与验证；核对 Rust、试验插件和 smoke 的构建前后指纹一致，`resource-records.exe` 实际 SHA-256 为 `b95beaa567fe23952d446e2c133ed30102ee15358c8f77189e11e92eb1a58f09`。此候选不是冻结 0.2.15 制品。

三角色同版 smoke 通过。资源指引的 `show`、`trace`、`fetch`、`batch` 公开入口均有同版实例：Markdown 静态预检、标签应用后新进程读取；`show` 返回的 `demo-image@v1/main` 原样用于 `fetch`，摘要相符；`eagle-register-pack.yaml`、`eagle-edit.yaml`、`eagle-remove-relation.yaml` 离线预检通过，`bad-digest.yaml` 按预期拒绝。Eagle 样例未触库，不补签 2.2 的关系新进程验证，也不计作 2.3 或 2.4 通过。

## 固定索引与启用边界

**1.5 实现已验：** 索引组交接固定索引离线套件 **32 项通过**，与资源 lib 结果不可相加。覆盖同 ID 读写及目标摘要回读、刷新失败保留旧缓存、旧值冲突、忽略遗留候选和单写边界。代表节点：`fixed_index_commit_reads_same_id_and_ignores_legacy_candidate`、`fixed_index_refresh_reports_invalid_bytes_and_preserves_working_copy`、`fixed_index_rejection_requires_verified_old_bytes_and_settled_failure`、`fixed_writer_lock_is_shared_across_adapters_and_released_on_exit`。默认生产禁止 Eagle 索引写入；`fixed_index_without_replacement_capability_refuses_before_mutation` 等离线用例不替代实际 Windows 启用门槛。Astra 的两项真实使用试验仅在 VM 范围放行（最终制品摘要缩写：`trial.js` `F9040E68…7D26A3FA`；HTML `AB6C08A8…1EA09AE9`）。**2.4 未通过启用验收**：不把 VM 放行当成完整门槛已满足；仍须按任务要求核对候选 CLI 固定 ID 换版、新进程刷新、失败刷新保留好缓存，以及 Eagle 实际收到缺失源文件时旧索引可回读的完整证据。试验入口与边界见[固定索引隔离试验](fixed-index-trial.md)。

## 编码规范正式 gate

**最终结果：两组选定门禁均退出 0。** 在 Windows LF 快照 `bbfe49d5ea24d22e064dee87c7725d6eff5792d6` 上使用公开入口 `bun run check -- --scope <选组>`：

| 选组 | 结果 | 公共测试用时 | 运行 ID |
| --- | --- | --- | --- |
| `record-rust` | 21 通过，45 不适用 | 99.9 秒 | `20261130T095025377Z-bd1399fc-7810-47c7-aad3-1b138bfc2219` |
| `gate-tests` | 12 通过，54 不适用 | 83.0 秒 | `20261130T094648391Z-805eb55a-2da4-403c-9af3-1d30dd0acd29` |

此前公共测试在 120 秒被中止。优化仅复用单个私有测试仓中不变的基线和 Git 身份探针；没有调大预算。两个正式运行与改前单独运行的 137 个测试名称及结果一致（133 通过、4 个原平台跳过）。独立复核覆盖错误路径、真实 Git 输入及断言。比较清单与完整 transcript 在父仓本机 `.local/gate-eff-margin-a317/`。以上是所选范围的结果，不是全仓发布证明。

**Windows 候选：** 三个角色 `0.2.15` 均通过随包冒烟测试；资源 EXE SHA-256 为 `6b8f3713677dbb43f599e90a239a242187eb2718899930bbbbf217fe9c9944a9`。插件六份文件与冻结源件逐字节一致。此配对在真实隔离库的写入与回读见[实机试验](fixed-index-trial.md)。

此前共享工作树的运行 `20261130T063852622Z-72f66de0-7e65-4db4-b583-7a9e01bdcce2` 为 19 通过、1 失败、1 不可用、45 不适用：除公共测试超时外，完整格式检查还受检出行尾影响。当时独立 `bun run test:check` 耗时 162.680 秒、133 通过、4 跳过；它未在正式预算内完成，不能抵消超时。

### 首轮与独立验证（历史）

首次在 Windows 共享工作树设置 `CARGO_NET_OFFLINE=true`，运行 `bun run check -- --scope record-rust`（运行 20261130T063134716Z-d6a80c8d-8c32-43db-88a6-bd20737191f2）。退出码 **1**：66 项中 **13 通过、6 失败、2 不可用（超时）、45 不适用**。Record Rust 格式与 clippy 均通过。完整 `function-metrics` 记录有 **11 条阻断**，均不在 `eagle/write/object.rs`；本轮修复的 `confirm_object`、`import_object` 均不再被报超限。独立运行 `cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --locked --offline --lib resource_records::eagle::tests`，**30 通过、0 失败**，仅 fixture。

失败项为 `function-metrics`、`file-metrics`、`test:record-rust:runtime`、`script:check:test-evidence-catalog`、`script:check:investigations` 和 `script:format:check`；`test:record-rust:cargo`、`script:test:check` 超时。此结果不代表整仓门禁通过，不回填 2.3。

主线程随后用只读 `git cat-file --batch` 比较该次 `script:format:check` 列出的 825 个 `scripts/`、`tools/` 下 TS/JS 文件：与 HEAD 相比全部仅有 CRLF/LF 差异，无内容差异，均非本轮改动。首轮 gate 仍记失败；未批量改写这些文件。

**独立原生测试（非 gate 复跑）：** 主线程通过子仓公开入口 `bun run test:record-rust` 完整执行，Rust 1.98.1、Windows MSVC、离线依赖，退出 **0**；按独立 harness 汇总 **530 通过、0 失败**，未访问真实库。该结果与首轮正式 gate 中资源争用下的 120 秒超时分别记录；统一复跑的 Rust 原生测试随后已通过。

## 未发布对象续登记（后续离线增量）

- 同一份 `register` YAML：fixture 首次导入后索引替换被拒，结果为 `unknown` 且索引未发布；旧备注没有文件名时，实际验真的原件路径同名才可复用。显式再次提交复用同一对象 ID，仅替换固定索引；重开适配器可按确切引用取回原文件名、相同字节与 SHA-256。累计导入一次，成功后再提交不写。无命中的无关引用仍可正常导入。
- 多命中、库／引用／键不符、缺所需标签、原件摘要不符、同字节换文件名、旧对象缺同名原件证据均拒绝。准备后唯一候选换成另一 ID 也不改绑。拒绝时无新导入、对象更新或替换，旧索引字节不变。对应 Case：`RESOURCE-EAGLE-REGISTRATION-RETRY-001`。
- 在上游子仓执行 `cargo +1.98.1 test --manifest-path tools/record-cli/Cargo.toml --offline --locked --lib resource_records`：**54 通过**；同前缀改用 `--test resource_records --test resource_batch_cli`：**48 + 2 通过**。范围内 Rust 格式、lib Clippy 和 Case 账本检查通过；不是整仓 gate 复跑。

**包含本增量的 Windows 候选：** 本地制品目录标识为 `resource-records-win-candidate-90af141e-5a7e356f07f4-20261130082201Z`，EXE SHA-256 为 `5a7e356f07f4dad221029effc6db14edcbb06d0d92fddd13a9ac91d0e809d30f`。构建前后与验收后输入指纹一致，三角色 smoke 通过；同版 Markdown 样例的新进程标签回读、确切引用取件及字节比对通过。Eagle YAML 样例仅验静态预检。目录内 `identity.json` 记录制品和输入身份；旧 `b95beaa5…` 候选虽同报 0.2.15，却不含此修复。

此增量形成时未访问真实 Eagle。该 PNG 后来如何证明原名、是否成功续登记，以[实机试验记录](fixed-index-trial.md)为准。
