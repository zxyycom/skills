# 资源记录示例

用同版 `resource-records`（Windows 为 `resource-records.exe`），先核对 `--version`、`--help`。首次领号、订正或发后继，直接从 [Eagle 版本请求](#eagle-隔离版本登记)选样例；普通登记或图包见 [Eagle 离线预检](#yaml-离线预检示例)。没有 Eagle、想练习查询与取件，可用 [Markdown 本机夹具](#markdown-从零到取件及改标签)。

## Markdown 从零到取件及改标签

1. 创建全新的临时目录，分设 `workspace`、`cache` 两个同级目录。在 `workspace/resources/records/` 保存下文[四张样例卡](#样例卡集合版本图包与逻辑入口)（每个 YAML 围栏的全部内容各存为一个 UTF-8 `.md` 文件，包括 `---` 和正文）。创建 `workspace/fixture/`，在其中的 `filename-marker.txt` 写入五字节 `hello`（无 BOM、无换行）；PowerShell 可在 `workspace` 下用 `Set-Content -LiteralPath fixture/filename-marker.txt -Value hello -NoNewline -Encoding utf8NoBOM`。将 [markdown-tags.yaml](../examples/markdown-tags.yaml) 复制到 `workspace`。
2. 进入 `workspace`。以下命令只对本夹具生成索引、查询和取件；上步失败就停止。执行 `fetch` 前，从详情 JSON 的 `result.references[]` 找到 `ref` 为 `demo-image@v1` 的项，在 `members[]` 中取出 `demo-image@v1/main`，原样用于取件：

   ```sh
   resource-records maintenance rebuild-index --root . --apply
   resource-records show --root . --query "sample look" --json
   resource-records show 'demo-image@v1/main' --root . --json
   resource-records trace 'demo-image@v1/main' --root . --type input --direction downstream --json
   resource-records fetch 'demo-image@v1/main' --root . --cache-dir ../cache --json
   resource-records batch --request-file markdown-tags.yaml --json
   resource-records maintenance check-index --root .
   ```

   预期：标题命中 `demo-image`；输入反链来自 v2；取件 SHA-256 等于样例卡主文件的摘要；预检返回 `static-passed`，索引检查通过。随后按[应用契约](batch-requests.md#静态预检与应用)核对同版帮助，仅对该隔离工作区执行：

   ```sh
   resource-records batch --request-file markdown-tags.yaml --adapter markdown --root . --library-id demo-markdown --apply --json
   resource-records show demo-image --root . --json
   resource-records maintenance check-index --root .
   ```

   应用应返回该项 `applied`；用后两条命令分别在新进程核对标签由 `候选` 变为 `留用`、索引仍一致。需要核对项目选择、正文搜索和图包时再看[附加查询](#markdown-附加查询)。

## 样例卡：集合、版本、图包与逻辑入口

四段依次保存为 `collection.md`、`resource.md`、`pack.md`、`logical.md`。证据路径和用途都是演示；未配置位置或哈希的文件不等于已丢失。

```yaml
---
schemaVersion: 1
kind: collection
id: demo-form
title: 示例形态
selections:
  - slot: experiment-guide
    target: {resource: demo-batch, version: v1}
    basis: agent-provisional
    scope: 找到本批次的实验说明
    evidence: {path: evidence/demo.md, locator: 批次说明入口}
  - slot: appearance
    target: {resource: demo-image, version: v1, member: main}
    basis: agent-provisional
    scope: 示例展示用途
    evidence: {path: evidence/demo.md, locator: 暂选依据}
---

隔离示例集合。
```

```yaml
---
schemaVersion: 1
kind: resource
id: demo-image
title: 标题线索 Sample Look
collection: demo-form
tags: [候选]
versions:
  - id: v1
    files:
      - id: main
        role: primary
        sha256: 2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824
        locations:
          - {kind: workspace, path: fixture/filename-marker.txt}
      - id: preview
        role: derivative
        sha256: null
        locations: []
        gap: 示例未提供哈希和稳定位置
        relations:
          - type: preview-of
            target: {record: {resource: demo-image, version: v1, member: main}}
            evidence: {path: evidence/demo.md, locator: 预览来源}
            scope: 缩小展示
    members: []
  - id: v2
    parents:
      - {resource: demo-image, version: v1}
    files:
      - id: main
        role: primary
        sha256: null
        locations: []
        gap: 示例未提供哈希和稳定位置
        relations:
          - type: input
            target: {record: {resource: demo-image, version: v1, member: main}}
            evidence: {path: evidence/call.md, locator: "calls[1].inputs[1]"}
            scope: 编辑时实际输入的主图
            order: 1
    members: []
---

隔离示例；证据路径为占位，不代表真实文件存在。
```

下面是同一隔离示例中的有序图包记录，可与上两段一起校验。两个成员分别指向已登记文件；成员 ID 是图包内别名，`preview` 仍是目标资源的文件，不变成新的媒体副本。真实图包应按实际用途选择成员和顺序。

```yaml
---
schemaVersion: 1
kind: resource
id: demo-pack
title: 示例图包
collection: demo-form
versions:
  - id: v1
    files: []
    members:
      - id: main-view
        target: {resource: demo-image, version: v1, member: main}
        role: 主图
      - id: small-view
        target: {resource: demo-image, version: v1, member: preview}
        role: 预览
---

隔离示例图包，成员按声明顺序排列。
```

示例中 v2 以 v1 为制作前序，另有调用证据声明 v1 主图是实际输入；两条关系分别有其证据含义，不能互相推导。选择仍指向 v1，不因为 v2 出现而变化。占位证据仅为展示结构，不证明调用或媒体存在；真实登记须引用可回查的原始条目。

### 逻辑入口示例

同一集合用以下资源登记批次入口。目录或说明可变化，路径是导航而非历史快照。

```yaml
---
schemaVersion: 1
kind: resource
id: demo-batch
title: 示例实验批次
collection: demo-form
versions:
  - id: v1
    files: []
    members: []
    entries:
      - {kind: directory, path: projects/demo/experiment}
      - {kind: document, path: projects/demo/experiment/README.md}
---

实验入口；实际调用和观察保留在原说明中。
```

## Markdown 附加查询

以下接续同一个 `workspace`；示例筛选反映改标签后的状态：

```sh
resource-records show --root . --collection demo-form --kind resource --tag 留用 --query "sample look" --json
resource-records show --root . --query filename-marker --json
resource-records show --root . --query 隔离示例 --body --json
resource-records show --root . --query projects/demo/experiment --json
resource-records show --root . --slot appearance --tree
resource-records show 'demo-batch@v1' --root . --json
resource-records show demo-form --root . --json
resource-records trace 'demo-image@v1/main' --root . --type input --direction both --depth 2 --json
resource-records trace 'demo-pack@v1/main-view' --root . --type member --json
resource-records trace 'demo-image@v1/main' --root . --type selection --direction downstream --json
resource-records fetch 'demo-pack@v1/main-view' --root . --cache-dir ../cache --json
```

标题和文件名线索分别命中 `title` 和源卡的 `locations[].path`（不同于下文 Eagle 的 `filename`）。入口路径命中 `entries`，不会搜索目录里的文件。`show demo-form` 回读两个用途槽：`experiment-guide` 指向整个可变批次，`appearance` 固定到 `demo-image@v1/main`，两者都是代理暂选。关系查询区别实际输入、图包别名和项目选择。改取整个图包或 `demo-batch@v1` 应拒绝；不会把路径或任意图包成员当成唯一原件。

## YAML 离线预检示例

离线预检只需同版程序、随包 YAML 和登记的本地原件，不接触 Eagle。把三个请求复制到同一新目录：

| 请求文件 | 验证什么 |
| --- | --- |
| [eagle-register-pack.yaml](../examples/eagle-register-pack.yaml) | 两项原件登记、一条实际输入和一个有序图包。示例假设三个资源 ID 均为首次建立，因此三个定义各自填写 `title`。 |
| [eagle-edit.yaml](../examples/eagle-edit.yaml) | 编辑资源字段和关系角色。 |
| [eagle-remove-relation.yaml](../examples/eagle-remove-relation.yaml) | 按 ID 解除关系；不删除原件。 |

从该新目录执行以下 PowerShell，写入与登记摘要对应的两张 16×16 合成 PNG：

```powershell
New-Item -ItemType Directory originals | Out-Null
[IO.File]::WriteAllBytes("$PWD/originals/base.png", [Convert]::FromBase64String(
  'iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAIAAACQkWg2AAAAFklEQVR4nGMwathNEmIY1TCqYfhqAACCwm0QOr9/fgAAAABJRU5ErkJggg=='))
[IO.File]::WriteAllBytes("$PWD/originals/granite-original.png", [Convert]::FromBase64String(
  'iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAIAAACQkWg2AAAAFklEQVR4nGNYm3SEJMQwqmFUw/DVAAAt9dMQr3Le5gAAAABJRU5ErkJggg=='))
```

逐份运行 `resource-records batch --request-file <文件名> --json`；核对 `static-passed`、操作顺序、登记原件 SHA-256 与 `unchecked`。可在 YAML 副本中把**第二项**的 `expected_sha256` 改成第一项的摘要：预检应拒绝，证明格式正确不等于实际字节匹配。自行替换素材时须重新核准和钉住摘要，见[锁定登记字节](batch-requests.md#锁定登记字节)。

### 这些 Eagle 示例只做预检

这三个预检无需库绑定或插件。它们核对请求形状和登记字节，不判定目标 ID 是否已存在。对已命名 ID 追加版本不必重填标题；改名和首次建立用[各自的标题规则](batch-requests.md#eagle-资源标题)。库内能力、旧值和写后可见性须在获准目标上另验，见[写入门槛](eagle-write.md#eagle-写入启用门槛)。

## Eagle 隔离版本登记

只编写请求时，从下表取所需的一份即可；含 `source` 的样例另按[离线预检](#yaml-离线预检示例)准备两张合成 PNG（`originals/` 与 YAML 同级）。静态预检不需 Eagle。要演练全过程才复制四份到同一新目录，按表从上到下做；本教程选择每行单独预览、授权和应用，不是一份四项计划。预览并非应用的强制前置。

| 请求（各文件独立，不拼批） | 在全新专用夹具中依次应用时的核对点 |
| --- | --- |
| [eagle-first-auto.yaml](../examples/eagle-first-auto.yaml) | 首次自动领号，初始上界须为 0；预览给出 `1@v1`、首版当前，发布后核对原件摘要。 |
| [eagle-successor-reuse.yaml](../examples/eagle-successor-reuse.yaml) | 从确切 v1 改标题、清空标签并启用 v2；两版的正文、原件摘要一致，原卡展示两个引用，不应增加媒体卡。 |
| [eagle-correct-version.yaml](../examples/eagle-correct-version.yaml) | 仅订正 v1 的正文；无新版，v2 正文不变，当前仍为 v2。 |
| [eagle-successor-replace.yaml](../examples/eagle-successor-replace.yaml) | 从 v2 换原件并映射到未占用的 `"73"`；结果为 `73@v3`，默认不启用，当前仍在 `1@v2`。旧卡不改绑新原件。 |

```powershell
# 从隔离请求目录运行；把路径换成已按交付清单验真的候选包，不从 PATH 找同名程序。
$pkg = 'D:/sandbox/candidate/resource-records'
$rr = Join-Path $pkg 'bin/resource-records.exe'
$version = (Get-Content -Raw -LiteralPath "$pkg/native-runtime.json" | ConvertFrom-Json).runtimeVersion
if ((& $rr --version) -cne "resource-records $version") { throw '包和程序版本不符' }
$help = (& $rr help batch) -join "`n"
if (!$help.Contains('--preview') -or !$help.Contains('--expect-plan')) { throw '该程序不支持版本计划' }
$files = 'eagle-first-auto.yaml','eagle-successor-reuse.yaml',
         'eagle-correct-version.yaml','eagle-successor-replace.yaml'
foreach ($file in $files) {  # 只审一份时，将 $files 改为只含该文件的数组
  & $rr batch --request-file $file --json
  if ($LASTEXITCODE -ne 0) { throw "静态预检失败：$file" }
}
```

**只读预览第一项。** 另需已打开的专用 `demo-eagle` 空业务库、既有固定索引及获准使用的库外缓存（不是日用绑定）。已按[绑定说明](cli-operations.md#eagle-当前索引)在当前进程设好隔离固定条目 ID；将下列路径替换为已核对的绝对路径。预览访问库，不导入、不写卡。

```powershell
$bound = '--adapter','eagle','--library','D:/sandbox/demo.library','--library-id','demo-eagle',
         '--index-cache-dir','D:/sandbox/demo-index-cache'
$file = $files[0]
$raw = & $rr batch --request-file $file @bound --preview --json
if ($LASTEXITCODE -ne 0) { throw "不能取得库计划：$raw" }
$plan = ($raw | ConvertFrom-Json).result
if ($plan.status -ne 'previewed' -or $plan.libraryId -ne 'demo-eagle' -or
    $plan.planDigest -cnotmatch '^[0-9a-f]{64}$') { throw '不是有效的目标库计划' }
if ($plan.replayed) { throw '该请求已有回执；停止新登记演练，按原请求对账' }
$plan | ConvertTo-Json -Depth 20
```

**单独授权后才应用当前这一项。** 核对上表结果、成员、旧／新标题和计划摘要。若不是预期的空库／前序，停止，不用猜测的引用继续。按[写入指南](eagle-write.md)绑定固定索引插件，确认 Eagle 内置 HTTP v2（Build 21+）可用。保持同库且不并行手工改卡；本次写入及恢复范围获准后执行：

```powershell
$raw = & $rr batch --request-file $file @bound --apply --expect-plan $plan.planDigest --json
if ($LASTEXITCODE -ne 0) { throw "停止，保留请求、计划和逐项结果，先对账：$raw" }
$item = ($raw | ConvertFrom-Json).result.operations[0]
if ($item.status -ne 'applied' -or $item.evidence.indexPublished -ne $true) { throw '没有逐项发布证据' }
$item.evidence | ConvertTo-Json -Depth 20
```

依次选取余下每一项（将预览块的 `$file = $files[0]` 改为相应下标），分别预览、核准、提交和回读，不复用上一项摘要。只做到已授权的步骤。四项均已生效时，用新进程核对：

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

在 `show` 的 `result.selected` 比对 `snapshot`、`current` 和 `parent`；在 `fetch` 的 `result` 核对 `ref` 与 `sha256`：前两版对应第一张 PNG，第三版对应第二张。追溯应为 `73@v3 → 1@v2 → 1@v1`。再按索引中的媒体条目 ID 核对两张原卡（不计索引），而不是按同名搜索结果验收。预期：旧原件的名称是 v2 标题、备注含 v1 和 v2；换入的原件显示 v3 标题，备注中的 v3 不是当前版。将索引回读、原卡名称与备注的回读、客户端实看分别记录。以上是验收预期，不是实机结果。

要试另外两种[后继组合](batch-requests.md#eagle-版本登记与订正)，**分别从已完成订正、尚未执行末行的隔离基线开始**。复制末行请求并给新意图独立的 `request_id`：同号换原件只去掉 `target_id`，预期 `1@v3`、新原件摘要；换号复用只去掉 `source` 和 `expected_sha256`，预期 `73@v3`、仍为 v2 的原件摘要。默认都不启用。若原请求曾经提交且结果未知，不做这些变体，先按[恢复与对账](batch-requests.md#恢复与对账)核实原请求。
