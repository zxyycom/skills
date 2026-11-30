### Case RESOURCE-EAGLE-CURRENT-HISTORY-001: Eagle 旧库兼容读取不扫历史

Tests:
- `test:d08f27dca07f1ca66d4090042021349846c9c22c3ab4e5da9371d9bbff9d27fc`

Tags:
- `resource-records`

Contract:
- 在旧库兼容读取路径，缺少当前指针会拒绝普通查询；维护预检可以读取旧历史。普通 CLI 不更新旧指针。

Proves:
- 比较 1 条和 12 条旧历史：无指针时只探测指针，预演无写入；测试专用路径将旧末端设置为读夹具的指针。损坏非当前祖先后仍能查到末端标题，transport 只使用指针标签和当前对象 ID。设置夹具指针不是生产写入证据。
