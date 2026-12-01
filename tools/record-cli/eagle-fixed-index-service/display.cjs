"use strict";

const fs = require("node:fs/promises");
const path = require("node:path");
const { createHash } = require("node:crypto");
const { isDeepStrictEqual: equal } = require("node:util");
const w = require("./protocol.cjs");

const tag = "resource-next-object-v1";
const prefix = "rr-registration-";
const noteFields = new Set([
  "format",
  "libraryId",
  "key",
  "ref",
  "sha256",
  "filename",
  "versions",
  "requestHash"
]);
const noteLimit = 256 * 1024;
// Two JSON-escaped notes, titles and identity; the notes have individual limits.
const planLimit = 4 * 1024 * 1024;
const canonical = (ref) =>
  typeof ref === "string" ? ref.replace("#", "/").replace(/\/main$/, "") : null;

function note(state, binding, id) {
  w.need(
    w.exactKeys(state, ["title", "annotation"]) &&
      typeof state.title === "string" &&
      state.title.length > 0 &&
      typeof state.annotation === "string" &&
      Buffer.byteLength(state.annotation) <= noteLimit,
    "candidate"
  );
  const n = JSON.parse(state.annotation);
  checkNoteIdentity(n, binding, id);
  w.need(
    Object.keys(n).every((key) => noteFields.has(key)) &&
      (!("requestHash" in n) || w.hash(n.requestHash)),
    "candidate"
  );
  return n;
}

function checkNoteIdentity(n, binding, id) {
  w.need(
    n?.format === tag &&
      n.libraryId === binding.libraryId &&
      n.key === id.key &&
      canonical(n.ref) === canonical(id.originRef) &&
      n.sha256 === id.sha256 &&
      (!Object.hasOwn(n, "filename") || n.filename === id.filename),
    "candidate"
  );
}

function checkedPlan(plan, manifest, binding) {
  w.need(
    w.exactKeys(plan, [
      "identity",
      "libraryId",
      "registrationTagged",
      "expected",
      "target"
    ]) &&
      typeof plan.registrationTagged === "boolean" &&
      plan.libraryId === binding.libraryId &&
      manifest.schemaVersion === 2,
    "binding"
  );
  const id = plan.identity;
  checkedIdentity(id, binding);
  w.need(
    Object.hasOwn(manifest.cardPlans ?? {}, id.itemId) &&
      equal(manifest.cardPlans[id.itemId], plan),
    "candidate"
  );
  checkIndexedObject(manifest, id);
  return checkDisplayChange(plan, binding, id);
}

function checkedIdentity(id, binding) {
  w.need(
    w.exactKeys(id, ["itemId", "originRef", "key", "sha256", "filename"]) &&
      w.id(id.itemId) &&
      id.itemId !== binding.itemId &&
      w.hash(id.sha256) &&
      typeof id.originRef === "string" &&
      typeof id.key === "string" &&
      id.key.trim() &&
      (id.filename === null || typeof id.filename === "string"),
    "binding"
  );
}

function checkDisplayChange(plan, binding, id) {
  const before = note(plan.expected, binding, id);
  const after = note(plan.target, binding, id);
  w.need(
    plan.target.title.trim() &&
      plan.target.title.length <= 255 &&
      !/\p{Cc}/u.test(plan.target.title) &&
      Array.isArray(after.versions) &&
      after.versions.length > 0 &&
      (!("versions" in before) || Array.isArray(before.versions)),
    "candidate"
  );
  delete before.versions;
  delete after.versions;
  w.need(equal(before, after), "candidate");
  // Only a genuinely absent legacy field can defer to the verified original.
  return Object.hasOwn(before, "filename") ? null : id.filename;
}

function checkOwnedBinding(f, id) {
  w.need(
    !("target" in f) &&
      (!("itemId" in f) || f.itemId === id.itemId) &&
      f.sha256 === id.sha256 &&
      f.registrationKey === id.key &&
      canonical(f.originRef ?? f.ref) === canonical(id.originRef) &&
      (f.filename ?? null) === id.filename,
    "target"
  );
}

function* indexedFiles(manifest) {
  for (const resource of manifest.resources) {
    for (const v of resource.versions ?? []) {
      yield v.file;
      yield* v.members ?? [];
    }
  }
}

function checkIndexedObject(manifest, id) {
  let bound = false;
  for (const file of indexedFiles(manifest)) {
    if (file?.objectId !== id.itemId) continue;
    checkOwnedBinding(file, id);
    bound = true;
  }
  w.need(bound, "target");
}

function checkedItem(eagle, binding, plan, item) {
  const id = plan.identity;
  w.need(
    w.same(eagle.library.path, binding.library) &&
      item?.id === id.itemId &&
      item.isDeleted === false &&
      Array.isArray(item.tags) &&
      item.tags.includes(tag) &&
      typeof item.save === "function" &&
      typeof item.name === "string" &&
      typeof item.annotation === "string",
    "target"
  );
  checkRegistrationTags(item.tags, id, plan.registrationTagged);
  w.need(w.inside(item.filePath, binding.library), "target");
}

function checkRegistrationTags(tags, id, tagged) {
  const keys = tags.filter((t) => t.toLowerCase().startsWith(prefix));
  w.need(
    tagged
      ? keys.length === 1 && keys[0] === prefix + w.digest(id.key)
      : !keys.length && id.filename === null,
    "target"
  );
  w.need(
    !tags.some((t) =>
      /^(?:resource-next-record-v1$|resource-records-(?:current|revision)-v1$|rr-pending-|rr-fixed-trial-seed-)/i.test(
        t
      )
    ),
    "target"
  );
}

async function verifyOriginal(file, id, requiredBasename) {
  const original = await fs.realpath(file);
  w.need(w.same(file, original), "path");
  w.need(
    requiredBasename === null || path.basename(original) === requiredBasename,
    "target"
  );
  const entry = await fs.lstat(file);
  w.need(entry.isFile(), "path");
  const handle = await fs.open(file, "r");
  try {
    const stat = await handle.stat();
    w.need(stat.ino === entry.ino && stat.dev === entry.dev, "path");
    const hash = createHash("sha256");
    for await (const bytes of handle.createReadStream({ autoClose: false }))
      hash.update(bytes);
    w.need(hash.digest("hex") === id.sha256, "target");
  } finally {
    await handle.close();
  }
}

function matches(item, state) {
  return item.name === state.title && item.annotation === state.annotation;
}

async function syncDisplay(eagle, binding, job, enabled, verifiedIndex) {
  const bytes = await w.readBounded(
    path.join(job.dir, "managed-display.json"),
    planLimit
  );
  w.need(w.digest(bytes) === job.req.next, "candidate");
  const plan = JSON.parse(w.text(bytes));
  const index = await verifiedIndex(eagle, binding, job.req);
  const requiredBasename = checkedPlan(plan, index.manifest, binding);
  const id = plan.identity;
  const observed = await eagle.item.getById(id.itemId);
  checkedItem(eagle, binding, plan, observed);
  const file = observed.filePath;
  await verifyOriginal(file, id, requiredBasename);
  // Recheck publication and fetch a fresh Item after asynchronous file reads.
  await verifiedIndex(eagle, binding, job.req);
  w.need(await enabled(), "unavailable");
  // SDK Items can be snapshots. No asynchronous check after this getById:
  // compare and invoke save in this continuation (not an atomic SDK CAS).
  const item = await eagle.item.getById(id.itemId);
  checkedItem(eagle, binding, plan, item);
  w.need(w.same(item.filePath, file), "target");
  w.need(
    requiredBasename === null ||
      path.basename(item.filePath) === requiredBasename,
    "target"
  );
  w.checkDeadline(job.req);
  if (matches(item, plan.target))
    return { outcome: "sdk-settled", code: "sdk" };
  w.need(matches(item, plan.expected), "target");
  binding.requireEnabledNow();
  // No await between the final CAS comparison and SDK invocation. No tag,
  // original, path, folder or arbitrary property is ever assigned.
  try {
    item.name = plan.target.title;
    item.annotation = plan.target.annotation;
    const saved = await item.save();
    return {
      outcome: saved === false ? "sdk-rejected" : "sdk-settled",
      code: "sdk"
    };
  } catch {
    return { outcome: "sdk-error", code: "sdk" };
  }
}

module.exports = { syncDisplay };
