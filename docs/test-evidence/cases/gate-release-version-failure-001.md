### Case GATE-RELEASE-VERSION-FAILURE-001: 发布授权和打包依赖前置检查成功

Tests:
- `test:35bbd5ea3bc4ccb1baf57d7c762185360a488abd2d33a3bb5dce01d2d8458210`
- `test:393fe65568ebfeef07f6bbba50ea78d564a2fb352aeed20d8ac48088f4ed1e06`
- `test:7795ed2515d72eb0607c8553ab51afc998def0fc11506549c135f106d3ec43b4`
- `test:a8d354c408963128813e6eb1ddf0464e27f0ef55ee1ac63cb7e1a14226979399`

Tags:
- `repository-tooling`

Contract:
- 发布时，质量检查和快照准备通过后才可授权版本；打包须取得授权，打包错误使本轮发布失败。

Proves:
- 发布定义中，版本授权依赖全部非交付检查及准备步骤，打包依赖环境与授权。原生调度中，准备成功但类型检查失败时，授权和打包均为 `unavailable`，打包器未被调用。
- 准备抛错时准备检查为 `unavailable`；发现版本问题时授权失败并报告原因。两种情形均未调用打包器。打包器自身抛错时，打包检查和整轮发布均失败，诊断保留错误详情。
