// The version of Forge, which three files say. If they do not say the same, nothing is published.
import { readFileSync } from "node:fs";

const read = (file) => readFileSync(new URL(`../../${file}`, import.meta.url), "utf8");

export function version() {
  const said = {
    "Cargo.toml": /^version = "([^"]+)"/m.exec(read("Cargo.toml"))?.[1],
    "package.json": JSON.parse(read("package.json")).version,
    "src-tauri/tauri.conf.json": JSON.parse(read("src-tauri/tauri.conf.json")).version,
  };
  const all = [...new Set(Object.values(said))];
  if (all.length !== 1 || !/^\d+\.\d+\.\d+$/.test(all[0] ?? "")) {
    throw new Error(`La versión no es la misma en todas partes: ${JSON.stringify(said)}`);
  }
  return all[0];
}

if (process.argv[1]?.endsWith("version.mjs")) console.log(version());
