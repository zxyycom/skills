# Eagle 隔离示例

只审请求形状和输入字节，选[离线预检](#yaml-离线预检示例)；要核对领号、订正或后继，选[隔离版本登记](#eagle-隔离版本登记)。两条路径都先定位已验真的同版包和程序。以下 PowerShell 示例使用 `$rr` 直调包内 CLI，不使用项目 wrapper 或 PATH 上的同名程序。

```powershell
$pkg = 'D:/sandbox/candidate/resource-records'  # 换成已按交付清单验真的包目录
$rr = Join-Path $pkg 'bin/resource-records.exe'
$version = (Get-Content -Raw -LiteralPath "$pkg/native-runtime.json" | ConvertFrom-Json).runtimeVersion
if ((& $rr --version) -cne "resource-records $version") { throw '包和程序版本不符' }
$help = (& $rr --help) -join "`n"
if (!$help.Contains('--index-path') -or !$help.Contains('  sync --confirm ') -or
    !$help.Contains('  sync --display ') -or !$help.Contains('  restore ')) {
  throw '该程序缺少本示例需要的主索引或副本命令；按其同版说明操作'
}
```

## YAML 离线预检示例

离线预检只需同版程序、所选随包 YAML 和请求引用的本地原件，不接触 Eagle。把要检查的请求文件复制到一个新目录：

| 请求文件 | 验证什么 |
| --- | --- |
| [eagle-register-pack.yaml](../examples/eagle-register-pack.yaml) | 两项原件登记、一条实际输入和一个有序图包。示例假设三个资源 ID 均为首次建立，因此三个定义各自填写 `title`。 |
| [eagle-edit.yaml](../examples/eagle-edit.yaml) | 编辑关系角色。 |
| [eagle-edit-version.yaml](../examples/eagle-edit-version.yaml) | 对已有版本的字段用整版引用独立单项订正。 |
| [eagle-remove-relation.yaml](../examples/eagle-remove-relation.yaml) | 按 ID 解除关系；不删除原件。 |

仅当所选请求含 `source`，才从该新目录执行以下 PowerShell，创建 `originals/` 并写入与示例摘要对应的两张 16×16 合成 PNG：

```powershell
New-Item -ItemType Directory originals | Out-Null
[IO.File]::WriteAllBytes("$PWD/originals/base.png", [Convert]::FromBase64String(
  'iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAIAAACQkWg2AAAAFklEQVR4nGMwathNEmIY1TCqYfhqAACCwm0QOr9/fgAAAABJRU5ErkJggg=='))
[IO.File]::WriteAllBytes("$PWD/originals/granite-original.png", [Convert]::FromBase64String(
  'iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAIAAACQkWg2AAAAFklEQVR4nGNYm3SEJMQwqmFUw/DVAAAt9dMQr3Le5gAAAABJRU5ErkJggg=='))
```

逐份运行 `& $rr batch --adapter eagle --request-file <文件名> --json`（替换文件名占位符）；核对 `static-passed`、操作顺序、登记原件 SHA-256 与 `unchecked`。可在 `eagle-register-pack.yaml` 的副本中把**第二项**的 `expected_sha256` 改成第一项的摘要：预检应拒绝，证明格式正确不等于实际字节匹配。自行替换素材时须重新核准和钉住摘要，见[锁定登记字节](batch-requests.md#锁定登记字节)。

这四份样例到静态预检即结束，不判定目标 ID 是否已存在。要演练应用，使用下一节的专用夹具。

## Eagle 隔离版本登记

只编写请求时，从下表取一份。要演练应用，把四份请求放在同一新目录内，按[离线预检](#yaml-离线预检示例)准备合成 PNG，再按表依次执行。下列空主索引只用于全新的专用隔离库或 SDK 夹具：创建库外 `demo-local/`，将 JSON 保存为其中全新的 `main.json`（UTF-8，无 BOM）。在真实 Eagle 执行时，先按[导入前置](batch-requests.md#eagle-原件导入)准备目标活动库和同库接口；后继复用与未命中缓存的取件需要同库原件读取会话。

```json
{"schemaVersion":2,"libraryId":"demo-eagle","idHighWater":0,"resources":[],"relations":[],"currentByLineage":{},"receipts":{}}
```

| 请求（各文件独立，不拼批） | 在全新专用夹具中依次应用时的核对点 |
| --- | --- |
| [eagle-first-auto.yaml](../examples/eagle-first-auto.yaml) | 首次自动领号，初始上界须为 0；预览给出 `1@v1`、首版当前。常规应用后 `importStatus: confirmed`、`originalVerified: false`；再用 `fetch` 核对原件摘要。 |
| [eagle-successor-reuse.yaml](../examples/eagle-successor-reuse.yaml) | 从确切 v1 改标题、清空普通标签并启用 v2；两版的正文、原件摘要一致，不应增加媒体条目。 |
| [eagle-correct-version.yaml](../examples/eagle-correct-version.yaml) | 仅订正 v1 的正文；无新版，v2 正文不变，当前仍为 v2。 |
| [eagle-successor-replace.yaml](../examples/eagle-successor-replace.yaml) | 从 v2 换原件并映射到未占用的 `"73"`；结果为 `73@v3`，默认不启用，当前仍在 `1@v2`。旧条目不改绑新原件。 |

```powershell
# 从隔离请求目录运行，沿用页首已核对的 $rr。
$files = 'eagle-first-auto.yaml','eagle-successor-reuse.yaml',
         'eagle-correct-version.yaml','eagle-successor-replace.yaml'
foreach ($file in $files) {  # 只审一份时，将 $files 改为只含该文件的数组
  & $rr batch --adapter eagle --request-file $file --json
  if ($LASTEXITCODE -ne 0) { throw "静态预检失败：$file" }
}
```

以下命令选第一项；后续依次将 `$file` 改为 `$files[1]` 至 `$files[3]`，每次单独执行。核准隔离库和本次写入；可先[预览单项主索引变更](batch-requests.md#预览单项主索引变更)，中断按[登记对账](batch-requests.md#恢复与对账)处理。

```powershell
# 换成获准的隔离库和刚准备的库外主 JSON。
$bound = '--adapter','eagle','--library','D:/sandbox/demo.library','--library-id','demo-eagle',
         '--index-path','D:/sandbox/demo-local/main.json'
$file = $files[0]
$raw = & $rr batch --request-file $file @bound --apply --json
$raw
if ($LASTEXITCODE -ne 0) { throw "应用未确认；保留请求和输出，停止并对账：$file" }
$item = ($raw | ConvertFrom-Json).result.operations[0]
if ($item.status -ne 'applied' -or $item.evidence.localCommitted -ne $true) {
  throw "缺少本地保存证据；停止并对账：$file"
}
```

四项均已生效时，用新进程核对。要证明本轮至少读取了两件 Eagle 原件，下面使用全新的库外 `demo-fetch-cache` 目录，核对第一版和换件后的版本是缓存未命中；同一原件的复用版可命中：

```powershell
foreach ($ref in '1@v1','1@v2','73@v3') {
  & $rr show $ref @bound --json
  if ($LASTEXITCODE -ne 0) { throw "版本回读失败：$ref" }
  & $rr fetch $ref @bound --cache-dir D:/sandbox/demo-fetch-cache --json
  if ($LASTEXITCODE -ne 0) { throw "原件验真失败：$ref" }
}
& $rr trace '73@v3' @bound --type version-parent --depth 2 --json
if ($LASTEXITCODE -ne 0) { throw '前序回读失败' }
```

在 `show` 的 `result.selected` 比对 `snapshot`、`current` 和 `parent`；在 `fetch` 的 `result` 核对 `ref` 与 `sha256`：前两版对应第一张 PNG，第三版对应第二张。追溯应为 `73@v3 → 1@v2 → 1@v1`。这些步骤不发布固定副本。

要试另外两种[后继组合](batch-requests.md#eagle-版本登记与订正)，**分别从已完成订正、尚未执行末行的隔离基线开始**。复制末行请求并给新意图独立的 `request_id`：同号换原件只去掉 `target_id`，预期 `1@v3`、新原件摘要；换号复用只去掉 `source` 和 `expected_sha256`，预期 `73@v3`、仍为 v2 的原件摘要。默认都不启用。

### 隔离副本和展示

1. 按[固定项绑定](cli-operations.md#eagle-当前索引)设置已核准的同库固定条目 ID。获准替换并验证读写会话后，执行 `& $rr sync @bound --json`，预期 `result.index.status: submitted`。保留条目 ID 和候选摘要；收到受理只说明已发起替换。
2. 只验副本时执行 `& $rr sync @bound --confirm --json`；验副本和展示时，取得 Eagle 原生展示写入授权后改用 `& $rr sync @bound --display --json`。两者均应报告 `result.index.status: confirmed` 且 `result.index.targetSha256` 匹配候选。占用或结果未知时按[未决提交对账](eagle-write.md#核对未决提交)分流。
3. 执行了 `--display` 时核对 `result.display.items[]`，再按媒体条目 ID [回读原生字段](cli-operations.md#eagle-原生条目与未登记资源)：旧原件显示 v2 标题，注释为 v2（当前）、v1；新原件显示 v3 标题，注释仅为 v3 正文。分别记录本地回读、固定副本、原生展示回读与客户端实看的实际覆盖。
