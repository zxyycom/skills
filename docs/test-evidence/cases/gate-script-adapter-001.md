### Case GATE-SCRIPT-ADAPTER-001: 直接重跑提示保留参数边界

Tests:
- `test:9529e14512893972e4458d422aec6da67916f618df53ac97969587dafa6c247e`

Tags:
- `repository-tooling`

Contract:
- 直接重跑提示必须保留含空格或单引号的参数边界。

Proves:
- 含空格和单引号的文件参数被格式化为保持单一参数的 shell 引用。
