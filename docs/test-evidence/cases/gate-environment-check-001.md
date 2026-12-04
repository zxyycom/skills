### Case GATE-ENVIRONMENT-CHECK-001: Gate 通过有界环境命令保护全部生产结果

Tests:
- `test:c02ca06bc8ec1eef299bad54c0368e5dfeb0faa24d890c5670b7f6faf7dbfaf2`
- `test:de5c55d425045eecb823a94dc851acdc2a84d241ed114ec7c908c0b19ae52464`

Tags:
- `repository-tooling`

Contract:
- 其余 Gate 检查依赖环境检查。它以有界子进程检查工具和必要版本，不要求先配置仓库。

Proves:
- Gate 定义调用 `node scripts/environment.js gate`，继承环境并保存命令记录，设置 30 秒超时和 1 MiB 输出上限；其余检查均依赖此项。
- 未配置仓库的夹具以 Bun 1.4.4、Node 24.18.0、SCC 4.0.0 通过；换成 SCC 4.0.1 则失败并指出所需版本。两次运行的工具日志都没有安装器调用。
