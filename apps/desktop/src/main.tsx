import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import "@fontsource-variable/geist";
import "./styles.css";
import { App } from "./App";
import { Studio } from "./studio";

createRoot(document.getElementById("root")!).render(<StrictMode><Studio><App/></Studio></StrictMode>);
