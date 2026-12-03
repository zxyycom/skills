"use strict";
const http = require("node:http");
const fs = require("node:fs/promises");
const { createReadStream } = require("node:fs");
const path = require("node:path");
const { createHash, timingSafeEqual } = require("node:crypto");
const { execFile } = require("node:child_process");
const { promisify } = require("node:util");
const exec = promisify(execFile);

const LIMIT = 8192;
const validToken = (token) =>
  typeof token === "string" && /^[A-Za-z0-9_-]{32,}$/.test(token);
const same = (a, b) =>
  process.platform === "win32" ? a.toLowerCase() === b.toLowerCase() : a === b;
function localPath(p) {
  if (typeof p !== "string" || p.includes("\0")) return null;
  if (process.platform === "win32") {
    if (/^\\\\\?\\[a-z]:[\\/]/i.test(p)) p = p.slice(4);
    if (!/^[a-z]:[\\/]/i.test(p)) return null;
  }
  return path.isAbsolute(p) ? path.resolve(p) : null;
}
const inside = (p, root) => {
  const r = path.relative(root, p);
  return (
    r === "" ||
    (!r.startsWith(".." + path.sep) && r !== ".." && !path.isAbsolute(r))
  );
};
class Reject extends Error {
  constructor(status) {
    super();
    this.status = status;
  }
}
function requireThat(ok, status = 400) {
  if (!ok) throw new Reject(status);
}
async function real(p, directory) {
  p = localPath(p);
  requireThat(p);
  if (process.platform === "win32") {
    // DriveInfo rejects mapped network drives, which a drive-letter syntax check cannot.
    const script = `([System.IO.DriveInfo]::new('${p.slice(0, 2)}\\')).DriveType.ToString()`;
    const result = await exec(
      "powershell.exe",
      ["-NoProfile", "-NonInteractive", "-Command", script],
      { timeout: 5000, windowsHide: true }
    );
    requireThat(["Fixed", "Removable"].includes(result.stdout.trim()));
  }
  const resolved = localPath(await fs.realpath(p));
  requireThat(resolved && same(p, resolved));
  const info = await fs.lstat(resolved);
  requireThat(directory ? info.isDirectory() : info.isFile());
  return resolved;
}
async function sha(file) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream(file)) hash.update(chunk);
  return hash.digest("hex");
}
function reply(res, code, value) {
  const bytes = Buffer.from(JSON.stringify(value));
  res.writeHead(code, {
    "Content-Type": "application/json",
    "Content-Length": bytes.length,
    "Cache-Control": "no-store",
    Connection: "close"
  });
  res.end(bytes);
}
async function body(req) {
  const len = req.headers["content-length"];
  requireThat(
    typeof len === "string" && /^\d+$/.test(len) && Number(len) <= LIMIT,
    413
  );
  let size = 0;
  const parts = [];
  for await (const chunk of req) {
    size += chunk.length;
    requireThat(size <= LIMIT, 413);
    parts.push(chunk);
  }
  requireThat(size === Number(len));
  try {
    return JSON.parse(
      new TextDecoder("utf-8", { fatal: true }).decode(Buffer.concat(parts))
    );
  } catch {
    throw new Reject(400);
  }
}
async function run(eagle, data, enabled) {
  requireThat(data && typeof data === "object" && !Array.isArray(data));
  const keys = Object.keys(data);
  requireThat(
    keys.every((k) =>
      ["library", "itemId", "filePath", "expectedSha256"].includes(k)
    ) &&
      keys.includes("library") &&
      keys.includes("itemId") &&
      keys.includes("filePath")
  );
  requireThat(
    typeof data.itemId === "string" &&
      /^[A-Za-z0-9_-]{1,128}$/.test(data.itemId)
  );
  requireThat(
    data.expectedSha256 === undefined ||
      (typeof data.expectedSha256 === "string" &&
        /^[a-f0-9]{64}$/.test(data.expectedSha256))
  );
  const library = await real(data.library, true);
  const source = await real(data.filePath, false);
  requireThat(
    !inside(source, library) &&
      !source.split(path.sep).some((p) => p.toLowerCase().endsWith(".library"))
  );
  requireThat(same(localPath(eagle.library.path) || "", library), 409);
  const item = await eagle.item.getById(data.itemId);
  requireThat(
    item &&
      item.id === data.itemId &&
      item.isDeleted === false &&
      typeof item.replaceFile === "function",
    404
  );
  if (data.expectedSha256 !== undefined) {
    const original = await real(item.filePath, false);
    requireThat(inside(original, library));
    requireThat((await sha(original)) === data.expectedSha256, 409);
  }
  // Recheck source and active library immediately before crossing the SDK boundary.
  requireThat(same(await real(data.filePath, false), source));
  requireThat(same(localPath(eagle.library.path) || "", library), 409);
  requireThat(enabled(), 409);
  try {
    return (await item.replaceFile(source)) === true
      ? "replaced"
      : "unconfirmed";
  } catch {
    return "unconfirmed";
  }
}
function start(eagle, token = process.env.EAGLE_REPLACE_TOKEN, port = 41597) {
  if (!validToken(token)) throw new Error("EAGLE_REPLACE_TOKEN invalid");
  const secret = Buffer.from(token);
  let busy = false;
  let closing = false;
  const server = http.createServer(async (req, res) => {
    try {
      requireThat(!closing, 409);
      requireThat(req.method === "POST" && req.url === "/replace-file", 404);
      requireThat(req.headers.origin === undefined, 403);
      const auth = req.headers.authorization;
      const supplied =
        typeof auth === "string" && auth.startsWith("Bearer ")
          ? Buffer.from(auth.slice(7))
          : Buffer.alloc(0);
      requireThat(
        supplied.length === secret.length && timingSafeEqual(supplied, secret),
        401
      );
      requireThat(
        req.headers["content-type"]?.toLowerCase() === "application/json",
        415
      );
      requireThat(!busy, 409);
      busy = true;
      try {
        const status = await run(eagle, await body(req), () => !closing);
        reply(res, status === "replaced" ? 200 : 202, { status });
      } finally {
        busy = false;
      }
    } catch (error) {
      if (!res.headersSent)
        reply(res, error instanceof Reject ? error.status : 400, {
          status: "rejected"
        });
    }
  });
  const close = server.close.bind(server);
  server.close = (...args) => {
    closing = true;
    return close(...args);
  };
  server.requestTimeout = 10000;
  return new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", () => {
      server.removeListener("error", reject);
      resolve(server);
    });
  });
}
module.exports = { start };
