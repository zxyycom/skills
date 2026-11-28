# Windows 冻结候选证据

CLI `0.2.15` 与资源 skill v8 来自同一 Git index 冻结快照（基线 HEAD `7e50a6aafeb7ef7877b65cee7e3d58f7ad07c4b8`，不等同于该提交）。源码 SHA-256：`555998d1e27c009409c9db6f76234f7e33b45a4e0b824ddebfc0501a293ef0c0`。Rust `1.98.1`、`x86_64-pc-windows-msvc`，按锁定依赖离线构建。

| 资源制品 | SHA-256 |
| --- | --- |
| `resource-records-native.zip`（v8） | `b279946d6210e1ebdefacfb646185f18c00af1eca3d43b4a84eafa09cfd10b70` |
| `resource-records.exe` | `b7ab7c0310a7066fe4d529856ecc7c8276df4b4d74c914b7aec99b05cc15fddd` |
| `resource-records-0.2.15-x86_64-pc-windows-msvc.zip` | `42aef58d0efc38ba2686694f919290c7da76961a050448ddadbe451d89dd935c` |

交付目录标识：`record-native-acceptance-win-0.2.15-555998d1-01a221d0`。制品长度及摘要与 `artifact-identity.json` 一致；运行时 ZIP 的唯一成员与交付 EXE 逐字节相同。三个角色（`resource-records`、`decision-records`、`investigation-report`）的版本、帮助及隔离实包烟测通过（`smoke-02.log`）。随包 Markdown 样例在显式隔离绑定下完成建索引、查询、追溯及取件，YAML 静态预检无写入（`artifact-checks-02/result.json`）。

**最终捕获对照：** 新树 `4778e4b596e69bce56c1d2942a35785a9e372a45` 相对 `d7327190` 仅改两行伴随 skill 元数据（`decision-records` v130、`investigation-report` v122）；三个角色的 EXE、资源 skill v8 ZIP 及全部 Windows 运行时 ZIP 逐字节一致，复用原资源实测。新清单见交付目录 `record-native-acceptance-win-0.2.15-4778e4b5-01a221d0` 的 `artifact-identity.json`。

## 2.1 查询与取件

- **查询和正向取件：** Astra 的分层核验以[原生 CLI 夹具](../../../tools/record-cli/tests/resource_records/daily.rs)覆盖标题、文件名、组合筛选、双向关系、图遍历截断与确切取件；冻结 Windows EXE 另通过上述随包样例。
- **冻结 EXE 指纹负例：** `b7ab…` 对坏原件和被污染缓存均返回退出码 `1`、错误码 `resource-error`。坏原件不发布缓存；被污染缓存不覆盖已有文件。两例前后的原件、索引及已有缓存文件身份与 SHA-256 一致，缓存和恢复目录条目未变。回执见交付目录内 `fetch-fingerprint-RBf93H/fetch-fingerprint-evidence.json`。
- **Eagle 索引读取：** [客户端夹具](../../../tools/record-cli/src/resource_records/eagle/tests/current.rs)中，修订历史长度为 1 和 12 时，日常查询实际发出的 `item_get` 均不超过 3 次，只请求当前指针和对应修订。此结果仅衡量客户端请求，不证明真实插件的服务端扫描成本或时延。

本记录不覆盖 Linux、发布安装、客户端加载或 Eagle 写入验收，也不代签 2.2、2.3。

## Windows 门禁分层

核验对象为冻结树 `d7327190`：

- **原 `record-rust` 门禁：** 20 项通过，0 项断言失败，1 项超时（`test:check`，限时 120 秒）。原门禁未全通过。
- **同快照单跑：** `test:check` 133 项通过、4 项因平台跳过、0 项失败，耗时 159.2 秒；原生测试覆盖 519 项。单跑结果不改写原门禁的超时记录。
- **格式复核：** 825 处工作树 CRLF 差异逐文件与 LF blob 对照，统一行尾后内容一致；隔离快照的 `format:check` 通过。
