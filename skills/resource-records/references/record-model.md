# Markdown 资源记录模型

本页定义 Markdown 卡与其索引的字段、引用和跨字段约束；机器结构见[记录 schema](resource-record.schema.json)及[索引 schema](resource-index.schema.json)。Eagle 库的条目不是这些 Markdown 文件。这里描述可读记录的结构，不把每个字段宣称为 YAML 可写；具体写入范围见 [YAML 请求](batch-requests.md#静态预检与应用)。两种存储的操作入口见[CLI 契约](cli-operations.md)。

## 存放、身份与字段

记录默认放在工作区 `resources/records/` 的直接普通 Markdown 文件中；指定 `--resources-dir` 时位于该目录的 `records/` 下。YAML frontmatter 保存结构，正文解释用途、判断和限制；文件名不是身份。`schemaVersion: 1`；集合和资源 ID 全局唯一，ID、版本和成员键区分大小写，只允许字母、数字、`-_.`。中文可用于标题和标签。索引的 `sourceRevision` 是整张卡片 UTF-8 文本换行归一化后的 `sha256:<小写十六进制>`，用于对照源卡，不是媒体 SHA-256。

阅读或起草源卡可参考[集合](../templates/collection.md)、[文件资源](../templates/resource.md)和[逻辑入口模板](../templates/logical-resource.md)。模板不授予建卡、改卡或重建索引的权限。

- 集合可有一个 `parent`、标签和 `selections`；资源恰归属一个集合并有至少一个版本。
- 版本分为逻辑入口与文件／图包两种：有 `entries` 时其数组非空，`files` 和 `members` 均为空；没有 `entries` 时，`files` 和 `members` 至少一个非空。同一版本的 `files` 与 `members` 共享 ID 命名空间，彼此不得重名；`entries` 没有 ID，不属于该命名空间。版本 `parents` 表示制作沿革，不代表现行用途。
- 逻辑入口为 `{kind: directory, path}` 或 `{kind: document, path}`，路径相对工作区，遵循下述路径约束；一个版本可有多个入口，不要求对应一个目录。入口是可变内容的导航，不是文件身份、哈希或历史快照；CLI 校验路径形式，不核验入口及其内容是否存在。
- 用途选择属于声明它的集合、不继承，目标必须属于该集合或其后代；逻辑版本可用 `{resource, version}` 整体选用。入口路径没有成员 ID，不能填入 `member`。slot 在集合内唯一，basis 明确是 `agent-provisional`、`user-preference` 或 `user-confirmed`。

## 精确引用、文件与路径

- 精确引用为 `{resource, version, member?}`。文件和图包成员引用必须指定 member；图包成员须指向目标资源版本的 `files` 中的文件；目标可以属于其他资源，但不得指向图包成员或嵌套图包。图包顺序以声明顺序为准。
- 文件 role 为 `primary` 或 `derivative`；`sha256` 未知时为 null，缺少哈希或稳定位置时 `gap` 必填。
- 位置为 `{kind: workspace, path}` 或 `{kind: external, storage, path, custody}`，均使用对应根下相对路径，路径不允许 NUL、反斜杠、冒号、空组件或 `.`、`..` 组件；custody 指向工作区内保管说明。
- 证据为 `{path, locator?}`，路径相对工作区，locator 标识文档条目。

## 关系与证据

- 文件 relations 的 type 为 `input`、`preview-of` 或 `reference`，含 target、evidence 和 scope；target 必须恰为 `{record: 精确文件引用}`、`{evidence: 证据}`、`{unknown: 原因}` 之一。
- `input` 的 evidence 必须定位调用条目，order 为同一输出文件同一调用内唯一正整数，反映真实输入顺序。
- 未登记和未知目标是追溯终点，不是已登记的依赖边。反向关系派生；完全重复关系错误，不同作用的同目标关系允许。
- 其他关系和选择可引用反馈或资产说明等各自原 owner 的证据，不要求定位调用条目。原始证据由其 owner 保留。

## 图与循环

集合父子、版本 parents 和文件依赖分别校验循环；文件依赖只包含 input 与 preview-of，并解析图包别名。reference、集合归属、用途选择不参与文件依赖环判断。预览引用本版本主文件合法。标签只用于精确筛选，不代替层级或选择。
