"use strict";

const fs = require("node:fs/promises");
const path = require("node:path");
const { watch } = require("node:fs");
const wire = require("./protocol.cjs");

async function replace(eagle, binding, name, enabled) {
  const request = path.join(binding.mailbox, name);
  const stem = wire.requestName.exec(name)[1];
  const dir = await wire.directory(path.join(binding.mailbox, stem));
  const header = await wire.readBounded(request, wire.messageLimit);
  // Only one delivery may act, even if the watcher repeats a notification.
  await fs.writeFile(path.join(dir, "claimed"), "", { flag: "wx", mode: 0o600 });
  const req = wire.readRequest(header, binding);
  const bytes = await wire.readBounded(path.join(dir, "fixed-index.json"), wire.indexLimit);
  const seed = wire.candidateSeed(bytes, req, binding);

  // replaceFile needs a file, independent of the lifetime of the submitting CLI.
  const scratch = await fs.mkdtemp(path.join(binding.mailbox, ".sdk-"));
  const file = path.join(scratch, "fixed-index.json");
  try {
    await fs.writeFile(file, bytes, { flag: "wx", mode: 0o600 });
    const active = () => wire.need(wire.same(eagle.library.path, binding.library), "binding");
    active();
    const item = await eagle.item.getById(binding.itemId);
    wire.need(item?.id === binding.itemId && item.isDeleted === false &&
      item.ext === "json" && typeof item.replaceFile === "function", "target");
    wire.need(wire.inside(item.filePath, binding.library) &&
      path.extname(item.filePath).toLowerCase() === ".json", "target");
    const old = await wire.readBounded(item.filePath, wire.indexLimit);
    wire.need(wire.currentSeed(old, req.prior) === seed &&
      (seed === null || item.tags?.includes(seed)), "target");
    wire.need(await enabled(), "unavailable");
    // A normal exit withdraws the request. Never replay files at startup.
    // Age comes from local filesystem metadata, not a deadline sent by the CLI.
    const stamp = await fs.stat(request);
    wire.need(Date.now() - stamp.mtimeMs < 30_000, "expired");
    active();
    await item.replaceFile(file);
  } finally {
    await fs.unlink(file).catch(() => {});
    await fs.rmdir(scratch).catch(() => {});
  }
}

async function start(eagle, configFile, onWatchFailure) {
  const binding = await wire.loadBinding(configFile);
  let running = true;
  let tail = Promise.resolve();
  const enabled = async () => {
    const bytes = await wire.readBounded(configFile, wire.messageLimit).catch(() => null);
    return running && bytes !== null && wire.digest(bytes) === binding.configHash;
  };
  const watcher = watch(binding.mailbox, (event, name) => {
    if (!running || event !== "rename" || !name || !wire.requestName.test(name)) return;
    tail = tail.then(() => running && replace(eagle, binding, name, enabled)).catch(() => {});
  });
  const stop = () => {
    if (!running) return;
    running = false;
    watcher.close();
  };
  watcher.on("error", () => {
    if (!running) return;
    stop();
    onWatchFailure?.();
  });
  return stop;
}

module.exports = { start, replace };
