import { DEMO_STATES } from "./scenes";

export function DemoIndex() {
  return (
    <main style={{ padding: 24 }}>
      <h1>Peroun demo states</h1>
      <ul>
        {DEMO_STATES.map((s) => (
          <li key={s.id}>
            {s.title}: <a href={`?state=${s.id}`}>system</a>{" "}
            <a href={`?state=${s.id}&theme=light`}>light</a>{" "}
            <a href={`?state=${s.id}&theme=dark`}>dark</a>
          </li>
        ))}
      </ul>
    </main>
  );
}
