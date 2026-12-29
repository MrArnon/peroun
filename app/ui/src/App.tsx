// Ahead of App.css, whose focus ring has to keep winning over the pane's outline.
import "./workspace/panes.css";
import "./App.css";
import "./ui/diff.css";
import { Workspace } from "./workspace/Workspace";

export default function App() {
  return (
    <div className="app">
      <h1 className="visually-hidden">Peroun</h1>
      <Workspace />
    </div>
  );
}
