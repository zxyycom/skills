import path from "node:path";
import type { AstGrepMatch, TestCommand } from "./snapshot-types.ts";
import { commandKey } from "./snapshot-commands.ts";
import {
  astGrepPatternsJson,
  type SnapshotModuleScan
} from "./snapshot-ast-scan.ts";
import {
  posixRelative,
  probeAstGrep,
  snapshotFailure
} from "./snapshot-files.ts";

const unsupportedPatterns = [
  "t.test($$$)",
  "it($$$)",
  "suite($$$)",
  "test($$$, () => { $$$ test($$$) $$$ })",
  "test($$$, async () => { $$$ test($$$) $$$ })"
];
const staticPattern = "test($NAME, $$$)";
const parameterizedPattern =
  "for (const $VALUE of $VALUES) { $$$ test($NAME, $$$) $$$ }";

type DefinitionsByName = ReadonlyMap<string, readonly string[]>;
export type RegistrationDefinitionsByCommand = ReadonlyMap<
  string,
  DefinitionsByName
>;

export async function assertSupportedRegistrationShape(
  workspaceRoot: string,
  closures: ReadonlyMap<string, readonly string[]>,
  modules: SnapshotModuleScan
): Promise<ReadonlyMap<string, readonly AstGrepMatch[]>> {
  const { executable } = await probeAstGrep(workspaceRoot);
  const closure = [...new Set([...closures.values()].flat())].sort();
  const matches = await astGrepPatternsJson(
    executable,
    workspaceRoot,
    [...unsupportedPatterns, staticPattern, parameterizedPattern],
    closure,
    modules
  );
  for (const pattern of unsupportedPatterns) {
    const firstMatch = matches.get(pattern)?.[0];
    if (firstMatch !== undefined) {
      throw snapshotFailure(
        `unsupported registration shape ${pattern} in ${firstMatch.sourcePath}`
      );
    }
  }
  for (const filePath of closure) {
    const source = await modules.source(filePath);
    if (
      /from\s*["'](?:node|bun):test["']/u.test(source) &&
      /\b(?:test|describe)\s+as\s+/u.test(source)
    ) {
      throw snapshotFailure(
        `unsupported aliased test API import in ${posixRelative(workspaceRoot, filePath)}`
      );
    }
  }
  return matches;
}

export async function registrationClosures(
  workspaceRoot: string,
  commands: readonly TestCommand[],
  modules: SnapshotModuleScan
): Promise<ReadonlyMap<string, readonly string[]>> {
  const byCommand = new Map<string, readonly string[]>();
  for (const command of commands) {
    byCommand.set(
      commandKey(command),
      await modules.closure(
        command.files.map((file) => path.resolve(workspaceRoot, file))
      )
    );
  }
  return byCommand;
}

function testNameFromAstMatch(match: AstGrepMatch): string | null {
  const literal = match.variables.NAME;
  if (literal === undefined || !literal.startsWith('"')) return null;
  try {
    const name: unknown = JSON.parse(literal);
    return typeof name === "string" && name.length > 0 ? name : null;
  } catch {
    return null;
  }
}

function parameterizedTestNames(match: AstGrepMatch): readonly string[] {
  const variable = match.variables.VALUE;
  const values = match.variables.VALUES;
  const template = match.variables.NAME;
  if (
    typeof variable !== "string" ||
    typeof values !== "string" ||
    typeof template !== "string" ||
    !/^[$A-Z_a-z][$\w]*$/u.test(variable) ||
    template.length < 2 ||
    !template.startsWith("`") ||
    !template.endsWith("`")
  ) {
    return [];
  }
  let matrix: unknown;
  try {
    matrix = JSON.parse(values);
  } catch {
    return [];
  }
  if (
    !Array.isArray(matrix) ||
    !matrix.every(
      (value) =>
        typeof value === "string" ||
        typeof value === "number" ||
        typeof value === "boolean"
    )
  ) {
    return [];
  }
  const body = template.slice(1, -1);
  const marker = `\${${variable}}`;
  if (body.includes("\\") || body.split(marker).length !== 2) return [];
  return matrix.map((value) => body.replace(marker, String(value)));
}

export function registrationDefinitions(
  workspaceRoot: string,
  closures: ReadonlyMap<string, readonly string[]>,
  matches: ReadonlyMap<string, readonly AstGrepMatch[]>
): RegistrationDefinitionsByCommand {
  const declarationsByFile = new Map<string, Set<string>>();
  const addDefinitions = (
    sourcePath: string,
    names: readonly string[]
  ): void => {
    if (names.length === 0) return;
    const declarations =
      declarationsByFile.get(sourcePath) ?? new Set<string>();
    for (const name of names) declarations.add(name);
    declarationsByFile.set(sourcePath, declarations);
  };
  for (const match of matches.get(staticPattern) ?? []) {
    const name = testNameFromAstMatch(match);
    if (name !== null) addDefinitions(match.sourcePath, [name]);
  }
  for (const match of matches.get(parameterizedPattern) ?? []) {
    addDefinitions(match.sourcePath, parameterizedTestNames(match));
  }
  const scoped = new Map<string, DefinitionsByName>();
  for (const [key, closure] of closures) {
    const byName = new Map<string, string[]>();
    for (const file of closure) {
      const sourcePath = posixRelative(workspaceRoot, file);
      for (const name of declarationsByFile.get(sourcePath) ?? []) {
        const paths = byName.get(name) ?? [];
        paths.push(sourcePath);
        byName.set(name, paths);
      }
    }
    scoped.set(key, byName);
  }
  return scoped;
}
