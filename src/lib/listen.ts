// Hearing something: one thing at a time in the whole window, whoever asks for it.

export interface Heard {
  key: string;
  state: "loading" | "playing" | "failed";
  error?: unknown;
}

let now: Heard | null = null;
let context: AudioContext | null = null;
let source: AudioBufferSourceNode | null = null;
/** Each time something is asked for or stopped: what arrives late is no longer wanted. */
let turn = 0;
const watchers = new Set<() => void>();

function tell(next: Heard | null) {
  now = next;
  watchers.forEach((w) => w());
}

export const heardNow = (): Heard | null => now;

export function watchHeard(watcher: () => void): () => void {
  watchers.add(watcher);
  return () => watchers.delete(watcher);
}

/** `data:…;base64,…` → its bytes. The window of the program does not let anything be asked for by address. */
export function bytesOf(dataUrl: string): ArrayBuffer {
  const text = atob(dataUrl.slice(dataUrl.indexOf(",") + 1));
  const out = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) out[i] = text.charCodeAt(i);
  return out.buffer;
}

/** Silence. With a `key`, only if it is that what sounds. */
export function hush(key?: string) {
  if (key !== undefined && now?.key !== key) return;
  turn++;
  const playing = source;
  source = null;
  if (playing) {
    playing.onended = null;
    playing.stop();
  }
  if (now) tell(null);
}

/** Plays what `get` brings, instead of whatever sounds. Asked again while it sounds, it stops. */
export async function listen(key: string, get: () => Promise<string>): Promise<void> {
  const again = now?.key === key && now.state !== "failed";
  hush();
  if (again) return;
  const mine = ++turn;
  tell({ key, state: "loading" });
  try {
    // It only starts from a click, and that is this one.
    context ??= new AudioContext();
    if (context.state === "suspended") void context.resume();
    const sound = await get();
    if (mine !== turn) return;
    const buffer = await context.decodeAudioData(bytesOf(sound));
    if (mine !== turn) return;
    source = context.createBufferSource();
    source.buffer = buffer;
    source.connect(context.destination);
    source.onended = () => mine === turn && hush();
    source.start();
    tell({ key, state: "playing" });
  } catch (error) {
    if (mine === turn) tell({ key, state: "failed", error });
  }
}
