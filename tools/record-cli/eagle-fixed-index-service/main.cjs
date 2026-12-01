"use strict";

const path = require("node:path");

let stop;
let closing = false;
let starting = false;
eagle.onPluginBeforeExit(() => {
  closing = true;
  stop?.();
});
eagle.onPluginCreate(async (plugin) => {
  if (starting || stop || closing) return;
  const status = document.querySelector("#status");
  const localAppData = process.env.LOCALAPPDATA;
  if (!path.isAbsolute(localAppData ?? "")) {
    status.textContent = "未启用：LOCALAPPDATA 不是本机绝对路径。";
    return;
  }
  const config = path.join(
    localAppData,
    "resource-records",
    "eagle-fixed-index-service.json"
  );
  starting = true;
  try {
    const { start } = require(path.join(plugin.path, "service.cjs"));
    stop = await start(eagle, config, () => {
      if (!closing) status.textContent = "后台信箱监听已停止。请先对账，再重新加载插件；不要重发原请求。";
    });
    if (closing) {
      stop();
      return;
    }
    status.textContent =
      "后台服务已读取独立绑定；仅可替换固定索引，或同步其中已发布的受管卡展示。";
  } catch {
    if (!closing) status.textContent = "未启用：绑定配置无效，或无法启动信箱监听。";
  } finally {
    starting = false;
  }
});
