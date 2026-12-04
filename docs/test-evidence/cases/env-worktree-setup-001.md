### Case ENV-WORKTREE-SETUP-001: 关联工作树重复配置后仍使用主项目根和仓库 hook

Tests:
- `test:a5bd479d50d8688803daeae3e539e0df79b9367b34804ae5a107109d304f5c9e`

Tags:
- `repository-tooling`

Contract:
- 在关联工作树重复执行仓库配置，任务根仍为主工作树，仓库 hook 仍可用。

Proves:
- 连续两次运行 `setup-repository.js` 均报告主工作树为任务根。Git 本地配置中只有一个 `.githooks` 路径；在关联工作树执行 `git commit` 被夹具的 pre-commit 阻止并留下执行标记。
