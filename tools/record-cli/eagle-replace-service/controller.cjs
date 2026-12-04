"use strict";
const fs = require("node:fs/promises");
const { randomBytes, randomUUID } = require("node:crypto");
const { localPath, plainPath } = require("./paths.cjs");
const { DEFAULT_PORT, validPortPreference, windowsSettings } = require("./settings.cjs");
const { serve } = require("./service.cjs");
const { diagnostic } = require("./diagnostic.cjs");

function explain(message, error) {
  const cause = diagnostic(error);
  return `${message} ${cause.code ? `[${cause.code}] ` : ""}${cause.message}`;
}

function createController(eagle, { settings, onChange = () => {} } = {}) {
  let port = DEFAULT_PORT;
  let portPreference = "auto";
  let phase = "loading";
  let message = "";
  let failure = false;
  let portConflict = false;
  let current;
  let work;
  let exited = false;
  // An SDK call can outlive revocation. Keep the gate across listener generations.
  const writeGate = { busy: false, inFlight: null };
  const state = () => ({
    phase,
    message,
    failure,
    portConflict,
    portPreference,
    port: phase === "running" ? port : null,
    libraryPath: current?.libraryPath ?? localPath(eagle.library?.path),
    mode: current?.mode ?? null,
    inFlight: writeGate.inFlight ? { ...writeGate.inFlight } : null,
    lastReplacementFailure: writeGate.lastFailure ? {
      ...writeGate.lastFailure,
      diagnostic: { ...writeGate.lastFailure.diagnostic }
    } : null
  });
  function show(next, notice = "", { error, conflict = false } = {}) {
    phase = next;
    message = error ? explain(notice, error) : notice;
    failure = !!error;
    portConflict = conflict;
    onChange(state(), message);
  }

  function loadSaved(saved) {
    port = saved.port;
    portPreference = saved.portPreference ?? saved.port;
  }

  const saveSnapshot = (session) => settings.write({ port, portPreference, session });

  function stop(notice = "服务已停止。", error) {
    if (!current) return work;
    const stopped = current;
    current = undefined; // Revoke synchronously, even if starting or about to publish.
    if (phase === "authorizing") {
      // The native dialog may settle later. It owns no listener or snapshot to clean up.
      work = Promise.resolve();
      show("stopped", notice);
      return work;
    }
    stopped.listener?.abort();
    show("stopping");
    work = work.then(async () => {
      try {
        if (stopped.publishing) await saveSnapshot(null);
        show("stopped", notice, { error });
      } catch (clearError) {
        show("blocked", "服务已撤销。请修复会话快照权限后重新加载插件。", { error: clearError });
      }
    });
    return work;
  }

  eagle.onLibraryChanged(() => {
    if (current) void stop("活动库已切换。请为当前库手动启动新会话。");
    else onChange(state(), message);
  });
  eagle.onPluginBeforeExit(() => {
    exited = true;
    void stop();
  });

  // Opening the panel may clear a stale snapshot but must never listen or resume its session.
  work = (async () => {
    try {
      settings ??= windowsSettings();
      const saved = await settings.read();
      loadSaved(saved);
      if (saved.session !== null) await saveSnapshot(null);
      show("stopped");
    } catch (error) {
      show("blocked", "设置初始化失败。请检查设置格式、权限和路径。", { error });
    }
  })();

  function savePort(next) {
    if (phase !== "stopped" || exited) throw new Error("Service must be stopped");
    if (!validPortPreference(next)) throw new Error("Port preference must be automatic or an integer from 1 to 65535");
    show("saving");
    work = (async () => {
      try {
        const saved = { port: next === "auto" ? port : next, portPreference: next, session: null };
        await settings.write(saved);
        loadSaved(saved);
        show("stopped", "端口偏好已保存。可以启动服务。");
      } catch (error) {
        // A failed helper can have already committed its atomic rename.
        try {
          const saved = await settings.read();
          if (saved.session !== null) throw new Error("Unexpected session while stopped");
          loadSaved(saved);
          show("stopped", "端口保存失败。界面已恢复当前设置。", { error });
        } catch (readError) {
          show("blocked", explain("端口保存失败。", error) + " 设置回读失败，请检查后重新加载插件。", { error: readError });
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
    const requestedPort = portPreference === "auto" ? 0 : portPreference;
    current = attempt;
    show(mode === "read-write" ? "authorizing" : "starting");
    function requireCurrent() {
      if (current !== attempt || exited || localPath(eagle.library?.path) !== libraryPath) throw new Error("活动库或启动状态已变更。");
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
        if (!(await fs.lstat(libraryPath)).isDirectory()) throw new Error("Eagle 库路径必须是本地目录。");
        requireCurrent();
        const session = { id: randomUUID(), token: randomBytes(32).toString("base64url"), libraryPath, mode };
        attempt.listener = await serve(eagle, requestedPort, session, {
          active: () => current === attempt && phase === "running",
          invalidate: (error) => {
            if (current === attempt) void stop("会话已撤销。请检查监听状态和当前库。", error);
          },
          writeGate
        });
        requireCurrent();
        port = attempt.listener.port;
        attempt.publishing = true;
        await saveSnapshot(session);
        requireCurrent();
        show("running");
      } catch (error) {
        await failedStart(attempt, requestedPort, error);
      }
    })();
    return work;
  }

  async function failedStart(attempt, requestedPort, error) {
    attempt.listener?.abort();
    if (current !== attempt) return;
    current = undefined;
    const conflict = requestedPort !== 0 && error?.code === "EADDRINUSE";
    const notice = conflict ? `固定端口 ${requestedPort} 已被占用。请改用自动端口后再启动。` : "服务启动失败。";
    try {
      if (attempt.publishing) {
        show("stopping");
        await saveSnapshot(null);
      }
      show("stopped", notice, { error, conflict });
    } catch (clearError) {
      show("blocked", explain(notice, error) + " 会话快照清除失败，请检查设置权限。", { error: clearError });
    }
  }

  return { ready: work, state, start, stop, savePort };
}

module.exports = { createController };
