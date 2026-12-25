// A picture of the person's before it travels: a photo weighs a lot, and the game's screen is small.

/** Points that are left of a photo: enough for the screen, for what goes past it and to be made smaller well. */
const ENOUGH = [560, 400] as const;

/** The size a picture is sent at. One made for the screen, point by point, stays as it is. */
export function sizeFor(w: number, h: number): [number, number] {
  const k = w / 240;
  if (Number.isInteger(k) && h === 160 * k) return [w, h];
  const much = Math.max(ENOUGH[0] / w, ENOUGH[1] / h);
  return much >= 1 ? [w, h] : [Math.round(w * much), Math.round(h * much)];
}

export async function fitPicture(png: string): Promise<string> {
  const img = new Image();
  await new Promise<void>((resolve, reject) => {
    img.onload = () => resolve();
    img.onerror = () => reject({ code: "movie_picture_bad", detail: "" });
    img.src = png;
  });
  const [w, h] = sizeFor(img.naturalWidth, img.naturalHeight);
  if (w === img.naturalWidth && h === img.naturalHeight) return png;
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [w, h];
  const g = canvas.getContext("2d");
  if (!g) return png;
  g.imageSmoothingQuality = "high";
  g.drawImage(img, 0, 0, w, h);
  return canvas.toDataURL("image/png");
}
