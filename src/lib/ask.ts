import { ask } from "@tauri-apps/plugin-dialog";
import { inTauri } from "./api";

/** Ask before doing something; in a plain browser, just do it. */
export async function confirmAsk(text: string): Promise<boolean> {
  return inTauri ? ask(text, { kind: "warning" }) : true;
}
