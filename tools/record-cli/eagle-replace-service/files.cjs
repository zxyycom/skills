"use strict";
const fs = require("node:fs/promises");
const { constants } = require("node:fs");
const path = require("node:path");
const { localPath, plainPath, possiblySamePath } = require("./paths.cjs");

function identifiableFile(stat) {
  return stat.isFile() && stat.nlink === 1n && stat.ino !== 0n;
}

function sameFile(left, right) {
  return identifiableFile(left) && identifiableFile(right) && left.dev === right.dev && left.ino === right.ino;
}

async function openPlain(filePath, check, library) {
  await plainPath(...(library ? [filePath, library] : [filePath]));
  const before = await fs.lstat(filePath, { bigint: true });
  if (!identifiableFile(before)) throw new Error("Expected a regular file with a single link");
  check();
  const file = await fs.open(filePath, constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0) | (constants.O_NONBLOCK ?? 0));
  try {
    const identity = await file.stat({ bigint: true });
    if (!sameFile(before, identity)) throw new Error("File identity changed while opening");
    const opened = { file, filePath, identity };
    await recheckFile(opened, check);
    return opened;
  } catch (error) {
    await file.close().catch(() => {});
    throw error;
  }
}

async function recheckFile({ filePath, identity }, check) {
  await plainPath(filePath);
  const current = await fs.lstat(filePath, { bigint: true });
  if (!sameFile(identity, current) || identity.size !== current.size ||
    identity.mtimeNs !== current.mtimeNs || identity.ctimeNs !== current.ctimeNs) {
    throw new Error("File changed during validation");
  }
  check();
}

function isAuxiliaryPath(item, original) {
  const thumbnail = localPath(item.thumbnailPath);
  const metadata = localPath(item.metadataFilePath);
  // Eagle uses the original itself for previews of items without a separate thumbnail.
  return (thumbnail && possiblySamePath(original, thumbnail) && item.noThumbnail !== true) ||
    (metadata && possiblySamePath(original, metadata));
}

function openOriginal(item, library, check) {
  const original = localPath(item.filePath);
  // Allow only the captured spelling; openPlain verifies reparse points and real spelling.
  const boundary = library.endsWith(path.sep) ? library : `${library}${path.sep}`;
  if (!original || original === library || !original.startsWith(boundary)) throw new Error("Missing original path or original is outside the library");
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
