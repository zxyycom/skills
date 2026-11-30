### Case GATE-SCRIPT-ADAPTER-001: 项目命令配置与直接重跑 argv 保持明确边界

Tests:
- `test:9529e14512893972e4458d422aec6da67916f618df53ac97969587dafa6c247e`
- `test:f0695c8222a376aa1edd36578404ad42cabc1c0cea2fe1bbb64f8f5383490824`

Tags:
- `repository-tooling`

Contract:
- package 与 semantic Check 声明原生命令的 executable、参数数组、继承环境、transcript 和执行限额；直接重跑提示必须保留含空格或单引号的 argv 边界。

Proves:
- 全部 release-required package 命令精确使用 bun 与 run/script 参数，全部 semantic 命令匹配 catalog 的 executable/argv；两类命令均使用 inherit、transcript，并限制 stdout/stderr 各 16 MiB。仅 `script:test:check` 与 `test:record-rust:cargo` 分别使用 240 秒和 360 秒期限，其余均为 120 秒。
- 含空格和单引号的文件参数被格式化为保持单一参数的 shell 引用。
