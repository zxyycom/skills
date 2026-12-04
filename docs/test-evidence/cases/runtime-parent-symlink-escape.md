### Case RUNTIME-PARENT-SYMLINK-ESCAPE-001: 源码采集与构建拒绝父目录链接逃逸

Tests:
- `test:2bf1977bfc5d83e9b71849c962c59ed340929670157bc03d8244111dded6b042`

Tags:
- `repository-tooling`

Contract:
- runtime 源码必须仍位于工作区可信 tools 根；普通文件身份不允许通过祖先 symlink 逃出可信边界。
- 捕获源码事实及根据事实复制文件时都重新验证边界；不承诺抵御恶意并发替换的 sandbox。

Proves:
- 健康闭包先捕获 facts，再将父目录替换成指向工作区外的链接；重新 capture 和使用原 facts 的 build 均明确报告逃出可信 tools，未创建 skills 输出且外部文件字节保持不变。
- 不观测拒绝前是否请求或读取过外部字节，也不证明对并发路径替换的隔离。
