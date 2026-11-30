# 2.4 固定索引实机试验

## 最终 Windows 配对：正常写入与失败刷新

2026-11-30，资源 CLI `0.2.15`（EXE SHA-256 `6b8f3713677dbb43f599e90a239a242187eb2718899930bbbbf217fe9c9944a9`）与同一冻结输入的后台插件（六份文件逐字节相符，操作员确认已从最终目录启用）在 `test.library` 完成普通 CLI 写入。只增加一份由原 PNG 计算得到的校验文本；未重放历史登记或 SDK 缺源试验。

| 验收 | 可复核结果 |
| --- | --- |
| 固定 ID 换版 | 登记、增加输入关系及普通参考依次生效；新进程按类型查到各一条，能从 PNG 反查使用者。故意给出错误旧标签时该项未生效，尾项未执行。 |
| 独立请求及最终回读 | 另一批次移除两条新边；再开进程反查结果为空。原两条关系、PNG 原件及新校验文本仍在。按同一 ID 独立回读的完整索引为 1,718 字节，SHA-256 `07e5bbcb6b419ba7b8a1b42e34a185c591c6ec30de9bd5406c669b235b21bfb2`；恢复关系集合不等于回滚整份索引。 |
| 失败刷新 | 新缓存先正常读取同一索引；另一进程仅将正确 seed 改为格式合法的错误值，退出 1、报 `INDEX_CONFLICT`，没有查询结果。原缓存字节和修改时间均不变。 |

本机证据保留在父仓 `.local/eagle-final-package-6b8f371-ITuDtL/`：`live-partial-verified.json`、`live-final-readonly-XR7wmC/cleanup-verified.json`、`live-final-refresh-utuf3l/refresh-verified.json`。测试信箱有一个目录仅剩领取标记和 `refused/unavailable` 回执，没有请求文件。其摘要对应第二次删边；独立读回的索引已包含该次变更。残留原因未证实，未删除或重发。回执与实际结果不同时按同一 ID 的整文件判定。

## 早先配对：SDK 缺源的独立证据

**具名配对的隔离库实测已完成：普通写入、失败刷新、单次 SDK 缺源保旧均有证据。** 原隔离库 `test.library`（逻辑 ID `fixed-index-trial`）仍用原固定索引 `MX2WRGXZ6T2WB` 和原 PNG `MX2WU6LW1V0B0`；`TrialPNG@v1/main` 已发布，未新增 PNG。**不再执行这两项试验：不重新初始化、不重导、不重放登记或关系操作，也不再次发起缺源请求或点击试验窗口。**

独立复核对照了请求、回执、CLI 状态和索引原始字节，结论保存在同一证据目录的 `reconciliation.json`。本节说明 SDK 缺源时旧字节是否保全；正常写入以本页开头的最终配对为准。[写入启用门槛](../../../skills/resource-records/references/cli-operations.md#eagle-写入启用门槛)与[源码门禁](../../../docs/gate-execution.md#权威-vibe-门禁)分别验收。

## 已完成的隔离库实测（2026-11-30）

- **具名配对：** CLI EXE SHA-256 `4f1215d198ad0cf2f13540fd83875077a3db13e4d3b6a18ffdbac6fb52643c14`，已加载插件 `eagle-index-service-8985e9a649c9`。普通写入摘要中的六个插件文件指纹与该具名配对记录全部一致；对照候选源码的原始字节只匹配 **3/6**。结果只归此配对，不是最终包 raw 6/6，也不包含发布或安装验收。
- **无按钮普通 CLI：** 登记、加边、移除各投递一次，零重试，未用试验窗口。登记键唯一命中原 PNG，保留原名 `trial.png`。新进程按 `TrialPNG@v1/main` 取回原件，PNG ID 与 SHA-256 在三阶段均不变；独立回读同一固定索引 ID，整文件 SHA-256 各与 CLI 修订一致。
- **关系回读：** 新进程 `trace` 确认先有 `2 evidence + 1 reference`，移除 `trial-final-preflight-evidence` 后为 `1 evidence + 1 reference`；保留 `trial-final-original-name-evidence` 和 `trial-final-original-request-reference`。这些边描述同一合成 PNG 的证据与参考，不是两份资产之间的关系或模型输入。末次已验索引 SHA-256 为 `cd88ce4cfe565bb4a9bb4c73624adda173d7b9e7fe9e236e21c73e9f96c7947e`，末次回读时信箱为空。
- **失败刷新（普通写入前）：** 同一 EXE、原库与固定 ID 上，普通读取和正确 seed 均成功；仅换成格式合法但不匹配的 seed 后，另一进程退出码为 `1`，报 `Eagle INDEX_CONFLICT`，不返回查询结果，好缓存字节不变。未写库、未投信箱、未损坏原件；这是刷新证据，不是 SDK 缺源证据。

原始证据保留在父仓已有的 Git 忽略目录：普通写入见 `.local/eagle-ordinary-pair-4f1215d198ad-8985e9a649c9-20261130090358Z/summary.json`，刷新见 `.local/eagle-readonly-4f1215d198ad-20261130085648Z/refresh-result.json`，配对指纹与离线夹具结果见 `.local/service-pair-check-8985e9-kWLsf4/pair-evidence.json`。

## 单次 SDK 缺源保旧（已执行，不重做）

- **SDK 确实拒绝。** 用同一 `4f1215d198ad…` CLI 在原隔离库，仅通过独立试验窗口向 `Item.replaceFile` 传入不存在的源文件一次；不走普通后台信箱，零重试。用户贴回的回执与留档一致：`outcome: rejected`、`errorCode: NO_CODE`。这不是 CLI 预检拦截。
- **CLI 与库状态符合预期。** CLI 退出码 `1`、批次 `stopped`、写入项 `not-applied`，回报原固定索引 ID 和旧修订。官方前后回读的整文件均为 **1155 字节**，逐字节相同，SHA-256 均为 `cd88ce4cfe565bb4a9bb4c73624adda173d7b9e7fe9e236e21c73e9f96c7947e`；新 CLI 进程仍读到 `trial-before`，原 PNG、原索引与已验关系未变。
- **辅助脚本首判误停。** 当时只匹配不带引号的 stderr，没识别实际输出 `SDK outcome: "rejected"`，导致 `sdkFromCli: null`；因此 `result.json` 保留 `stop-read-only-reconciliation-no-retry` 与 `no-verified-sdk-rejection`。这是证据提取误判，不是 SDK 没调用、CLI 误结算或实机试验需要重跑。

原始证据在父仓 `.local/eagle-missing-source-once-4f1215d198ad-20261130090946Z/`：`sdk-receipt.filtered.json`、`cli.filtered.json`、`index-before.json`、`index-after.json`、`result.json`。

## 首轮历史（2026-11-30）

- **初始化已执行一次。** 在指定隔离库新增并保留固定 JSON 种子 `MX2WRGXZ6T2WB`。原回执保留 `status: initialized`、`libraryId: fixed-index-trial`、`itemId`、`trialSeedTag` 和初始 `revision`。初始与登记超时后由官方工具按同一 ID 回读的整文件 SHA-256 一致：`efc71345f172084d2008872f40c676dad9803f5f6c075b2cafc610082698a30d`。
- **首次登记只导入，未发布。** 当时仅提交一次 `register.yaml`，请求在 `fixed-index-trial` 登记 `TrialPNG@v1`，`source: trial.png`（取自[合成 PNG](../../../tools/record-cli/eagle-fixed-index-trial/logo.png)），`tags: [trial-before]`。PNG `MX2WU6LW1V0B0` 已导入；用户确认未点击窗口，插件未调用 `Item.replaceFile`。等待回执超时，批次为 `unknown`，新进程 `show TrialPNG` 未找到记录。首轮没有重试，也未启动缺源试验；首轮未测到成功替换。
- **原名已单独补齐。** 登记键唯一命中原 PNG，其 SHA-256 与原请求的 `trial.png` 相同：`64ddb8b8f99e2d05a586ec0d7567ec9c8b7510d820ba10408b4c8ffd119bb404`。库内文件名为 `MX2WU6LW1V0B0.png`，旧受管备注缺少 `filename`。经用户授权，备份原备注后仅补记 `filename: trial.png` 一次。写回执不确定；新进程按 ID 回读证实备注逐字节等于预期，标签、原件及索引摘要未变。这只是试件修正，不是普通 Rust CLI 登记成功的证据。
- **原始证据仅留在 Git 忽略目录：** `receipt.json`、`readback.json`、`register.receipt.json`、`register.stderr.txt`、`register.readback.json`、`register.show.json`。
