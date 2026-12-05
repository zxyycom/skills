import fs from "node:fs/promises";
import path from "node:path";
import type { AstGrepMatch } from "./snapshot-types.ts";
import {
  commandDiagnostic,
  isWithin,
  posixRelative,
  runSnapshotCommand,
  snapshotFailure
} from "./snapshot-files.ts";

const astGrepFileArgumentByteBudget = 20_000;
const astGrepLanguages = ["ts", "js", "tsx"] as const;
const suppressionMarker = "ast-grep-ignore";
type AstGrepLanguage = (typeof astGrepLanguages)[number];
type AstGrepProcess = Readonly<{
  executable: string;
  workspaceRoot: string;
  runCommand: typeof runSnapshotCommand;
}>;
type AstGrepQuery =
  | Readonly<{ kind: "scan"; inlineRules: string }>
  | Readonly<{ kind: "pattern"; language: AstGrepLanguage; pattern: string }>
  | Readonly<{ kind: "comments"; language: AstGrepLanguage }>;
type AstGrepRow = Readonly<{
  sourcePath: string;
  fields: Readonly<Record<string, unknown>>;
}>;

function importSpecifiers(source: string): readonly string[] {
  const specifiers: string[] = [];
  const expression =
    /(?:import\s+(?:[^"']+?\s+from\s+)?|import\s*\()\s*["']([^"']+)["']/gu;
  for (const match of source.matchAll(expression)) {
    const specifier = match[1];
    if (specifier !== undefined) specifiers.push(specifier);
  }
  return specifiers;
}

function resolveRelativeImport(
  sourcePath: string,
  specifier: string
): readonly string[] {
  if (!specifier.startsWith(".")) return [];
  const base = path.resolve(path.dirname(sourcePath), specifier);
  if (path.extname(base) !== "") return [base];
  return [
    base,
    `${base}.ts`,
    `${base}.tsx`,
    `${base}.js`,
    `${base}.mjs`,
    path.join(base, "index.ts"),
    path.join(base, "index.js")
  ];
}

async function existingRegularFile(filePath: string): Promise<boolean> {
  try {
    const stat = await fs.lstat(filePath);
    return stat.isFile();
  } catch (error) {
    if (
      error instanceof Error &&
      "code" in error &&
      (error.code === "ENOENT" || error.code === "ENOTDIR")
    ) {
      return false;
    }
    throw snapshotFailure(
      `could not inspect test import ${filePath}: ${error instanceof Error ? error.message : String(error)}`
    );
  }
}

type ModuleFacts = Readonly<{
  source: string;
  imports: readonly string[];
}>;

// 读取事实只属于本次快照；起止 source fingerprint 始终独立读取。
export class SnapshotModuleScan {
  private readonly workspaceRoot: string;
  private readonly regularFiles = new Map<string, boolean>();
  private readonly modules = new Map<string, ModuleFacts>();

  constructor(workspaceRoot: string) {
    this.workspaceRoot = workspaceRoot;
  }

  private async regularFile(filePath: string): Promise<boolean> {
    const known = this.regularFiles.get(filePath);
    if (known !== undefined) return known;
    const existing = await existingRegularFile(filePath);
    this.regularFiles.set(filePath, existing);
    return existing;
  }

  private async moduleFacts(filePath: string): Promise<ModuleFacts> {
    const known = this.modules.get(filePath);
    if (known !== undefined) return known;
    const source = await fs.readFile(filePath, "utf8");
    const imports: string[] = [];
    for (const specifier of importSpecifiers(source)) {
      for (const resolved of resolveRelativeImport(filePath, specifier)) {
        if (await this.regularFile(resolved)) {
          imports.push(resolved);
          break;
        }
      }
    }
    const facts = { source, imports };
    this.modules.set(filePath, facts);
    return facts;
  }

  async source(filePath: string): Promise<string> {
    return (await this.moduleFacts(filePath)).source;
  }

  async closure(entryFiles: readonly string[]): Promise<readonly string[]> {
    const pending = [...entryFiles];
    const seen = new Set<string>();
    while (pending.length > 0) {
      const candidate = pending.pop();
      if (candidate === undefined || seen.has(candidate)) continue;
      if (!isWithin(this.workspaceRoot, candidate)) {
        throw snapshotFailure(
          `test import escapes the workspace: ${candidate}`
        );
      }
      if (!(await this.regularFile(candidate))) {
        throw snapshotFailure(
          `test import is not a regular file: ${posixRelative(this.workspaceRoot, candidate)}`
        );
      }
      seen.add(candidate);
      pending.push(...(await this.moduleFacts(candidate)).imports);
    }
    return [...seen].sort();
  }
}

function astGrepFileBatches(
  sourcePaths: readonly string[]
): readonly (readonly string[])[] {
  const orderedPaths = [...new Set(sourcePaths)].sort();
  const batches: string[][] = [];
  let batch: string[] = [];
  let argumentBytes = 0;
  for (const relativePath of orderedPaths) {
    const nextBytes = Buffer.byteLength(relativePath) + 1;
    if (
      batch.length > 0 &&
      argumentBytes + nextBytes > astGrepFileArgumentByteBudget
    ) {
      batches.push(batch);
      batch = [];
      argumentBytes = 0;
    }
    batch.push(relativePath);
    argumentBytes += nextBytes;
  }
  if (batch.length > 0) batches.push(batch);
  return batches;
}

function* astGrepRows(
  value: unknown,
  workspaceRoot: string,
  expectedSourcePaths: ReadonlySet<string>
): Generator<AstGrepRow> {
  if (!Array.isArray(value)) {
    throw snapshotFailure("ast-grep result is not an array");
  }
  const rows: readonly unknown[] = value;
  for (const candidate of rows) {
    if (!isRecord(candidate)) {
      throw snapshotFailure("ast-grep result contains a non-object match");
    }
    const file = candidate.file;
    if (typeof file !== "string" || file.length === 0 || file.includes("\0")) {
      throw snapshotFailure("ast-grep match does not identify a source file");
    }
    const resolvedFile = path.resolve(workspaceRoot, file);
    const sourcePath = posixRelative(workspaceRoot, resolvedFile);
    if (!expectedSourcePaths.has(sourcePath)) {
      throw snapshotFailure(
        `ast-grep returned an unexpected source file: ${file}`
      );
    }
    yield { sourcePath, fields: candidate };
  }
}

function registrationMatch({ sourcePath, fields }: AstGrepRow): AstGrepMatch {
  return {
    sourcePath,
    variables: parseAstGrepVariables(fields.metaVariables, sourcePath)
  };
}

function parseAstGrepVariables(
  metaVariables: unknown,
  sourcePath: string
): Record<string, string> {
  if (metaVariables === undefined) return {};
  if (!isRecord(metaVariables)) {
    throw snapshotFailure(
      `ast-grep match has invalid meta variables: ${sourcePath}`
    );
  }
  const single = metaVariables.single;
  if (single === undefined) return {};
  if (!isRecord(single)) {
    throw snapshotFailure(
      `ast-grep match has invalid single variables: ${sourcePath}`
    );
  }
  return Object.fromEntries(
    Object.entries(single).map(([name, rawVariable]) => {
      if (!isRecord(rawVariable) || typeof rawVariable.text !== "string") {
        throw snapshotFailure(
          `ast-grep match has an invalid ${name} variable: ${sourcePath}`
        );
      }
      return [name, rawVariable.text];
    })
  );
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function parseAstGrepOutput(output: string, fileCount: number): unknown {
  try {
    return JSON.parse(output);
  } catch (error) {
    throw snapshotFailure(
      `ast-grep returned invalid JSON for a ${fileCount}-file batch: ${error instanceof Error ? error.message : String(error)}`
    );
  }
}

function buildAstGrepRules(patterns: readonly string[]) {
  const byPattern = new Map<string, AstGrepMatch[]>();
  const byRule = new Map<string, AstGrepMatch[]>();
  const rules: string[] = [];
  for (const [index, pattern] of patterns.entries()) {
    const matches: AstGrepMatch[] = [];
    byPattern.set(pattern, matches);
    for (const language of astGrepLanguages) {
      const id = `registration-${language}-${index}`;
      byRule.set(id, matches);
      rules.push(
        [
          `id: ${id}`,
          `language: ${language}`,
          "severity: info",
          "rule:",
          `  pattern: ${JSON.stringify(pattern)}`
        ].join("\n")
      );
    }
  }
  return { byPattern, byRule, inlineRules: rules.join("\n---\n") };
}

export async function astGrepPatternsJson(
  executable: string,
  workspaceRoot: string,
  patterns: readonly string[],
  filePaths: readonly string[],
  modules: SnapshotModuleScan,
  runCommand = runSnapshotCommand
): Promise<ReadonlyMap<string, readonly AstGrepMatch[]>> {
  const scanner = { executable, workspaceRoot, runCommand };
  const { scanPaths, runPaths } = await partitionSuppressedFiles(
    scanner,
    filePaths,
    modules
  );
  const { byPattern, byRule, inlineRules } = buildAstGrepRules(patterns);
  for await (const row of queryAstGrep(
    scanner,
    { kind: "scan", inlineRules },
    scanPaths
  )) {
    const { ruleId } = row.fields;
    const target = typeof ruleId === "string" ? byRule.get(ruleId) : undefined;
    if (target === undefined) {
      throw snapshotFailure(
        `ast-grep scan match has an unexpected rule ID: ${row.sourcePath}`
      );
    }
    target.push(registrationMatch(row));
  }
  for (const [language, sourcePaths] of runPaths) {
    for (const [pattern, matches] of byPattern) {
      for await (const row of queryAstGrep(
        scanner,
        { kind: "pattern", language, pattern },
        sourcePaths
      )) {
        matches.push(registrationMatch(row));
      }
    }
  }
  return byPattern;
}

function languageOf(sourcePath: string): AstGrepLanguage {
  if (sourcePath.endsWith(".tsx")) return "tsx";
  return /\.(?:[cm]?js|jsx)$/u.test(sourcePath) ? "js" : "ts";
}

async function partitionSuppressedFiles(
  scanner: AstGrepProcess,
  filePaths: readonly string[],
  modules: SnapshotModuleScan
): Promise<
  Readonly<{
    scanPaths: readonly string[];
    runPaths: ReadonlyMap<AstGrepLanguage, readonly string[]>;
  }>
> {
  const scanPaths: string[] = [];
  const marked: Record<AstGrepLanguage, string[]> = { ts: [], js: [], tsx: [] };
  for (const filePath of filePaths) {
    const sourcePath = posixRelative(scanner.workspaceRoot, filePath);
    if ((await modules.source(filePath)).includes(suppressionMarker)) {
      marked[languageOf(sourcePath)].push(sourcePath);
    } else {
      scanPaths.push(sourcePath);
    }
  }
  const runPaths = new Map<AstGrepLanguage, readonly string[]>();
  for (const language of astGrepLanguages) {
    // scan honors suppression comments. Registration discovery must also see those calls.
    const suppressed = await suppressedSourcePaths(
      scanner,
      language,
      marked[language]
    );
    if (suppressed.size > 0) runPaths.set(language, [...suppressed]);
    scanPaths.push(
      ...marked[language].filter((sourcePath) => !suppressed.has(sourcePath))
    );
  }
  return { scanPaths, runPaths };
}

async function suppressedSourcePaths(
  scanner: AstGrepProcess,
  language: AstGrepLanguage,
  sourcePaths: readonly string[]
): Promise<ReadonlySet<string>> {
  const suppressed = new Set<string>();
  for await (const { sourcePath, fields } of queryAstGrep(
    scanner,
    { kind: "comments", language },
    sourcePaths
  )) {
    if (typeof fields.text !== "string") {
      throw snapshotFailure(`ast-grep comment has invalid text: ${sourcePath}`);
    }
    if (fields.text.includes(suppressionMarker)) suppressed.add(sourcePath);
  }
  return suppressed;
}

async function* queryAstGrep(
  { executable, workspaceRoot, runCommand }: AstGrepProcess,
  query: AstGrepQuery,
  sourcePaths: readonly string[]
): AsyncGenerator<AstGrepRow> {
  let args: readonly string[];
  switch (query.kind) {
    case "scan":
      args = ["scan", "--inline-rules", query.inlineRules];
      break;
    case "pattern":
      args = ["run", "--pattern", query.pattern, "--lang", query.language];
      break;
    case "comments":
      args = ["run", "--kind", "comment", "--lang", query.language];
      break;
  }
  for (const batch of astGrepFileBatches(sourcePaths)) {
    const result = await runCommand(
      executable,
      [...args, "--json=compact", "--", ...batch],
      workspaceRoot
    );
    // An info-level scan exits 0 even with matches. Only `run` signals no match with 1.
    if (
      result.exitCode !== 0 &&
      (query.kind === "scan" || result.exitCode !== 1)
    ) {
      const operation = query.kind === "scan" ? "scan" : `${query.kind} query`;
      throw snapshotFailure(
        `ast-grep ${operation} failed for a ${batch.length}-file batch: ${commandDiagnostic(result)}`
      );
    }
    yield* astGrepRows(
      parseAstGrepOutput(result.stdout, batch.length),
      workspaceRoot,
      new Set(batch)
    );
  }
}
