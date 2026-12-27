import type { ProcessReport } from "../protocol.js";
import { MAX_AGENT_PROCESSES } from "./types.js";

export type { ProcessReport };

// One counter for every agent program the sidecar runs: sessions, listings and checks.
let running = 0;
let reporter: ((r: ProcessReport) => void) | null = null;
const live = new Set<{ stop(): Promise<void> }>();

/** A release function for one slot, or `null` when every slot is taken. */
export function acquireSlot(): (() => void) | null {
  if (running >= MAX_AGENT_PROCESSES) return null;
  running++;
  let held = true;
  return () => {
    if (!held) return;
    held = false;
    running--;
  };
}

export function runningProcesses(): number {
  return running;
}

export function setProcessReporter(report: ((r: ProcessReport) => void) | null): void {
  reporter = report;
}

export function reportProcess(r: ProcessReport): void {
  reporter?.(r);
}

/** Keeps `agent` until the returned function runs, so a quit can stop it. */
export function trackAgent(agent: { stop(): Promise<void> }): () => void {
  live.add(agent);
  return () => live.delete(agent);
}

/** Stops every agent program the sidecar still runs: sessions, listings and checks. */
export async function stopAllAgents(): Promise<void> {
  await Promise.allSettled([...live].map((agent) => agent.stop()));
}
