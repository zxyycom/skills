### Case GATE-RELEASE-VERSION-FAILURE-001: 准备、版本或打包失败不能形成成功交付

Tests:
- `test:35bbd5ea3bc4ccb1baf57d7c762185360a488abd2d33a3bb5dce01d2d8458210`
- `test:393fe65568ebfeef07f6bbba50ea78d564a2fb352aeed20d8ac48088f4ed1e06`

Tags:
- `repository-tooling`

Contract:
- prepare unavailable、版本问题或 pack 异常都不能形成成功交付；准备或版本失败时不得调用打包。

Proves:
- 使用生产 release Checks 注入已准备的版本问题，授权 Check 失败、诊断保留问题详情；prepare 抛错时准备 Check 为 unavailable。两种 Run 均失败且未调用打包。
- 注入 pack 异常，打包 Check 和 Run 均失败，打包诊断包含该异常详情。
