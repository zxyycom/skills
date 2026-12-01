"use strict";

const fs = require("node:fs/promises");
const path = require("node:path");
const { createHash } = require("node:crypto");
const { TextDecoder } = require("node:util");

const format = "resource-records-eagle-service-v1";
const indexLimit = 128 * 1024 * 1024;
const messageLimit = 8192;
const jobPattern = /^rr-eagle-[A-Za-z0-9_-]{6,64}$/;
const indexPrefix =
  /^\{"format":"resource-records-fixed-index-v1","sha256":"([a-f0-9]{64})","payload":/;
const digest = (bytes) => createHash("sha256").update(bytes).digest("hex");
const hash = (value) =>
  typeof value === "string" && /^[a-f0-9]{64}$/.test(value);
const id = (value) =>
  typeof value === "string" && /^[A-Za-z0-9_-]{1,128}$/.test(value);
const text = (bytes) =>
  new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);

function need(condition, code) {
  if (!condition) throw new Error(code);
}

function exactKeys(value, keys) {
  return (
    record(value) &&
    Object.keys(value).length === keys.length &&
    keys.every((key) => owns(value, key))
  );
}

const record = (value) =>
  !!value && typeof value === "object" && !Array.isArray(value);
const owns = (value, key) => Object.prototype.hasOwnProperty.call(value, key);

function normal(value, paths = path) {
  if (
    typeof value !== "string" ||
    !paths.isAbsolute(value) ||
    value.includes("\0")
  )
    return null;
  if (paths !== path.win32) return paths.resolve(value);
  if (value.startsWith("\\\\?\\")) {
    value = value.slice(4).replace(/^unc\\/i, "\\\\");
  }
  if (!/^(?:[a-z]:[\\/]|\\\\[^\\]+\\[^\\]+)/i.test(value)) return null;
  return paths.resolve(value).toLowerCase();
}

function same(left, right) {
  const real = normal(left);
  return real !== null && real === normal(right);
}

function inside(file, root) {
  const target = normal(file);
  const base = normal(root);
  if (!target || !base) return false;
  const relative = path.relative(base, target);
  return (
    relative !== "" &&
    relative !== ".." &&
    !relative.startsWith(".." + path.sep) &&
    !path.isAbsolute(relative)
  );
}

async function directory(value) {
  need(normal(value), "path");
  const real = await fs.realpath(value);
  need(same(value, real) && (await fs.lstat(real)).isDirectory(), "path");
  return real;
}

async function readBounded(file, limit) {
  const real = await fs.realpath(file);
  need(same(file, real), "path");
  const entry = await fs.lstat(real);
  need(entry.isFile() && entry.nlink === 1, "path");
  const handle = await fs.open(real, "r");
  try {
    const stat = await handle.stat();
    need(
      stat.ino === entry.ino && stat.dev === entry.dev && stat.size <= limit,
      "path"
    );
    return await readExact(handle, stat.size);
  } finally {
    await handle.close();
  }
}

async function readExact(handle, size) {
  const buffer = Buffer.alloc(size + 1);
  let offset = 0;
  while (offset <= size) {
    const { bytesRead } = await handle.read(
      buffer,
      offset,
      buffer.length - offset,
      offset
    );
    if (bytesRead === 0) break;
    offset += bytesRead;
  }
  need(offset === size, "path");
  return buffer.subarray(0, size);
}

async function loadBinding(configFile) {
  const config = await readBounded(configFile, messageLimit);
  const value = JSON.parse(text(config));
  need(
    exactKeys(value, ["library", "libraryId", "itemId", "mailbox"]),
    "binding"
  );
  need(
    id(value.itemId) &&
      typeof value.libraryId === "string" &&
      value.libraryId.trim().length > 0,
    "binding"
  );
  const library = await directory(value.library);
  const mailbox = await directory(value.mailbox);
  checkMailbox(mailbox, library);
  return {
    library,
    libraryId: value.libraryId,
    itemId: value.itemId,
    mailbox,
    configHash: digest(config)
  };
}

function checkMailbox(mailbox, library) {
  const absolute = normal(mailbox);
  need(path !== path.win32 || /^[a-z]:\\/i.test(absolute), "path");
  need(
    !absolute
      .split(path.sep)
      .some((part) => part.toLowerCase().endsWith(".library")),
    "path"
  );
  need(
    !same(mailbox, library) &&
      !inside(mailbox, library) &&
      !inside(library, mailbox),
    "path"
  );
}

function readRequest(bytes, job) {
  const req = JSON.parse(text(bytes));
  const fields = [
    "format",
    "action",
    "requestId",
    "library",
    "libraryId",
    "itemId",
    "prior",
    "next",
    "expiresAt"
  ];
  need(
    exactKeys(req, fields) && req.format === format && req.requestId === job,
    "binding"
  );
  need(
    id(req.itemId) && hash(req.prior) && Number.isSafeInteger(req.expiresAt),
    "binding"
  );
  need(
    ["probe", "probe-v2"].includes(req.action)
      ? req.next === null
      : ["replace", "sync-display"].includes(req.action) && hash(req.next),
    "binding"
  );
  return req;
}

function checkDeadline(req) {
  const now = Date.now();
  need(now < req.expiresAt && req.expiresAt <= now + 30_000, "expired");
}

function checkRequestBinding(req, binding) {
  need(
    same(req.library, binding.library) &&
      req.libraryId === binding.libraryId &&
      req.itemId === binding.itemId,
    "binding"
  );
  checkDeadline(req);
}

function readEnvelope(bytes, expected, binding, parent) {
  need(digest(bytes) === expected, "candidate");
  const envelope = text(bytes);
  const prefix = indexPrefix.exec(envelope);
  need(prefix && envelope.endsWith("}"), "candidate");
  const raw = envelope.slice(prefix[0].length, -1);
  need(digest(raw) === prefix[1], "candidate");
  const payload = JSON.parse(raw);
  const fields = ["itemId", "parent", "seedTag", "manifest"];
  const validShape =
    parent === undefined
      ? currentShape(payload, fields)
      : exactKeys(payload, fields);
  need(validShape, "candidate");
  checkIdentity(payload, binding, parent);
  const seed = checkedSeed(payload.seedTag);
  const manifest = payload.manifest;
  checkManifest(manifest, binding);
  return { seed, manifest };
}

function checkManifest(manifest, binding) {
  need(
    [1, 2].includes(manifest?.schemaVersion) &&
      manifest.libraryId === binding.libraryId &&
      Array.isArray(manifest.resources) &&
      Array.isArray(manifest.relations),
    "candidate"
  );
  if (manifest.schemaVersion === 2) {
    need(
      Number.isInteger(manifest.idHighWater) &&
        manifest.idHighWater >= 0 &&
        ["currentByLineage", "receipts", "cardPlans"].every((k) =>
          record(manifest[k])
        ),
      "candidate"
    );
  }
}

function currentShape(payload, fields) {
  return (
    record(payload) &&
    owns(payload, "parent") &&
    owns(payload, "manifest") &&
    Object.keys(payload).every((key) => fields.includes(key))
  );
}

function checkIdentity(payload, binding, parent) {
  if (payload.parent === null) {
    // Only an existing seed may predate the fixed item binding.
    need(parent === undefined, "candidate");
    need((payload.itemId ?? binding.itemId) === binding.itemId, "candidate");
    return;
  }
  need(payload.itemId === binding.itemId && hash(payload.parent), "candidate");
  need(parent === undefined || payload.parent === parent, "candidate");
}

function checkedSeed(seed = null) {
  if (seed !== null) {
    need(id(seed) && seed.startsWith("rr-fixed-trial-seed-resource-records-eagle-"), "candidate");
  }
  return seed;
}

module.exports = {
  checkDeadline,
  checkRequestBinding,
  digest,
  directory,
  exactKeys,
  format,
  indexLimit,
  inside,
  id,
  hash,
  jobPattern,
  loadBinding,
  messageLimit,
  need,
  normal,
  readBounded,
  readEnvelope,
  readRequest,
  text,
  same
};
