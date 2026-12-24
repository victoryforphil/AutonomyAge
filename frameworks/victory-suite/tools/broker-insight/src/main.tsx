import "@fontsource/ibm-plex-sans/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-500.css";
import "@fontsource/ibm-plex-sans/latin-600.css";
import "@fontsource/martian-mono/latin-400.css";
import "@fontsource/martian-mono/latin-500.css";
import { createRoot } from "react-dom/client";
import { App } from "./app";
import "./components/instrument/styles.css";
import "./index.css";

createRoot(document.getElementById("root")!).render(<App />);
