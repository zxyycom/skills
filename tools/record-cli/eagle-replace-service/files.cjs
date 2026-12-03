"use strict";
const fs = require("node:fs/promises");
const { constants } = require("node:fs");
const path = require("node:path");
const { inside, localPath, plainPath, samePath } = require("./paths.cjs");

function identifiableFile(stat) {
  return stat.isFile() && stat.nlink === 1n && stat.ino !== 0n;
}

function sameFile(left, right) {
  return identifiableFile(left) && identifiableFile(right) && left.dev === right.dev && left.ino === right.ino;
}

async function openPlain(filePath, check, library) {
  const [realFile, realLibrary] = await plainPath(...(library ? [filePath, library] : [filePath]));
  if (realLibrary && !realFile.startsWith(realLibrary.endsWith(path.sep) ? realLibrary : `${realLibrary}${path.sep}`)) {
    throw new Error("Original escapes the resolved library");
  }
  const before = await fs.lstat(filePath, { bigint: true });
  if (!identifiableFile(before)) throw new Error("Expected a regular file with a single link");
  check();
  const file = await fs.open(filePath, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0) | (constants.O_NONBLOCK ?? 0));
  try {
    const identity = await file.stat({ bigint: true });
    if (!sameFile(before, identity)) throw new Error("File identity changed while opening");
    const opened = { file, filePath, realFile, identity };
    await recheckFile(opened, check);
    return opened;
  } catch (error) {
    await file.close();
    throw error;
  }
}

async function recheckFile({ filePath, realFile, identity }, check) {
  const [resolved] = await plainPath(filePath);
  const current = await fs.lstat(filePath, { bigint: true });
  if (resolved !== realFile || !sameFile(identity, current) || identity.size !== current.size ||
    identity.mtimeNs !== current.mtimeNs || identity.ctimeNs !== current.ctimeNs) {
    throw new Error("File changed during validation");
  }
  check();
}

function isAuxiliaryPath(item, original) {
  const thumbnail = localPath(item.thumbnailPath);
  const metadata = localPath(item.metadataFilePath);
  // Eagle uses the original itself for previews of items without a separate thumbnail.
  return (thumbnail && samePath(original, thumbnail) && item.noThumbnail !== true) ||
    (metadata && samePath(original, metadata));
}

function openOriginal(item, library, check) {
  const original = localPath(item.filePath);
  if (!original || !inside(original, library)) throw new Error("Original is outside the library");
  if (isAuxiliaryPath(item, original)) throw new Error("Expected an original");
  return openPlain(original, check, library);
}

async function* exactChunks(chunks, size, check) {
  let read = 0;
  for await (const chunk of chunks) {
    check();
    read += chunk.length;
    yield chunk;
  }
  check();
  if (read !== size) throw new Error("Original shortened during transfer");
}

function safeSize({ identity }) {
  if (identity.size > BigInt(Number.MAX_SAFE_INTEGER)) throw new Error("Original size is not representable");
  return Number(identity.size);
}

module.exports = { openPlain, openOriginal, recheckFile, exactChunks, safeSize };
