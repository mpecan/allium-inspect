#!/usr/bin/env node
// Generate a large spec set by replicating a directory of specs COPIES times.
//
// Written for the outline/detail split, to measure what a large spec set
// costs the browser. The 200-file set #47 was measured on was never committed,
// so this one is not that set: it is the fixture specs repeated, which keeps
// their real mix of prose, rules, surfaces, imports and non-ASCII text, but
// is less varied than a real set of that size. Because the copies are
// duplicates, gzip ratios measured on the output are flattering.
//
// Copy k renames every `X.allium` to `X_k.allium` and rewrites
// `use "./X.allium"` to `use "./X_k.allium"`, so each copy is a closed set of
// modules that `allium check` accepts.
//
//   node scripts/large-spec-set.mjs SRC OUT COPIES
//   just large-set 10 target/large-490
//
// Not in `check`: it produces input for a measurement, it asserts nothing.

import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [src, out, copiesArg] = process.argv.slice(2);
const copies = Number.parseInt(copiesArg ?? "", 10);
if (!src || !out || !Number.isInteger(copies) || copies < 1) {
  console.error("usage: large-spec-set.mjs SRC OUT COPIES");
  process.exit(2);
}

mkdirSync(out, { recursive: true });
// Code-unit order, the same as Python's sorted() on ASCII file names.
const files = readdirSync(src)
  .filter((f) => f.endsWith(".allium"))
  .sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
const use = /(use\s+"\.\/)([A-Za-z0-9_\-]+)(\.allium")/g;

for (let k = 0; k < copies; k++) {
  for (const f of files) {
    const text = readFileSync(join(src, f), "utf8").replace(
      use,
      (_, head, stem, tail) => `${head}${stem}_${k}${tail}`,
    );
    const stem = f.slice(0, -".allium".length);
    writeFileSync(join(out, `${stem}_${k}.allium`), text, "utf8");
  }
}
console.log(`${files.length * copies} files in ${out}`);
