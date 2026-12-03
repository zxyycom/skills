"use strict";
const fs = require("node:fs/promises");
const path = require("node:path");
const { execFile } = require("node:child_process");
const { promisify } = require("node:util");

const windows = process.platform === "win32";
const exec = promisify(execFile);
const powershell = path.join(process.env.SystemRoot ?? "C:\\Windows",
  "System32", "WindowsPowerShell", "v1.0", "powershell.exe");
const psArgs = (script) => ["-NoProfile", "-NonInteractive", "-File", path.join(__dirname, script)];
const samePath = (a, b) => windows ? a.toLowerCase() === b.toLowerCase() : a === b;

function localPath(value) {
  if (typeof value !== "string" || /[\p{Cc}\p{Cs}]/u.test(value)) return null;
  if (windows) {
    if (/^\\\\\?\\[a-z]:[\\/]/i.test(value)) value = value.slice(4);
    if (!/^[a-z]:[\\/]/i.test(value)) return null;
    // Avoid ADS, Win32 path aliases, and normalization across unverified path components.
    if (value.slice(3).split(/[\\/]/).some((part) => /[<>:"|?*]|[. ]$/.test(part))) return null;
  } else if (!path.isAbsolute(value) || value.split("/").includes("..")) return null;
  const resolved = path.resolve(value);
  return windows ? resolved[0].toUpperCase() + resolved.slice(1) : resolved;
}

function inside(file, root) {
  const relative = path.relative(root, file);
  return relative !== "" && relative !== ".." && !relative.startsWith(`..${path.sep}`) && !path.isAbsolute(relative);
}

async function plainPath(...paths) {
  if (windows) {
    // Node does not expose FILE_ATTRIBUTE_REPARSE_POINT for every Windows reparse tag.
    await exec(powershell, [...psArgs("windows-path.ps1"), ...paths], { windowsHide: true, timeout: 10000 });
  }
  return Promise.all(paths.map(async (name) => {
    const real = await fs.realpath(name);
    if (!samePath(name, real)) throw new Error("Path resolves through an alias");
    return real;
  }));
}

module.exports = { localPath, inside, samePath, plainPath, powershell, psArgs };
