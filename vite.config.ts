import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

// Blockly's own interface pictures (cursors, arrows, trash can), served from
// node_modules instead of a CDN, which the app's security policy blocks.
const BLOCKLY_MEDIA = join(__dirname, "node_modules/blockly/media");

function blocklyMedia(): Plugin {
  return {
    name: "blockly-media",
    configureServer(server) {
      server.middlewares.use("/blockly-media/", (req, res, next) => {
        const file = (req.url ?? "").split("?")[0].replace(/^\/+/, "");
        if (!/^[\w.-]+$/.test(file)) return next();
        const types: Record<string, string> = { svg: "image/svg+xml", png: "image/png", gif: "image/gif", mp3: "audio/mpeg", cur: "image/x-icon" };
        try {
          const body = readFileSync(join(BLOCKLY_MEDIA, file));
          res.setHeader("Content-Type", types[file.split(".").pop() ?? ""] ?? "application/octet-stream");
          res.end(body);
        } catch {
          next();
        }
      });
    },
    generateBundle() {
      for (const file of readdirSync(BLOCKLY_MEDIA)) {
        this.emitFile({ type: "asset", fileName: `blockly-media/${file}`, source: readFileSync(join(BLOCKLY_MEDIA, file)) });
      }
    },
  };
}

// Fixed port: tauri.conf.json points devUrl here.
export default defineConfig({
  plugins: [react(), blocklyMedia()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  test: { environment: "node" },
});
