const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");
const { resolveApiPath } = require("../api/index");

test("Vercel rewrite forwards API paths with a named catch-all parameter", () => {
  const config = JSON.parse(fs.readFileSync(path.join(__dirname, "..", "vercel.json"), "utf8"));
  assert.ok(config.rewrites.some(({ source, destination }) =>
    source === "/api/:endpoint*" && destination === "/api/index?route=:endpoint*"));
});

test("resolves direct and Vercel-rewritten API paths consistently", () => {
  assert.equal(resolveApiPath(new URL("https://example.test/api/projects")), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/api/projects/")), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/api/index?route=projects")), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/api/index?route=projects/")), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/?path=projects")), "/api/projects");
  assert.equal(resolveApiPath(new URL("https://example.test/"), "projects"), "/api/projects");
});
