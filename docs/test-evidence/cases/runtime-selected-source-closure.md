### Case RUNTIME-SELECTED-SOURCE-CLOSURE-001: 只采集所选入口的真实传递源码

Tests:
- `test:356ad4590b6b2f92f9a2d2cce31ec9397eb97755eb1c289ff8b220481df76e6a`

Tags:
- `repository-tooling`

Contract:
- 窄生成沿 entry 的递归模块引用采集，保留 shared 闭包并容忍循环，不全扫无关源码；传递依赖缺失时不能视作采集成功。

Proves:
- 真实 ast-grep 采集只得到 alpha 与 shared 两文件，.js 引用归一为 .ts 且循环终止，无关文件的 escaped import 不阻断。
- 选中 shared 引入缺失的传递文件时，采集失败并定位缺失文件。
