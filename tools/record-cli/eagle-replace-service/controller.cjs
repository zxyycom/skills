"use strict";
const fs = require("node:fs/promises");
const { randomBytes, randomUUID } = require("node:crypto");
const { localPath, plainPath } = require("./paths.cjs");
const { DEFAULT_PORT, validPort, windowsSettings } = require("./settings.cjs");
const { serve } = require("./service.cjs");

function createController(eagle, { settings = windowsSettings(), onChange = () => {} } = {}) {
  let port = DEFAULT_PORT;
  let phase = "loading";
  let current;
  let work;
  let exited = false;
  // An SDK call can outlive revocation. Keep the gate across listener generations.
  const writeGate = { busy: false };
  const state = () => ({ phase, port, libraryPath: current?.libraryPath ?? null, mode: current?.mode ?? null });
  function show(next, message = "") {
    phase = next;
    onChange(state(), message);
  }

  function stop(message = "服务已停止。") {
    if (!current) return work;
    const stopped = current;
    current = undefined; // Revoke synchronously, even if starting or about to publish.
    stopped.listener?.abort();
    show("stopping");
    work = work.then(async () => {
      try {
        if (stopped.publishing) await settings.write({ port, session: null });
        show("stopped", message);
      } catch {
        show("blocked", "服务已停止，但会话快照清除失败。请检查设置权限，再重新打开面板。");
      }
    });
    return work;
  }

  eagle.onLibraryChanged(() => { void stop("活动库已切换，旧会话已撤销。请手动启动新会话。"); });
  eagle.onPluginBeforeExit(() => {
    exited = true;
    void stop();
  });

  // Opening the panel may clear a stale snapshot but must never listen or resume its session.
  work = (async () => {
    try {
      const saved = await settings.read();
      port = saved.port;
      if (saved.session !== null) await settings.write({ port, session: null });
      show("stopped");
    } catch {
      show("blocked", "无法安全读取或清除设置。请检查设置格式、权限和路径。");
    }
  })();

  function savePort(next) {
    if (phase !== "stopped" || exited) throw new Error("Service must be stopped");
    if (!validPort(next)) {
      show("stopped", "端口须为 1–65535 的整数。");
      return;
    }
    show("saving");
    work = (async () => {
      try {
        await settings.write({ port: next, session: null });
        port = next;
        show("stopped", "端口已保存，服务未启动。");
      } catch {
        // A failed helper can have already committed its atomic rename.
        try {
          const saved = await settings.read();
          if (saved.session !== null) throw new Error("Unexpected session while stopped");
          port = saved.port;
          show("stopped", "端口保存失败；已回读当前端口，服务未启动。");
        } catch {
          show("blocked", "端口保存失败且无法回读。请检查设置，再重新打开面板。");
        }
      }
    })();
    return work;
  }

  function start(mode) {
    if (phase !== "stopped" || exited) throw new Error("Service must be stopped");
    if (mode !== "read" && mode !== "read-write") throw new Error("Invalid session mode");
    const libraryPath = localPath(eagle.library?.path);
    if (!libraryPath) {
      show("stopped", "请先打开一个本地 Eagle 库。");
      return;
    }
    const attempt = { libraryPath, mode, listener: undefined, publishing: false };
    current = attempt;
    show(mode === "read-write" ? "authorizing" : "starting");
    function requireCurrent() {
      if (current !== attempt || exited || localPath(eagle.library?.path) !== libraryPath) throw new Error("Library changed");
    }
    work = (async () => {
      try {
        if (mode === "read-write") {
          const answer = await eagle.dialog.showMessageBox({
            type: "warning",
            title: "授权本次读写会话",
            message: "允许本机持有会话凭据的程序替换此 Eagle 库中的条目原件？",
            detail: libraryPath,
            buttons: ["取消", "授权并启动"],
            defaultId: 0,
            cancelId: 0
          });
          requireCurrent();
          if (answer?.response !== 1) {
            current = undefined;
            show("stopped", "读写授权已取消，服务未启动。");
            return;
          }
          show("starting");
        }
        await plainPath(libraryPath);
        if (!(await fs.lstat(libraryPath)).isDirectory()) throw new Error("Invalid library");
        requireCurrent();
        const session = { id: randomUUID(), token: randomBytes(32).toString("base64url"), libraryPath, mode };
        attempt.listener = await serve(eagle, port, session, {
          active: () => current === attempt && phase === "running",
          invalidate: () => { if (current === attempt) void stop("服务或活动库已变更，旧会话已撤销。"); },
          writeGate
        });
        requireCurrent();
        attempt.publishing = true;
        await settings.write({ port, session });
        requireCurrent();
        show("running");
      } catch (error) {
        await failedStart(attempt, error);
      }
    })();
    return work;
  }

  async function failedStart(attempt, error) {
    attempt.listener?.abort();
    if (current !== attempt) return;
    current = undefined;
    try {
      if (attempt.publishing) await settings.write({ port, session: null });
      show("stopped", error?.code === "EADDRINUSE"
        ? "端口已被占用。服务未启动，请在停止时改用其他端口。"
        : "无法启动服务。请检查活动库、端口和安全设置。");
    } catch {
      show("blocked", "服务未启动，但无法清除会话快照。请检查设置权限。");
    }
  }

  return { ready: work, state, start, stop, savePort };
}

module.exports = { createController };
