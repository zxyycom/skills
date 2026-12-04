"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const os = require("node:os");
const path = require("node:path");
const { execFile } = require("node:child_process");
const { promisify } = require("node:util");
const { windowsSettings } = require("../../eagle-replace-service/settings.cjs");

test(
  "Windows settings stop accepting a snapshot after its ACL is opened to Everyone",
  {
    timeout: 90000,
    skip: process.platform !== "win32"
  },
  async (t) => {
    const root = await fs.mkdtemp(
      path.join(await fs.realpath(os.tmpdir()), "rr-plugin-acl-")
    );
    t.after(() => fs.rm(root, { recursive: true, force: true }));

    const settings = windowsSettings(root);
    const initial = { port: 33109, session: null };
    await settings.write(initial);
    assert.deepEqual(await settings.read(), initial);
    const settingsPath = path.join(
      root,
      "resource-records",
      "eagle-replace-http",
      "settings.json"
    );
    const icacls = path.join(
      process.env.SystemRoot ?? "C:\\Windows",
      "System32",
      "icacls.exe"
    );
    await promisify(execFile)(icacls, [settingsPath, "/grant", "*S-1-1-0:R"], {
      windowsHide: true
    });
    await assert.rejects(settings.read(), /Windows settings access failed/);
  }
);
