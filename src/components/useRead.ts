import { useEffect, useRef, useState } from "react";

/** What `read` brings, once, when it is `wanted`; `null` until it is here. A failure is told to `onError`. */
export function useRead<T>(read: () => Promise<T>, onError: (e: unknown) => void, wanted = true): T | null {
  const [found, setFound] = useState<T | null>(null);
  const how = useRef({ read, onError });
  how.current = { read, onError };
  useEffect(() => {
    if (!wanted) return;
    let live = true;
    how.current
      .read()
      .then((v) => live && setFound(v))
      .catch((e) => live && how.current.onError(e));
    return () => {
      live = false;
    };
  }, [wanted]);
  return found;
}
