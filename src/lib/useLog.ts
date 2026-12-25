import { useEffect, useRef, useState } from "react";
import { onLog } from "./api";

const MAX_LINES = 2000;
const FLUSH_MS = 200;

/** Collects `registro` lines while the component is mounted. A build prints
 * thousands of lines, so they are batched instead of re-rendering per line. */
export function useLog() {
  const [lines, setLines] = useState<string[]>([]);
  const pending = useRef<string[]>([]);
  useEffect(() => {
    const off = onLog((l) => pending.current.push(l));
    const timer = setInterval(() => {
      if (pending.current.length === 0) return;
      const batch = pending.current;
      pending.current = [];
      setLines((prev) => [...prev, ...batch].slice(-MAX_LINES));
    }, FLUSH_MS);
    return () => {
      clearInterval(timer);
      off.then((f) => f());
    };
  }, []);
  return {
    lines,
    clear: () => {
      pending.current = [];
      setLines([]);
    },
  };
}
