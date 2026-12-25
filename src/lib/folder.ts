import { open } from "@tauri-apps/plugin-dialog";
import { api } from "./api";

/** The folder the person chooses in a window of their system, which starts at the one of the projects. */
export async function chooseFolder(): Promise<string | null> {
  const start = await api.projectsFolder().catch(() => undefined);
  return open({ multiple: false, directory: true, defaultPath: start });
}
