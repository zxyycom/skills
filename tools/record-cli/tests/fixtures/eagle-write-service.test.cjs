"use strict";
const { test } = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {
  createController
} = require("../../eagle-replace-service/controller.cjs");
const { freePort } = require("./eagle-loopback-http.cjs");
const { scratch } = require("./eagle-plugin-fixture.cjs");

const CASE = { timeout: 90000 };

test(
  "a dialog opened before A to B to A cannot authorize a new write session",
  CASE,
  async (t) => {
    const { root, library } = await scratch(t);
    const other = path.join(root, "B.library");
    await fs.mkdir(other);
    const answer = Promise.withResolvers();
    const dialog = Promise.withResolvers();
    let libraryChanged;
    const eagle = {
      library: { path: library },
      dialog: {
        showMessageBox() {
          dialog.resolve();
          return answer.promise;
        }
      },
      onLibraryChanged(callback) {
        libraryChanged = callback;
      },
      onPluginBeforeExit() {}
    };
    const phases = [];
    const publishedModes = [];
    const port = await freePort();
    let snapshot = { port, session: null };
    const controller = createController(eagle, {
      settings: {
        async read() {
          return structuredClone(snapshot);
        },
        async write(next) {
          snapshot = structuredClone(next);
          if (next.session) publishedModes.push(next.session.mode);
        }
      },
      onChange({ phase }) {
        phases.push(phase);
      }
    });
    await controller.ready;
    assert.equal(controller.state().phase, "stopped");
    const authorizing = controller.start("read-write");
    try {
      await Promise.race([
        dialog.promise,
        authorizing.then(() =>
          assert.fail("Authorization did not await the dialog")
        )
      ]);
      for (const target of [other, library]) {
        eagle.library.path = target;
        libraryChanged();
      }
      answer.resolve({ response: 1 });
      await authorizing;
    } finally {
      answer.resolve({ response: 0 });
      await controller.stop();
    }
    // A later stop can clear the final snapshot; it cannot erase these observations.
    assert.ok(
      !phases.includes("starting") && !phases.includes("running"),
      phases.join(", ")
    );
    assert.deepEqual(publishedModes, []);
  }
);
