"use strict";
const path = require("node:path");
const { createHash } = require("node:crypto");
const { inside } = require("./paths.cjs");
const { openPlain, openOriginal, recheckFile, exactChunks, safeSize } = require("./files.cjs");

function outsideLibrary(source, library) {
  return source !== library && !inside(source, library) &&
    !path.dirname(source).split(path.sep).some((part) => part.toLowerCase().endsWith(".library"));
}

async function digest(opened, check) {
  const size = safeSize(opened);
  const hash = createHash("sha256");
  const stream = opened.file.createReadStream({ end: Math.max(0, size - 1), autoClose: false });
  for await (const chunk of exactChunks(stream, size, check)) hash.update(chunk);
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

async function prepareReplacement(item, target, check) {
  const { library, sourcePath, expectedSha256 } = target;
  const replace = item.replaceFile;
  if (typeof replace !== "function" || !outsideLibrary(sourcePath, library)) return null;
  const source = await openPlain(sourcePath, check);
  let prepared = false;
  try {
    if (!outsideLibrary(source.realFile, library)) return null;
    if (expectedSha256 !== undefined && !await matchesOldOriginal(item, target, source, check)) return null;
    prepared = true;
    // Keep the verified source handle until the path-based SDK call settles.
    return { invoke: () => Reflect.apply(replace, item, [source.realFile]), file: source.file };
  } finally {
    if (!prepared) await source.file.close();
  }
}

module.exports = { prepareReplacement };
