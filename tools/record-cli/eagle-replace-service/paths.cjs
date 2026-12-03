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
// Conservative equality for denying an auxiliary path, not proof of identity.
const possiblySamePath = (a, b) => windows ? a.toLowerCase() === b.toLowerCase() : a === b;
const driveCase = (name) => windows ? name[0].toUpperCase() + name.slice(1) : name;
const reservedDevice = /^(?:con|prn|aux|nul|conin\$|conout\$|com[1-9¹²³]|lpt[1-9¹²³])$/i;

function windowsName(name) {
  return !/[<>:"/\\|?*\p{Cc}\p{Cs}]|[. ]$/u.test(name) &&
    !reservedDevice.test(name.split(".", 1)[0].trimEnd());
}

function localPath(value) {
  if (typeof value !== "string" || /[\p{Cc}\p{Cs}]/u.test(value)) return null;
  if (windows) {
    if (/^\\\\\?\\[a-z]:[\\/]/i.test(value)) value = value.slice(4);
    if (!/^[a-z]:[\\/]/i.test(value)) return null;
    // Avoid ADS, Win32 path aliases, and normalization across unverified path components.
    if (value.slice(3).split(/[\\/]/).some((part) => !windowsName(part))) return null;
  } else if (!path.isAbsolute(value) || value.split("/").includes("..")) return null;
  return driveCase(path.resolve(value));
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
  await Promise.all(paths.map(async (name) => {
    const real = await fs.realpath(name);
    if (name !== driveCase(real)) throw new Error("Path resolves through an alias");
  }));
}

module.exports = { localPath, inside, possiblySamePath, plainPath, windowsName, powershell, psArgs };
