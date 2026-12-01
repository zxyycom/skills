"use strict";

const fs = require("node:fs/promises");
const path = require("node:path");
const native = require("node:fs");
const wire = require("./protocol.cjs");
const { syncDisplay } = require("./display.cjs");

const preSdkCodes = new Set([
  "binding",
  "expired",
  "target",
  "candidate",
  "path",
  "unavailable"
]);

function activeLibrary(eagle, binding) {
  wire.need(wire.same(eagle.library.path, binding.library), "binding");
}

async function verifiedTarget(eagle, binding, req) {
  activeLibrary(eagle, binding);
  const item = await eagle.item.getById(binding.itemId);
  wire.need(
    item?.id === binding.itemId &&
      item.isDeleted === false &&
      item.ext === "json",
    "target"
  );
  wire.need(typeof item.replaceFile === "function", "unavailable");
  const original = await fs.realpath(item.filePath);
  wire.need(
    wire.inside(original, binding.library) &&
      wire.same(item.filePath, original),
    "target"
  );
  wire.need(path.extname(original).toLowerCase() === ".json", "target");
  const current = await wire.readBounded(original, wire.indexLimit);
  const { seed, manifest } = wire.readEnvelope(current, req.prior, binding);
  wire.need(seed === null || item.tags?.includes(seed), "target");
  return { replace: item.replaceFile.bind(item), seed, manifest };
}

async function stageCandidate(dir, binding, req) {
  const bytes = await wire.readBounded(
    path.join(dir, "fixed-index.json"),
    wire.indexLimit
  );
  const { seed, manifest } = wire.readEnvelope(
    bytes,
    req.next,
    binding,
    req.prior
  );
  const scratch = await fs.mkdtemp(path.join(binding.mailbox, ".sdk-"));
  const file = path.join(scratch, "fixed-index.json");
  try {
    await fs.writeFile(file, bytes, { flag: "wx", mode: 0o600 });
    return { scratch, file, seed, schema: manifest.schemaVersion };
  } catch (error) {
    await cleanStage(scratch);
    throw error;
  }
}

async function cleanStage(dir) {
  await fs.unlink(path.join(dir, "fixed-index.json")).catch(() => {});
  await fs.rmdir(dir).catch(() => {});
}

async function invokeSdk(replace, file) {
  try {
    return (await replace(file)) === false ? "sdk-rejected" : "sdk-settled";
  } catch {
    return "sdk-error";
  }
}

async function runReplacement(eagle, binding, job, enabled) {
  const staged = await stageCandidate(job.dir, binding, job.req);
  try {
    const target = await verifiedTarget(eagle, binding, job.req);
    wire.need(staged.seed === target.seed, "candidate");
    wire.need(staged.schema >= target.manifest.schemaVersion, "candidate");
    wire.need(await enabled(), "unavailable");
    activeLibrary(eagle, binding);
    wire.checkDeadline(job.req);
    return {
      outcome: await invokeSdk(target.replace, staged.file),
      code: "sdk"
    };
  } finally {
    await cleanStage(staged.scratch);
  }
}

async function execute(eagle, binding, job, enabled) {
  try {
    wire.checkRequestBinding(job.req, binding);
    if (job.req.action === "replace")
      return await runReplacement(eagle, binding, job, enabled);
    if (job.req.action === "sync-display")
      return await syncDisplay(eagle, binding, job, enabled, verifiedTarget);
    const target = await verifiedTarget(eagle, binding, job.req);
    wire.need(
      job.req.action !== "probe" || target.manifest.schemaVersion === 1,
      "candidate"
    );
    activeLibrary(eagle, binding);
    wire.checkDeadline(job.req);
    wire.need(await enabled(), "unavailable");
    return { outcome: "ready", code: "ready" };
  } catch (error) {
    const code = preSdkCodes.has(error?.message)
      ? error.message
      : "unavailable";
    return { outcome: "refused", code };
  }
}

async function processJob(eagle, binding, name, enabled) {
  const dir = await wire.directory(path.join(binding.mailbox, name));
  const request = await wire.readBounded(
    path.join(dir, "request.json"),
    wire.messageLimit
  );
  // Acquired once before checking the job; a missing receipt is never a retry.
  await fs.writeFile(path.join(dir, "claimed"), "", {
    flag: "wx",
    mode: 0o600
  });
  const req = wire.readRequest(request, name);
  const result = await execute(eagle, binding, { dir, req }, enabled);
  const receipt = {
    format: wire.format,
    requestId: name,
    itemId: req.itemId,
    prior: req.prior,
    next: req.next,
    ...result
  };
  const pending = path.join(dir, "receipt.tmp");
  await fs.writeFile(pending, JSON.stringify(receipt), {
    flag: "wx",
    mode: 0o600
  });
  await fs.rename(pending, path.join(dir, "receipt.json"));
}

async function serviceJobs(eagle, binding, enabled) {
  const mailbox = await fs.opendir(await wire.directory(binding.mailbox));
  for await (const entry of mailbox) {
    if (
      entry.isDirectory() &&
      wire.jobPattern.test(entry.name) &&
      (await enabled())
    ) {
      await processJob(eagle, binding, entry.name, enabled).catch(() => {});
    }
  }
}

function currentConfigEntry(file) {
  wire.need(wire.same(native.realpathSync.native(file), file), "unavailable");
  const entry = native.lstatSync(file, { bigint: true });
  wire.need(entry.isFile() && entry.nlink === 1n, "unavailable");
  return entry;
}

function sameEntry(a, b) {
  return (
    a.dev === b.dev &&
    a.ino === b.ino &&
    a.size === b.size &&
    a.ctimeNs === b.ctimeNs
  );
}

// Only the small approval file is read synchronously, at the display write boundary.
function checkCurrentBinding(file, expectedHash) {
  const entry = currentConfigEntry(file);
  wire.need(entry.size <= wire.messageLimit, "unavailable");
  const fd = native.openSync(
    file,
    native.constants.O_RDONLY | native.constants.O_NONBLOCK
  );
  try {
    const opened = native.fstatSync(fd, { bigint: true });
    wire.need(sameEntry(entry, opened), "unavailable");
    const size = Number(entry.size);
    const bytes = Buffer.alloc(size + 1);
    wire.need(native.readSync(fd, bytes) === size, "unavailable");
    wire.need(
      wire.digest(bytes.subarray(0, size)) === expectedHash,
      "unavailable"
    );
    wire.need(sameEntry(opened, currentConfigEntry(file)), "unavailable");
  } finally {
    native.closeSync(fd);
  }
}

async function start(eagle, configFile, onWatchFailure) {
  let running = true;
  const binding = {
    ...(await wire.loadBinding(configFile)),
    requireEnabledNow() {
      wire.need(running, "unavailable");
      checkCurrentBinding(configFile, this.configHash);
    }
  };
  const enabled = async () => {
    const bytes = await wire
      .readBounded(configFile, wire.messageLimit)
      .catch(() => null);
    return (
      running && bytes !== null && wire.digest(bytes) === binding.configHash
    );
  };
  const wake = wakeHandler(
    () => serviceJobs(eagle, binding, enabled),
    () => running
  );
  const watcher = native.watch(binding.mailbox, (_event, name) => {
    if (name === null || name.startsWith("wake-")) void wake();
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
  void wake();
  return stop;
}

function wakeHandler(scan, running) {
  let scheduled = false;
  let busy = false;
  return async () => {
    scheduled = true;
    if (busy) return;
    busy = true;
    while (scheduled && running()) {
      scheduled = false;
      await scan().catch(() => {});
    }
    busy = false;
  };
}

module.exports = { start };
