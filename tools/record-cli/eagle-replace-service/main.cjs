"use strict";
let server;
let closing = false;
let starting = false;
eagle.onPluginBeforeExit(() => {
  closing = true;
  server?.close();
});
eagle.onPluginCreate(async (plugin) => {
  if (closing || starting || server) return;
  starting = true;
  const status = document.querySelector("#status");
  try {
    server = await require(
      require("node:path").join(plugin.path, "service.cjs")
    ).start(eagle);
    if (closing) server.close();
    else status.textContent = "替换服务运行中，仅监听本机。";
  } catch {
    if (!closing)
      status.textContent = "替换服务未启用：令牌无效或本机端口不可用。";
  } finally {
    starting = false;
  }
});
