// Checks that every relative link in the repository's Markdown files points to a file
// that exists and, when it has a #anchor, to a heading that exists. External links are
// not fetched: lint never touches the network.
import { existsSync, readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const SKIP_DIRS = new Set([".git", "node_modules", "target", "dist", "gen"]);

function markdownFiles(dir) {
  const found = [];
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) {
      if (!SKIP_DIRS.has(name)) found.push(...markdownFiles(path));
    } else if (name.endsWith(".md")) {
      found.push(path);
    }
  }
  return found;
}

// Text outside fenced code blocks and inline code, where links are real links.
function proseLines(text) {
  let fenced = false;
  return text.split("\n").map((line) => {
    if (line.trimStart().startsWith("```")) {
      fenced = !fenced;
      return "";
    }
    return fenced ? "" : line.replace(/`[^`]*`/g, "");
  });
}

// GitHub's heading anchors: lower case, punctuation dropped, spaces become hyphens.
function slug(heading) {
  return heading
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .replace(/\s/g, "-");
}

// Headings outside fenced code, inline code kept: "## Commands (`commands`)" is
// "commands-commands", as the help screen's slug makes it (review DOC-16: stripping the
// code made "commands-", and a link could pass here and miss in the board).
function anchorsOf(path) {
  const anchors = new Set();
  let fenced = false;
  for (const line of readFileSync(path, "utf8").split("\n")) {
    if (line.trimStart().startsWith("```")) fenced = !fenced;
    const match = fenced ? null : /^#{1,6}\s+(.*)$/.exec(line);
    if (match) anchors.add(slug(match[1]));
  }
  return anchors;
}

function brokenLinks(file) {
  const broken = [];
  proseLines(readFileSync(file, "utf8")).forEach((line, index) => {
    for (const match of line.matchAll(/\]\(([^)\s]+)\)/g)) {
      const target = match[1];
      if (/^[a-z]+:/i.test(target)) continue;
      const [pathPart, anchor] = target.split("#");
      const path = pathPart === "" ? file : resolve(dirname(file), pathPart);
      const where = `${relative(ROOT, file)}:${index + 1}`;
      if (!existsSync(path)) broken.push(`${where}: no such file: ${target}`);
      else if (anchor && path.endsWith(".md") && !anchorsOf(path).has(anchor))
        broken.push(`${where}: no such heading: ${target}`);
    }
  });
  return broken;
}

const broken = markdownFiles(ROOT).flatMap(brokenLinks);
for (const line of broken) console.error(line);
if (broken.length > 0) process.exit(1);
console.log("markdown links ok");
