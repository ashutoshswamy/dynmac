"use client";

import { useEffect, useRef, useState } from "react";

export function CopyCommand({ command }: { command: string }) {
  const code = useRef<HTMLElement>(null);
  const [label, setLabel] = useState("Copy");

  useEffect(() => {
    if (label === "Copy") return;
    const timer = setTimeout(() => setLabel("Copy"), 2000);
    return () => clearTimeout(timer);
  }, [label]);

  async function copy() {
    try {
      await navigator.clipboard.writeText(command);
      setLabel("Copied");
    } catch {
      // No clipboard access: select the command, so the visitor can copy it.
      if (code.current) getSelection()?.selectAllChildren(code.current);
      setLabel("Press Cmd C");
    }
  }

  return (
    <div className="command">
      <code ref={code}>{command}</code>
      <button type="button" aria-live="polite" onClick={copy}>{label}</button>
    </div>
  );
}
