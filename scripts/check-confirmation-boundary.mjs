import fs from "node:fs";
import path from "node:path";
import ts from "typescript";

const root = path.resolve("src");
const allowed = new Set([
  path.resolve("src/features/exhibitions/pages/AddExhibitionPage.tsx"),
  path.resolve("src/features/extraction/components/ExhibitionReviewStep.tsx"),
]);
const violations = [];

function sourceFiles(directory) {
  return fs.readdirSync(directory, { withFileTypes: true }).flatMap((entry) => {
    const target = path.join(directory, entry.name);
    if (entry.isDirectory()) return sourceFiles(target);
    return /\.tsx?$/.test(entry.name) ? [target] : [];
  });
}

function isExhibitionApi(specifier) {
  return /(?:^|\/)exhibitions\/api\/exhibitions$/.test(specifier);
}

for (const file of sourceFiles(root)) {
  const text = fs.readFileSync(file, "utf8");
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
  const relative = path.relative(process.cwd(), file);

  function fail(node, reason) {
    const position = source.getLineAndCharacterOfPosition(
      node.getStart(source),
    );
    violations.push(`${relative}:${position.line + 1} ${reason}`);
  }

  function visit(node) {
    if (
      ts.isImportDeclaration(node) &&
      ts.isStringLiteral(node.moduleSpecifier) &&
      isExhibitionApi(node.moduleSpecifier.text)
    ) {
      const clause = node.importClause;
      const named = clause?.namedBindings;
      if (!named || !ts.isNamedImports(named)) {
        fail(node, "禁止默认或命名空间方式导入正式创建命令");
      } else {
        for (const element of named.elements) {
          const importedName = element.propertyName?.text ?? element.name.text;
          if (importedName === "createConfirmedExhibition") {
            if (!allowed.has(path.resolve(file))) {
              fail(element, "正式创建命令只能由两个确认界面导入");
            }
            if (element.propertyName) {
              fail(element, "禁止给正式创建命令设置别名");
            }
          }
        }
      }
    }
    if (
      ts.isExportDeclaration(node) &&
      node.moduleSpecifier &&
      ts.isStringLiteral(node.moduleSpecifier) &&
      isExhibitionApi(node.moduleSpecifier.text)
    ) {
      fail(node, "禁止重新导出正式创建命令模块");
    }
    if (
      ts.isCallExpression(node) &&
      ((node.expression.kind === ts.SyntaxKind.ImportKeyword &&
        node.arguments.some(
          (argument) =>
            ts.isStringLiteral(argument) && isExhibitionApi(argument.text),
        )) ||
        (ts.isIdentifier(node.expression) &&
          node.expression.text === "require" &&
          node.arguments.some(
            (argument) =>
              ts.isStringLiteral(argument) && isExhibitionApi(argument.text),
          )))
    ) {
      fail(node, "禁止动态加载正式创建命令模块");
    }
    ts.forEachChild(node, visit);
  }
  visit(source);
}

if (violations.length) {
  console.error(violations.join("\n"));
  process.exit(1);
}

console.log("Confirmation boundary is intact.");
