import "./App.css";
import { StatusBar } from "./StatusBar";
import { Workspace } from "./workspace/Workspace";

export default function App() {
  return (
    <div className="app">
      <header>
        <h1>Peroun</h1>
      </header>
      <Workspace />
      <StatusBar />
    </div>
  );
}
