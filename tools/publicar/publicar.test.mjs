import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { notice } from "./aviso.mjs";
import { published } from "./publicada.mjs";
import { version } from "./version.mjs";

const root = join(import.meta.dirname, "../..");

describe("publicar Forge", () => {
  it("la versión es la misma en todas partes", () => {
    expect(version()).toBe(JSON.parse(readFileSync(join(root, "package.json"), "utf8")).version);
  });

  it("la copia publicada sabe dónde mirar y la del repositorio no", () => {
    const own = JSON.parse(readFileSync(join(root, "src-tauri/tauri.conf.json"), "utf8")).plugins.updater;
    expect(own).toEqual({ pubkey: "", endpoints: [] });
    const { updater } = published("quien/cosa", " clave\n").plugins;
    expect(updater.pubkey).toBe("clave");
    expect(updater.endpoints).toEqual(["https://github.com/quien/cosa/releases/latest/download/latest.json"]);
    expect(() => published("quien/cosa", "")).toThrow();
    expect(published("quien/cosa", "clave").bundle.createUpdaterArtifacts).toBe(true);
    expect(published("quien/cosa", "clave", false).bundle.createUpdaterArtifacts).toBe(false);
  });

  it("el aviso lleva a su instalador y su firma", () => {
    const said = notice({ repo: "quien/cosa", version: "1.2.3", notes: "Algo", signature: "firma\n", file: "x.exe", date: "2026-01-01T00:00:00Z" });
    expect(said.platforms["windows-x86_64"]).toEqual({
      signature: "firma",
      url: "https://github.com/quien/cosa/releases/download/v1.2.3/x.exe",
    });
  });

  it("no se publica nada sin pulsarlo", () => {
    const flow = readFileSync(join(root, ".github/workflows/publicar.yml"), "utf8");
    const when = flow.slice(flow.indexOf("\non:"), flow.indexOf("\npermissions:"));
    expect(when).toContain("workflow_dispatch");
    expect(when).not.toMatch(/push|release:|schedule|pull_request/);
    expect(flow).toContain("--draft");
  });
});
