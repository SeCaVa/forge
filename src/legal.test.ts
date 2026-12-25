import { execSync } from "node:child_process";
import { describe, expect, it } from "vitest";

// Forge must never ship anything from Nintendo: no ROMs, saves, patches made
// from them, or graphics. Only our own icons are allowed as images.
const files = execSync("git ls-files", { cwd: __dirname + "/.." }).toString().trim().split("\n");

describe("aviso legal", () => {
  it("no hay ROMs, partidas ni parches en el repositorio", () => {
    const banned = /\.(gba|gbc|gb|nds|sav|srm|sa1|ss\d|bps|ups|ips|xdelta|4bpp|8bpp|gbapal|lz|smol)$/i;
    expect(files.filter((f) => banned.test(f))).toEqual([]);
  });

  it("las únicas imágenes son los iconos propios de Forge", () => {
    const images = files.filter((f) => /\.(png|bmp|gif|jpe?g|pal)$/i.test(f));
    expect(images.filter((f) => !f.startsWith("src-tauri/icons/"))).toEqual([]);
  });
});
