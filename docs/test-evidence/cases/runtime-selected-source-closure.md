### Case RUNTIME-SELECTED-SOURCE-CLOSURE-001: 只采集所选入口的真实传递源码

Tests:
- `test:356ad4590b6b2f92f9a2d2cce31ec9397eb97755eb1c289ff8b220481df76e6a`

Tags:
- `repository-tooling`

Contract:
- 所选入口的源码集合沿模块引用递归确定，循环引用应终止，缺少传递依赖须报告。

Proves:
- 从 `alpha` 入口采集，`.js` 引用解析到 `.ts` 源码；与共享文件形成循环时，结果只含这两个文件。无关文件中的转义导入路径不影响结果。
- 让共享文件引用不存在的文件，采集报错并指明缺失路径。
