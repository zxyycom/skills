"use strict";

const fs = require("node:fs/promises");
const path = require("node:path");
const { createHash } = require("node:crypto");
const { TextDecoder } = require("node:util");

const indexLimit = 128 * 1024 * 1024;
const messageLimit = 8192;
const requestName = /^(rr-set-[A-Za-z0-9_-]{6,64})\.request$/;
const indexPrefix =
  /^\{"format":"resource-records-fixed-index-v1","sha256":"([a-f0-9]{64})","payload":/;
const digest = (bytes) => createHash("sha256").update(bytes).digest("hex");
const hash = (value) =>
  typeof value === "string" && /^[a-f0-9]{64}$/.test(value);
const id = (value) =>
  typeof value === "string" && /^[A-Za-z0-9_-]{1,128}$/.test(value);
const text = (bytes) =>
  new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes);

class ProtocolError extends Error {}

function need(condition, code) {
  if (!condition) throw new ProtocolError(code);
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
    value = value.slice(4);
    if (/^unc\\/i.test(value)) value = "\\\\" + value.slice(4);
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
  const entry = await fs.lstat(real, { bigint: true });
  need(entry.isFile() && entry.nlink === 1n, "path");
  const handle = await fs.open(real, "r");
  try {
    const stat = await handle.stat({ bigint: true });
    need(
      stat.ino === entry.ino &&
        stat.dev === entry.dev &&
        stat.size <= BigInt(limit),
      "path"
    );
    return await readExact(handle, Number(stat.size));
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

function readRequest(bytes, binding) {
  const req = JSON.parse(text(bytes));
  need(
    exactKeys(req, ["library", "libraryId", "itemId", "prior", "next"]) &&
      same(req.library, binding.library) &&
      req.libraryId === binding.libraryId &&
      req.itemId === binding.itemId &&
      hash(req.prior) &&
      hash(req.next),
    "binding"
  );
  return req;
}

// The CLI validates resource semantics. Here only the offered bytes and the
// destination/parent binding matter; never walk the resource or relation arrays.
function candidateSeed(bytes, req, binding) {
  need(digest(bytes) === req.next, "candidate");
  const envelope = text(bytes);
  const prefix = indexPrefix.exec(envelope);
  need(prefix && envelope.endsWith("}"), "candidate");
  const raw = envelope.slice(prefix[0].length, -1);
  need(digest(raw) === prefix[1], "candidate");
  const payload = JSON.parse(raw);
  need(
    payload.itemId === binding.itemId &&
      payload.parent === req.prior &&
      payload.manifest?.libraryId === binding.libraryId,
    "candidate"
  );
  return payload.seedTag ?? null;
}

function currentSeed(bytes, prior) {
  need(digest(bytes) === prior, "target");
  return JSON.parse(text(bytes)).payload.seedTag ?? null;
}

module.exports = {
  ProtocolError,
  digest,
  directory,
  indexLimit,
  inside,
  requestName,
  loadBinding,
  messageLimit,
  need,
  normal,
  readBounded,
  candidateSeed,
  currentSeed,
  readRequest,
  same
};
