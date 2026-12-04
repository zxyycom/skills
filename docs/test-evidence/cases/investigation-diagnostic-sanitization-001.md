### Case INVESTIGATION-DIAGNOSTIC-SANITIZATION-001: Git 失败不泄露子进程 stderr

Tests:
- `test:459520c2533f7f1ea9b9adcafbd31ab8a0f4e52ec87c232894cdbec635fb24a6`

Tags:
- `investigation-report`

Contract:
- Git 子进程失败的外部 stderr 不得直接泄露到调查 CLI 输出。

Proves:
- 在 Unix 临时工作目录中，真实 `stage --json` 启动假 Git；假 Git 向 stderr 写入无害标记后使工作区探测失败。命令的 stdout 和 stderr 均不含该标记，JSON 保留工作区探测失败的提示。
