### Case TEST-EVIDENCE-PROJECT-CACHE-SOURCE-001: 项目目录检查拒绝来源不符的实体缓存

Tests:
- `test:84b083273ff1189d5851663c6c4e869eea4df197735a556df2b52b7ec744dd7b`

Tags:
- `repository-tooling`

Contract:
- 缓存命中要求快照来源与本次独立计算的项目来源一致。来源不符时重新枚举实体。

Proves:
- 当前 revision 对应的缓存文件内含 scope 不符的完整空快照。项目检查从夹具实际注册的单个测试得到完整覆盖并返回成功。
