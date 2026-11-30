# 资源记录示例

用同版 `resource-records`（Windows 为 `resource-records.exe`；示例中的命令名须解析到这个程序），先核对 `--version`、`--help`。第一次使用选 [Markdown 本机路径](#markdown-从零到取件及改标签)，不需要 Eagle；只想编写登记请求则选 [Eagle 离线预检](#yaml-离线预检示例)。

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

这三个预检无需库绑定或插件。它们核对请求形状和登记字节，不判定目标 ID 是否已存在。对已命名 ID 追加版本不必重填标题；改名和首次建立用[各自的标题规则](batch-requests.md#eagle-资源标题)。库内能力、旧值和写后可见性须在获准目标上另验，见[写入门槛](cli-operations.md#eagle-写入启用门槛)。
