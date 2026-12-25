import { open, save } from "@tauri-apps/plugin-dialog";
import { inTauri } from "./api";

/** Where the person wants a file, in a window of their system. In a plain browser its path is typed. */
export async function chooseWhere(name: string, kind: string, ending: string): Promise<string | null> {
  if (!inTauri) return window.prompt(kind, `/tmp/${name}.${ending}`);
  // What a system does not take in the name of a file.
  const plain = name.replace(/[\\/:*?"<>|]/g, " ").trim() || ending;
  return save({ defaultPath: `${plain}.${ending}`, filters: [{ name: kind, extensions: [ending] }] });
}

/** The file the person chooses. */
export async function chooseFile(kind: string, ending: string): Promise<string | null> {
  if (!inTauri) return window.prompt(kind, "");
  return open({ multiple: false, directory: false, filters: [{ name: kind, extensions: [ending] }] });
}
