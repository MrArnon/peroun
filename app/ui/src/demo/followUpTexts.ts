// Synthetic texts the viewer follow-up scenes open: a module with two changes and a small site.

const LIMITS_HEAD = `// Limits the queue applies to each job.

export type JobLimits = { attempts: number; timeoutMs: number; batch: number };

export const DEFAULT_LIMITS: JobLimits = {
  attempts: 3,
  timeoutMs: 10_000,
  batch: 50,
};

/** Keeps a value between two bounds. */
export function clamp(value: number, low: number, high: number): number {
  return Math.min(Math.max(value, low), high);
}

/** The limits a job asks for, held to the defaults' bounds. */
export function limitsFor(asked: Partial<JobLimits>): JobLimits {
  const attempts = asked.attempts ?? DEFAULT_LIMITS.attempts;
  const timeoutMs = asked.timeoutMs ?? DEFAULT_LIMITS.timeoutMs;
  const batch = asked.batch ?? DEFAULT_LIMITS.batch;
  return { attempts, timeoutMs, batch };
}

export function describe(limits: JobLimits): string {
  return \`\${limits.attempts} tries, \${limits.timeoutMs} ms, \${limits.batch} a batch\`;
}
`;

const LIMITS_NOW = `// Limits the queue applies to each job.

export type JobLimits = { attempts: number; timeoutMs: number; batch: number };

export const DEFAULT_LIMITS: JobLimits = {
  attempts: 5,
  timeoutMs: 30_000,
  batch: 50,
};

/** Keeps a value between two bounds. */
export function clamp(value: number, low: number, high: number): number {
  return Math.min(Math.max(value, low), high);
}

/** The limits a job asks for, held to the defaults' bounds. */
export function limitsFor(asked: Partial<JobLimits>): JobLimits {
  return {
    attempts: clamp(asked.attempts ?? DEFAULT_LIMITS.attempts, 1, 10),
    timeoutMs: clamp(asked.timeoutMs ?? DEFAULT_LIMITS.timeoutMs, 1_000, 120_000),
    batch: clamp(asked.batch ?? DEFAULT_LIMITS.batch, 1, 500),
  };
}

export function describe(limits: JobLimits): string {
  return \`\${limits.attempts} tries, \${limits.timeoutMs} ms, \${limits.batch} a batch\`;
}
`;

export const LIMITS = { head: LIMITS_HEAD, now: LIMITS_NOW };

// The page names three files the folder does not hold.
export const SITE_PAGE = `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <title>Demo garden club</title>
    <link rel="stylesheet" href="css/site.css" />
    <link rel="stylesheet" href="css/print.css" media="print" />
  </head>
  <body>
    <header>
      <img class="badge" src="img/badge.png" alt="Club badge" />
      <h1>Demo garden club</h1>
      <p class="marks">ABCDE</p>
    </header>
    <main>
      <p>Meetings are on the first Monday of each month in the fake community hall.</p>
      <ul>
        <li>Seed swap at 6 pm</li>
        <li>Talk: compost for small plots</li>
        <li>Tea and sample cuttings</li>
      </ul>
      <img src="img/old-logo.png" alt="Old logo" />
      <img src="img/season-chart.png" alt="Season chart" />
    </main>
  </body>
</html>
`;

export const SITE_CSS = `@font-face {
  font-family: "Demo Marks";
  src: url("../fonts/demo-marks.ttf") format("truetype");
}

body {
  margin: 0;
  font: 16px/1.5 sans-serif;
  color: #1d2a1f;
  background: #f3f7ee;
}

header {
  display: flex;
  align-items: center;
  gap: 16px;
  padding: 16px 24px;
  background: #2f6b3a;
  color: #ffffff;
}

h1 {
  margin: 0;
  font-size: 24px;
}

.badge {
  width: 96px;
  height: 32px;
  border-radius: 4px;
}

.marks {
  margin: 0 0 0 auto;
  font-family: "Demo Marks", monospace;
  font-size: 20px;
  letter-spacing: 6px;
  color: #f2d06b;
}

main {
  padding: 8px 24px;
}
`;
