import { Component, useEffect } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.jsx";
import { lillignode } from "./source.js";
import "./page.css";

// A drawing that fails sends the browser to the next look, which says why (src/react-start.js).
class Guard extends Component {
  state = { failed: false };
  static getDerivedStateFromError() { return { failed: true }; }
  componentDidCatch(e) { window.LG_START.goBack(e.message); }
  render() { return this.state.failed ? null : this.props.children; }
}
function Drawn({ children }) {
  useEffect(() => window.LG_START.drawn(), []);
  return children;
}
createRoot(document.getElementById("root")).render(<Guard><Drawn><App source={lillignode()} /></Drawn></Guard>);
