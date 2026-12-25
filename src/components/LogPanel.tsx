import { useEffect, useRef } from "react";

/** Live output of long tasks. Keeps the newest lines in view. */
export default function LogPanel({ lines }: { lines: string[] }) {
  const end = useRef<HTMLDivElement>(null);
  // Block body: scrollIntoView returns a Promise in WebView2, and React
  // would call any returned value as the effect cleanup.
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [lines.length]);
  return (
    <pre className="log">
      {lines.join("\n")}
      <div ref={end} />
    </pre>
  );
}
