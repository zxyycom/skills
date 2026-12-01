"use strict";

const { createHash } = require("node:crypto");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");

async function scratch(t) {
  const root = await fs.mkdtemp(
    path.join(await fs.realpath(os.tmpdir()), "rr-plugin-")
  );
  t.after(async () => await fs.rm(root, { recursive: true, force: true }));
  const library = path.join(root, "test.library");
  await fs.mkdir(library);
  return { root, library };
}

const seed = "rr-fixed-trial-seed-resource-records-eagle-fixture";
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");

function envelope(itemId, parent) {
  const manifest = {
    schemaVersion: 1,
    libraryId: "fixed-index-trial",
    resources: [],
    relations: []
  };
  const payload = { itemId, parent, seedTag: seed, manifest };
  return JSON.stringify({
    format: "resource-records-fixed-index-v1",
    sha256: sha(JSON.stringify(payload)),
    payload
  });
}

module.exports = { scratch, seed, sha, envelope };
