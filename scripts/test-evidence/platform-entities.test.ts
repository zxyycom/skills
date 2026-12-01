import assert from "node:assert/strict";
import test from "node:test";

test("platform-specific reference classification remains strict", async () => {
  const { classifyPlatformReferences } = await import("./platform-entities.ts");
  const entries = [
    { id: "unix-node", platform: "unix" as const, locator: "unix" },
    { id: "windows-node", platform: "windows" as const, locator: "windows" }
  ];
  assert.deepEqual(
    classifyPlatformReferences(entries, "win32", new Set(["windows-node"]), [
      "unix-node"
    ]),
    {
      unavailable: ["unix-node"],
      invalid: [],
      stale: [],
      unexpected: []
    }
  );
  assert.deepEqual(
    classifyPlatformReferences(entries, "linux", new Set(["unix-node"]), [
      "windows-node",
      "unknown"
    ]),
    {
      unavailable: ["windows-node"],
      invalid: ["unknown"],
      stale: [],
      unexpected: []
    }
  );
  assert.deepEqual(
    classifyPlatformReferences(entries, "win32", new Set(["unix-node"]), [
      "windows-node"
    ]),
    {
      unavailable: [],
      invalid: ["windows-node"],
      stale: [entries[1]],
      unexpected: [entries[0]]
    }
  );
  assert.deepEqual(
    classifyPlatformReferences(entries, "other", new Set(), ["unix-node"]),
    {
      unavailable: [],
      invalid: ["unix-node"],
      stale: [],
      unexpected: []
    }
  );
});
