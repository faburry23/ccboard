// `make test`: runs the Rust, board and SDK suites and prints one line per test binary or
// file as it finishes, then the tests that were ignored or failed, by name. The full
// output goes to target/test.log; a failure's own output is printed here as well.
// Without this, 40 binaries' worth of per-test lines hid the few that matter.
import { spawn } from "node:child_process";
import { mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const LOG = resolve(ROOT, "target/test.log");
const tty = process.stdout.isTTY;
const paint = (code, text) => (tty ? `\x1b[${code}m${text}\x1b[0m` : text);
const red = (t) => paint(31, t);
const green = (t) => paint(32, t);
const yellow = (t) => paint(33, t);
const dim = (t) => paint(2, t);
/** A path as the rows print it: from the repository, with `/` on every system. */
const rel = (p) => relative(ROOT, p).replaceAll("\\", "/");

// Windows: pnpm is `pnpm.cmd`, which only a shell finds, and Node runs no `.cmd` without
// one; through the shell, one command line, an argument with a space in quotes
const WIN = process.platform === "win32";
const quoted = (a) => (/[\s"]/.test(a) ? `"${a}"` : a);
function start(cmd, args) {
  const options = { cwd: ROOT, env: { ...process.env } };
  return WIN
    ? spawn([cmd, ...args].map(quoted).join(" "), { ...options, shell: true })
    : spawn(cmd, args, options);
}

const SUITES = [
  {
    name: "Rust",
    cmd: "cargo",
    args: ["test", "--workspace", "--no-fail-fast"],
    parse: cargo,
  },
  vitestSuite("Board", "app"),
  vitestSuite("SDK", "sdk/pane-sdk"),
];

// vitest prints per-file lines only to a terminal, so its results are read from the JSON
// reporter's file instead; the default reporter still writes the log.
function vitestSuite(name, dir) {
  const json = resolve(ROOT, `target/vitest-${dir.replaceAll("/", "-")}.json`);
  const args = [
    "-C",
    dir,
    "exec",
    "vitest",
    "run",
    "--reporter=default",
    "--reporter=json",
  ];
  return {
    name,
    cmd: "pnpm",
    args: [...args, `--outputFile.json=${json}`],
    json,
    parse: () => () => {},
  };
}

let log = "";
const ignored = [];
const failed = [];
const totals = { passed: 0, failed: 0, ignored: 0 };
let broken = false;

function row(group, unit, passed, nFailed, nIgnored, time) {
  const counts = [
    green(`${passed} ok`),
    nFailed ? red(`${nFailed} failed`) : "",
    nIgnored ? yellow(`${nIgnored} ignored`) : "",
  ].filter(Boolean);
  console.log(
    `  ${group.padEnd(14)} ${unit.padEnd(46)} ${counts.join(", ")} ${dim(time)}`,
  );
}

// cargo: "Running tests/cli.rs (target/debug/build/ccboard/<hash>/out/cli-…)", the
// "test name ... ok|ignored|FAILED" lines, then "test result: …". Doc-test blocks with
// no tests are skipped.
function cargo() {
  let unit = null;
  let group = null;
  return (line) => {
    // Windows prints `\` in the paths
    let m = /^\s+Running (?:unittests )?(\S+) \(.*?build[\\/]([^\\/]+)[\\/]/.exec(
      line,
    );
    if (m) return void ((unit = m[1]), (group = m[2]));
    m = /^\s+Doc-tests (\S+)/.exec(line);
    if (m)
      return void ((unit = "doc-tests"), (group = m[1].replaceAll("_", "-")));
    m = /^test (\S+) \.\.\. (ignored|FAILED)/.exec(line);
    if (m) {
      const where = `${group} ${unit}: ${m[1]}`;
      (m[2] === "ignored" ? ignored : failed).push(where);
      return;
    }
    m =
      /^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored.*finished in (\S+)/.exec(
        line,
      );
    if (m && unit) {
      const [p, f, i] = [m[1], m[2], m[3]].map(Number);
      totals.passed += p;
      totals.failed += f;
      totals.ignored += i;
      if (p + f + i > 0) row(group, unit, p, f, i, m[4]);
      unit = null;
    }
  };
}

function vitestReport(suite) {
  let report;
  try {
    report = JSON.parse(readFileSync(suite.json, "utf8"));
  } catch {
    return; // it never ran (a build or config error): the log tail says why
  }
  for (const file of report.testResults) {
    const tests = file.assertionResults;
    const count = (status) => tests.filter((t) => t.status === status).length;
    const [p, f] = [count("passed"), count("failed")];
    const i = tests.length - p - f;
    totals.passed += p;
    totals.failed += f;
    totals.ignored += i;
    const ms = file.endTime - file.startTime;
    row(
      suite.name,
      rel(file.name),
      p,
      f,
      i,
      `${(ms / 1000).toFixed(2)}s`,
    );
    for (const t of tests) {
      const where = `${suite.name} ${rel(file.name)}: ${t.fullName}`;
      if (t.status === "failed") failed.push(where);
      else if (t.status !== "passed") ignored.push(where);
    }
  }
}

function run(suite) {
  return new Promise((done) => {
    console.log(dim(`${suite.cmd} ${suite.args.slice(0, 4).join(" ")}`));
    if (suite.json) rmSync(suite.json, { force: true });
    const child = start(suite.cmd, suite.args);
    const onLine = suite.parse(suite);
    let out = "";
    let rest = "";
    const feed = (chunk) => {
      const text = chunk.toString();
      out += text;
      rest += text;
      const lines = rest.split("\n");
      rest = lines.pop();
      lines.forEach(onLine);
    };
    child.stdout.on("data", feed);
    child.stderr.on("data", feed);
    child.on("close", (code) => {
      if (rest) onLine(rest);
      if (suite.json) vitestReport(suite);
      log += `$ ${suite.cmd} ${suite.args.join(" ")}\n${out}\n`;
      if (code !== 0) {
        broken = true;
        // a build error, or a failure: show the suite's own report of it
        const failures = out.match(/\nfailures:\n[\s\S]*?\nfailures:\n/g) ?? [];
        const vitestFailed =
          out.match(/⎯+ Failed Tests[\s\S]*?(?=\n\s*Test Files)/g) ?? [];
        const shown = [...failures, ...vitestFailed].join("\n");
        console.log(shown || out.split("\n").slice(-40).join("\n"));
      }
      done();
    });
  });
}

for (const suite of SUITES) await run(suite);
mkdirSync(dirname(LOG), { recursive: true });
writeFileSync(LOG, log);

console.log("");
if (ignored.length) {
  console.log(
    yellow(
      `Ignored (${ignored.length}), opt-in; most run with \`make bench\`:`,
    ),
  );
  for (const t of ignored) console.log(`  ${t}`);
}
if (failed.length) {
  console.log(red(`Failed (${failed.length}):`));
  for (const t of failed) console.log(`  ${t}`);
}
const summary = `${totals.passed} passed, ${totals.failed} failed, ${totals.ignored} ignored`;
console.log(broken || totals.failed ? red(summary) : green(summary));
console.log(dim(`full output: ${rel(LOG)}`));
process.exit(broken || totals.failed ? 1 : 0);
