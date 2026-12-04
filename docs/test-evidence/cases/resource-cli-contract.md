### Case RESOURCE-CLI-CONTRACT-001: 非 Unicode 查找参数使用正常 JSON 参数错误

Tests:
- `test:99331eb72a792af6055d334d21dd097186ff64c5b2955d101166ec7a739c407c`

Tags:
- `resource-records`

Contract:
- 操作系统不能转成 Unicode 的实参仍应得到所请求的机器参数诊断。

Proves:
- 真实 `resource-records show` 收到非 Unicode 的 `--tag` 值及其后的 `--json`，以退出码 2 返回标明 `show` 和非法参数的 JSON。
