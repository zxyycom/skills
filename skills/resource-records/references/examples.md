# 资源记录示例

用同版 Windows `resource-records.exe`（本文命令写成 `resource-records`），先核对 `--version`、`--help`。第一次使用选 [Markdown 本机路径](#markdown-从零到取件及改标签)，不需要 Eagle；只想编写登记请求则选 [Eagle 离线预检](#yaml-静态预检与应用示例)。

## Markdown 从零到取件及改标签

1. 创建全新的临时目录，分设 `workspace`、`cache`、`recovery` 三个同级目录。在 `workspace/resources/records/` 保存下文[四张样例卡](#样例卡集合版本图包与逻辑入口)（每个 YAML 围栏的全部内容各存为一个 UTF-8 `.md` 文件，包括 `---` 和正文）。创建 `workspace/fixture/`，在其中的 `filename-marker.txt` 写入五字节 `hello`（无 BOM、无换行）；PowerShell 可在 `workspace` 下用 `Set-Content -LiteralPath fixture/filename-marker.txt -Value hello -NoNewline -Encoding utf8NoBOM`。将 [markdown-tags.yaml](../examples/markdown-tags.yaml) 复制到 `workspace`。
2. 进入 `workspace`，逐条执行，下步仅在上步成功时继续。索引生成、标签修改和缓存写入仅对本夹具执行：

   ```sh
   resource-records maintenance rebuild-index --root . --apply
   resource-records show --root . --query "sample look" --json
   resource-records show 'demo-image@v1/main' --root . --json
   resource-records trace 'demo-image@v1/main' --root . --type input --direction downstream --json
   resource-records fetch 'demo-image@v1/main' --root . --cache-dir ../cache --json
   resource-records batch --request-file markdown-tags.yaml --json
   resource-records batch --request-file markdown-tags.yaml --adapter markdown --root . --library-id demo-markdown --recovery-dir ../recovery --apply --json
   resource-records show demo-image --root . --json
   resource-records maintenance check-index --root .
   ```

   预期：标题命中 `demo-image`；输入反链来自 v2；取件 SHA-256 等于样例卡主文件的摘要；预检返回 `static-passed`，应用返回该项 `applied`，新进程回读标签由 `候选` 变为 `留用`，索引检查通过。需要核对项目选择、正文搜索和图包时再看[附加查询](#markdown-附加查询)。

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

## YAML 静态预检与应用示例

离线预检只需同版程序、随包 YAML 和登记的本地原件，不接触 Eagle。把三个 Eagle 请求复制到同一新目录，在其下创建 `originals/`。以下 PowerShell 从该新目录写入两张不同的 16×16 合成 PNG，与登记示例的 SHA-256 对应；不需要下载素材。

```powershell
New-Item -ItemType Directory originals | Out-Null
[IO.File]::WriteAllBytes("$PWD/originals/base.png", [Convert]::FromBase64String(
  'iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAIAAACQkWg2AAAAFklEQVR4nGMwathNEmIY1TCqYfhqAACCwm0QOr9/fgAAAABJRU5ErkJggg=='))
[IO.File]::WriteAllBytes("$PWD/originals/granite-original.png", [Convert]::FromBase64String(
  'iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAIAAACQkWg2AAAAFklEQVR4nGNYm3SEJMQwqmFUw/DVAAAt9dMQr3Le5gAAAABJRU5ErkJggg=='))
```

逐份运行 `resource-records batch --request-file <文件名> --json`；核对 `static-passed`、操作顺序、登记原件 SHA-256 与 `unchecked`。可在 YAML 副本中把**第二项**的 `expected_sha256` 改成第一项的摘要：预检应拒绝，证明格式正确不等于实际字节匹配。自行替换素材时须重新核准和钉住摘要，见[锁定登记字节](batch-requests.md#锁定登记字节)。

### 获准后的 Eagle 回读

先由操作员在 Eagle 创建或打开独立测试库，确认官方插件已就绪、实际路径和获准的库 ID。新空库先按[索引准备](cli-operations.md#显式维护恢复与旧归档)做初始化预检，获准后才应用初始化。以下用 `demo-eagle`；如果隔离库已有不同 ID，同步修改请求副本和命令，不重绑原库。创建独立、已存在的库外缓存与恢复目录。

| 请求顺序 | 应用前提与新进程回读 |
| --- | --- |
| [登记、输入关系与图包](../examples/eagle-register-pack.yaml) | 使用上述合成原件。回读 `demo-base`、`demo-edit` 和 `demo-pack@v1`；查输入边，分别取图包的 `base`、`edited` 核对摘要。证据是夹具占位，业务请求须改填真实调用定位。 |
| [编辑标题、标签、备注和关系角色](../examples/eagle-edit.yaml) | 回读确认登记结果与 `expected` 一致；应用后查标题与文件名、标签、备注和边的 `role`，确认端点与输入顺序未变。 |
| [解除关系](../examples/eagle-remove-relation.yaml) | 确认目标边；应用后用双向 `trace` 检查该边消失，以 `show` 确认两端资源仍在。 |

```sh
resource-records batch --request-file "<路径>/eagle-register-pack.yaml" --adapter eagle --library "<隔离Eagle库>" --library-id demo-eagle --recovery-dir "<库外恢复目录>" --apply --json
resource-records trace 'demo-edit@v1' --adapter eagle --library "<隔离Eagle库>" --library-id demo-eagle --type input --direction both --json
resource-records fetch 'demo-pack@v1/base' --adapter eagle --library "<隔离Eagle库>" --library-id demo-eagle --cache-dir "<库外缓存目录>" --json
```

换请求文件时保持库绑定和恢复目录不变；前一批结果不明时先[对账](batch-requests.md#恢复与对账)，不执行下一批。

### 分开验收 Eagle 标题与原始文件名

不可只在预制索引中填 `title` 验搜索。应用登记请求后，在新进程分别搜索 `violet-title-before` 和 `granite-original.png`；前者应在 `demo-edit@v1` 命中 `title`，后者命中 `filename`，不要用同时出现在两字段里的词。在同一隔离库应用编辑请求（首项仅改标题）后重复查询：`amber-title-after` 命中 `title`，旧词不再命中该引用，`granite-original.png` 仍在同一引用命中 `filename`。

```sh
resource-records show --adapter eagle --library "<隔离Eagle库>" --library-id demo-eagle --query "violet-title-before" --json
resource-records show --adapter eagle --library "<隔离Eagle库>" --library-id demo-eagle --query "granite-original.png" --json
resource-records show --adapter eagle --library "<隔离Eagle库>" --library-id demo-eagle --query "amber-title-after" --json
```

按实际执行阶段核对各探针，不在登记前预置标题或改写索引来取得命中。Eagle 的旧记录可能没有标题；不能把文件名命中或界面显示名算成标题命中。
