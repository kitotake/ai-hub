// `@tauri-apps/api/core` for tests/ui/real-backend.test.mjs: forwards every command to the Rust test bridge
// (src-tauri/src/companion/ipc_tests.rs), which runs the REAL commands through Tauri's IPC layer.
declare const BRIDGE: string;

export async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const response = await fetch(`${BRIDGE}/invoke`, {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ cmd, args: args ?? {} }),
  });
  const reply = (await response.json()) as { ok?: T; err?: unknown };
  if ("err" in reply) throw reply.err; // like Tauri: the promise rejects with the command's error value
  return reply.ok as T;
}

export function listen(): Promise<() => void> {
  return Promise.resolve(() => undefined);
}
