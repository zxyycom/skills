### Case DECISION-CLI-ARGS-001: 顶层帮助公开统一命令

Tests:
- `test:c209ce883e90a6cb1a1c72428c8adbcfa41fed5a6a6abec08fd89e32659a7fec`

Tags:
- `decision-records`

Contract:
- 顶层帮助公开统一读写入口而非已被合并的旧命令；batch 帮助示出三种执行方式的入口。

Proves:
- 真实原生 CLI 的顶层命令表包含 show、batch，不列出 evolve、new、show-candidate、candidates、search 或 list。
- help batch 展示 operations 根和 --apply、--preflight；此节点不证明具体动作的完整字段。
