// The board.
import "@fontsource/inter/400.css";
import "@fontsource/inter/600.css";
import "@fontsource/jetbrains-mono/400.css";
import "./lib/theme.css";
import "./shell/shell.css";

import "./panes";
import { Shell } from "./shell/Shell";

function App() {
  return <Shell />;
}

export default App;
