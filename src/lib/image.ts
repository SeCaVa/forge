// An image file the person picks, as the text the core reads.

/** Heaviest image the core takes, and its longest side in points. */
export const MAX_BYTES = 8 * 1024 * 1024;
export const MAX_SIDE = 4096;

/** Whether a file is a PNG by what it has inside: many that say so in their name are another kind of image. */
export function isPng(start: Uint8Array): boolean {
  return [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a].every((b, i) => start[i] === b);
}

function asDataUrl(file: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result as string);
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}

/**
 * The picked file as a data URL of a PNG: a PNG just as it is, any other
 * image turned into one. A photo weighs many times more as a PNG, so one
 * that would be too heavy is made smaller: the game's screen has 240 points
 * across. `codes` are the errors to fail with if the file is too heavy or
 * cannot be read.
 */
export async function asPng(file: File, codes: { big: string; bad: string }): Promise<string> {
  if (file.size > MAX_BYTES) throw { code: codes.big, detail: `${file.size} bytes` };
  if (isPng(new Uint8Array(await file.slice(0, 8).arrayBuffer()))) return asDataUrl(file);
  // The window of the program only shows the images it is given whole: one by its address in memory is refused.
  const url = await asDataUrl(file);
  const img = new Image();
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject({ code: codes.bad, detail: file.name });
    img.src = url;
  });
  const canvas = document.createElement("canvas");
  let shrink = Math.max(1, Math.max(img.naturalWidth, img.naturalHeight) / MAX_SIDE);
  for (;;) {
    [canvas.width, canvas.height] = [img.naturalWidth, img.naturalHeight].map((n) => Math.max(1, Math.round(n / shrink)));
    const g = canvas.getContext("2d");
    if (!g) throw { code: codes.bad, detail: file.name };
    g.imageSmoothingQuality = "high";
    g.drawImage(img, 0, 0, canvas.width, canvas.height);
    const png = canvas.toDataURL("image/png");
    // Four letters for every three bytes.
    if ((png.length * 3) / 4 <= MAX_BYTES) return png;
    shrink *= 1.5;
  }
}
