import { createRoot } from "react-dom/client";
import { App } from "../src/App.jsx";
import "../../src/tokens.css";
import "../src/page.css";
import { madeUp } from "./made-up.js";

createRoot(document.getElementById("root")).render(<App source={madeUp()} />);
