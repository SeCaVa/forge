// node aviso.mjs <folder of the installer> <folder to leave things in>
// The installer with a name without spaces, and `latest.json`: what the installed copies read to know there is a
// newer version, where it is and the signature that says it is Forge's.
import { copyFileSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { version } from "./version.mjs";

export function notice({ repo, version, notes, signature, file, date }) {
  return {
    version,
    notes,
    pub_date: date,
    platforms: {
      "windows-x86_64": { signature: signature.trim(), url: `https://github.com/${repo}/releases/download/v${version}/${file}` },
    },
  };
}

if (process.argv[1]?.endsWith("aviso.mjs")) {
  const [from, to] = process.argv.slice(2);
  const v = version();
  const installers = readdirSync(from).filter((f) => f.endsWith(".exe") && f.includes(`_${v}_`));
  if (installers.length !== 1) throw new Error(`Tiene que haber un instalador de la ${v} y hay: ${installers.join(", ") || "ninguno"}`);
  const file = `SeCaVa-Forge-${v}-instalador.exe`;
  mkdirSync(to, { recursive: true });
  copyFileSync(join(from, installers[0]), join(to, file));
  const signature = readFileSync(join(from, `${installers[0]}.sig`), "utf8");
  const said = notice({
    repo: process.env.GITHUB_REPOSITORY,
    version: v,
    notes: process.env.NOVEDADES ?? "",
    signature,
    file,
    date: new Date().toISOString(),
  });
  writeFileSync(join(to, "latest.json"), JSON.stringify(said, null, 2) + "\n");
}
