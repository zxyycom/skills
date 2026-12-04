"use strict";
const path = require("node:path");
const { createHash } = require("node:crypto");
const { inside } = require("./paths.cjs");
const { openPlain, openOriginal, recheckFile, exactChunks, safeSize } = require("./files.cjs");
const { diagnostic } = require("./diagnostic.cjs");

function outsideLibrary(source, library) {
  return source !== library && !inside(source, library) &&
    !path.dirname(source).split(path.sep).some((part) => part.toLowerCase().endsWith(".library"));
}

async function digest(opened, check) {
  const size = safeSize(opened);
  const hash = createHash("sha256");
  if (size > 0) {
    const stream = opened.file.createReadStream({ end: size - 1, autoClose: false });
    for await (const chunk of exactChunks(stream, size, check)) hash.update(chunk);
  }
  return hash.digest("hex");
}

async function matchesOldOriginal(item, { library, expectedSha256 }, source, check) {
  const original = await openOriginal(item, library, check);
  try {
    if (await digest(original, check) !== expectedSha256) return false;
    await recheckFile(source, check);
    await recheckFile(original, check);
    return true;
  } finally {
    await original.file.close();
  }
}

async function prepareReplacement(item, target, check, atStage, reject) {
  const { library, sourcePath, expectedSha256 } = target;
  const replace = item.replaceFile;
  if (typeof replace !== "function") reject(500, "SDK_UNAVAILABLE", "Eagle item does not expose replaceFile");
  if (!outsideLibrary(sourcePath, library)) reject(400, "SOURCE_INSIDE_LIBRARY", "Replacement source must be outside Eagle libraries");
  const source = await openPlain(sourcePath, check);
  let prepared = false;
  try {
    if (source.identity.size === 0n) reject(422, "EMPTY_SOURCE", `Replacement source is empty (${path.basename(sourcePath)})`);
    if (expectedSha256 !== undefined) {
      atStage("replace-precondition");
      if (!await matchesOldOriginal(item, target, source, check)) reject(409, "DIGEST_CONFLICT", "Old original SHA-256 does not match");
    }
    check();
    prepared = true;
    // Keep the verified source handle until the path-based SDK call settles.
    return { invoke: () => Reflect.apply(replace, item, [source.filePath]), file: source.file };
  } finally {
    if (!prepared) await source.file.close().catch(() => {});
  }
}

function recordSdkFailure(writeGate, detail) {
  const failure = { stage: "replace-sdk", ...detail };
  writeGate.lastFailure = { ...writeGate.inFlight, completedAt: Date.now(), diagnostic: failure };
  return failure;
}

async function releaseWrite(writeGate, file) {
  // Handle cleanup cannot change the outcome of the SDK call.
  await file?.close().catch(() => {});
  writeGate.inFlight = null;
  writeGate.busy = false;
}

async function settleReplacement(writeGate, file, result, token) {
  try {
    const value = await result;
    if (value !== undefined && value !== true) {
      recordSdkFailure(writeGate, { code: "UNEXPECTED_SDK_RESULT", message: "Eagle replaceFile returned an unsupported result" });
    }
  } catch (error) {
    recordSdkFailure(writeGate, diagnostic(error, token));
  } finally {
    await releaseWrite(writeGate, file);
  }
}

module.exports = { prepareReplacement, recordSdkFailure, releaseWrite, settleReplacement };
