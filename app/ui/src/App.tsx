import { useState } from "react";
import "./App.css";
import { SessionSidebar } from "./SessionSidebar";
import { StatusBar } from "./StatusBar";
import { TranscriptView } from "./TranscriptView";

export default function App() {
  const [selected, setSelected] = useState<string | null>(null);
  return (
    <div className="app">
      <header>
        <h1>Simargl</h1>
      </header>
      <SessionSidebar onSelect={setSelected} />
      <main>{selected ? <TranscriptView sessionId={selected} /> : <p>Select a session</p>}</main>
      <StatusBar />
    </div>
  );
}
